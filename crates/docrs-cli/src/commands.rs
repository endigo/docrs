use std::io::Write;
use std::path::Path;

use docrs::markdown::{InputFormat, MarkdownOptions, Placement, StylePolicy};
use docrs::package::diagnose::diagnose_path;
use docrs::package::diff::diff_packages;
use docrs::{
    Document, Error, FindOptions, Limits, MatchPolicy, ReplaceAllOptions, ReplaceOptions, Result,
    View,
};
use serde_json::{Value, json};

use crate::{
    Command, ConvertArgs, FontArgs, OutputFormat, edit, fonts, images, paragraphs, stream,
};

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path)
        .map_err(|err| Error::io("read_failed", format!("reading {}", path.display()), err))
}

fn read_source(input: &Path, cap: u64) -> Result<String> {
    use std::io::Read;
    let refuse = |observed: u64| Error::limit("max_source_bytes", cap, observed);
    let mut bytes = Vec::new();
    if input.as_os_str() == "-" {
        let failed = |err| Error::io("read_failed", "reading standard input", err);
        std::io::stdin()
            .take(cap.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(failed)?;
        if bytes.len() as u64 > cap {
            return Err(refuse(bytes.len() as u64));
        }
        return String::from_utf8(bytes).map_err(|_| {
            failed(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "stream did not contain valid UTF-8",
            ))
        });
    }
    let failed = |err| Error::io("read_failed", format!("reading {}", input.display()), err);
    let file = std::fs::File::open(input).map_err(failed)?;
    let size = file.metadata().map_err(failed)?.len();
    if size > cap {
        return Err(refuse(size));
    }
    file.take(cap.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 > cap {
        return Err(refuse(bytes.len() as u64));
    }
    String::from_utf8(bytes).map_err(|_| {
        Error::invalid_argument(
            "markdown_not_utf8",
            format!("{} is not UTF-8 text", input.display()),
        )
    })
}

fn emit(json_mode: bool, value: Value, human: impl FnOnce() -> String) {
    if json_mode {
        let mut value = value;
        if let Some(object) = value.as_object_mut() {
            object.insert("schema_version".into(), json!(1));
        }
        println!("{value}");
    } else {
        println!("{}", human());
    }
}

fn emit_composition(
    json_mode: bool,
    schema: &str,
    report: &docrs::composition::CompositionReport,
    patch: &docrs::package::patch::PatchReport,
    out: &Path,
) {
    let value = json!({"schema": schema, "version": 1, "composition": report.to_json(), "save": patch.to_json(), "out": out});
    emit(json_mode, value, || {
        let mut text = format!(
            "wrote {} ({} blocks inserted; changed: {})",
            out.display(),
            report.inserted_blocks,
            patch.changed_parts.join(", ")
        );
        for finding in &report.findings {
            text.push_str(&format!("\n  note: {}: {}", finding.kind, finding.detail));
        }
        text
    });
}

fn cover_page_option(cover_page: bool, no_cover_page: bool) -> Option<bool> {
    match (cover_page, no_cover_page) {
        (true, _) => Some(true),
        (_, true) => Some(false),
        _ => None,
    }
}

fn style_map(
    pairs: &[String],
) -> Result<std::collections::BTreeMap<docrs::markdown::Role, String>> {
    let mut map = std::collections::BTreeMap::new();
    for pair in pairs {
        let Some((role, name)) = pair.split_once('=') else {
            return Err(Error::invalid_argument(
                "invalid_style_mapping",
                format!("--style expects ROLE=STYLE, got {pair:?}"),
            ));
        };
        let role = docrs::markdown::Role::from_key(role.trim())?;
        map.insert(role, name.trim().trim_matches('"').to_string());
    }
    Ok(map)
}

pub fn run(command: &Command, limits: &Limits, json_mode: bool) -> Result<u8> {
    match command {
        Command::Diagnose { file } => {
            let diagnosis = diagnose_path(file, limits);
            let readable = diagnosis.readable;
            emit(json_mode, diagnosis.to_json(), || {
                let mut out = format!(
                    "{}: {} ({})",
                    diagnosis.path,
                    if readable { "readable" } else { "NOT readable" },
                    diagnosis.kind
                );
                for problem in &diagnosis.problems {
                    out.push_str(&format!("\n  - {problem}"));
                }
                out
            });
            Ok(if readable { 0 } else { 3 })
        }
        Command::Diff { a, b } => {
            let diff = diff_packages(&read(a)?, &read(b)?, limits)?;
            emit(json_mode, diff.to_json(), || {
                let mut out = String::new();
                for name in &diff.added {
                    out.push_str(&format!("added    {name}\n"));
                }
                for name in &diff.removed {
                    out.push_str(&format!("removed  {name}\n"));
                }
                for item in &diff.changed {
                    let label = if item.semantic_change {
                        "changed "
                    } else {
                        "rewrote "
                    };
                    out.push_str(&format!("{label} {} ({})\n", item.part, item.kind));
                }
                out.push_str(&format!(
                    "{} byte-identical; semantically {}",
                    diff.byte_identical_count,
                    if diff.is_semantically_empty() {
                        "identical"
                    } else {
                        "different"
                    }
                ));
                out
            });
            Ok(0)
        }
        Command::Outline { input, view } => {
            let document = Document::open_path(input, limits)?;
            let mut outline = document.outline(View::parse(view)?)?;
            if json_mode {
                let blocks = std::mem::take(&mut outline.blocks);
                let Value::Object(mut head) = outline.to_json() else {
                    unreachable!("an outline is an object")
                };
                head.remove("blocks");
                stream::print(true, head, "blocks", blocks.iter().map(|b| b.to_json()))?;
                return Ok(0);
            }
            stream::print_text(&{
                let mut out = String::new();
                for block in &outline.blocks {
                    out.push_str(&format!(
                        "{}#{} [{:?}] {}\n",
                        block.story, block.index, block.kind, block.text
                    ));
                }
                let blind: Vec<String> = outline
                    .blind_region_counts
                    .iter()
                    .filter(|(_, count)| **count > 0)
                    .map(|(key, count)| format!("{key}={count}"))
                    .collect();
                out.push_str(&format!(
                    "blind regions: {}",
                    if blind.is_empty() {
                        "none".into()
                    } else {
                        blind.join(", ")
                    }
                ));
                out
            })?;
            Ok(0)
        }
        Command::Find {
            input,
            text,
            normalized,
            view,
            story,
        } => {
            let document = Document::open_path(input, limits)?;
            let options = FindOptions {
                policy: if *normalized {
                    MatchPolicy::Normalized
                } else {
                    MatchPolicy::Exact
                },
                view: View::parse(view)?,
                story: story.clone(),
                ..FindOptions::default()
            };
            let spans = document.find_text(text, &options)?;
            let value = json!({"schema": "paper_find", "version": 1, "count": spans.len(), "spans": spans.iter().map(|s| s.to_json()).collect::<Vec<_>>()});
            emit(json_mode, value, || {
                let mut out = format!("{} match(es)", spans.len());
                for span in &spans {
                    out.push_str(&format!(
                        "\n  {}#{} at {}: {:?}",
                        span.story(),
                        span.anchor().index,
                        span.raw_start(),
                        span.text()
                    ));
                }
                out
            });
            Ok(if spans.is_empty() { 3 } else { 0 })
        }
        Command::Replace {
            input,
            find,
            with_text,
            out,
            all,
            normalized,
            nth,
            story,
            acknowledge_protection,
        } => {
            let mut document = Document::open_path(input, limits)?;
            if *acknowledge_protection {
                document.acknowledge_protection()?;
            }
            let policy = if *normalized {
                MatchPolicy::Normalized
            } else {
                MatchPolicy::Exact
            };
            let (edit, replaced, refused) = if *all {
                let options = ReplaceAllOptions {
                    policy,
                    story: story.clone(),
                    ..ReplaceAllOptions::default()
                };
                let report = document.replace_all(find, with_text, &options)?;
                if report.replaced_count == 0 {
                    return Err(nothing_replaced(find, &report.refused));
                }
                (
                    report.to_json(),
                    report.replaced_count,
                    report.refused.len(),
                )
            } else {
                let options = FindOptions {
                    policy,
                    story: story.clone(),
                    nth: *nth,
                    ..FindOptions::default()
                };
                let span = document.find_one(find, &options)?;
                let edit = document
                    .replace(&span, with_text, &ReplaceOptions::default())?
                    .to_json();
                (edit, 1, 0)
            };
            let patch = document.save(out)?;
            let value = json!({"schema": "docrs_replace", "version": 1, "replaced_count": replaced, "refused_count": refused, "edit": edit, "save": patch.to_json(), "out": out});
            emit(json_mode, value, || {
                format!(
                    "wrote {} ({replaced} replaced, {refused} refused; changed: {})",
                    out.display(),
                    if patch.changed_parts.is_empty() {
                        "nothing".into()
                    } else {
                        patch.changed_parts.join(", ")
                    }
                )
            });
            Ok(0)
        }
        Command::TextDiff { a, b, view } => {
            let first = Document::open_path(a, limits)?;
            let second = Document::open_path(b, limits)?;
            let diff = docrs::textdiff::text_diff(
                &first,
                &a.display().to_string(),
                &second,
                &b.display().to_string(),
                View::parse(view)?,
            )?;
            emit(json_mode, diff.to_json(), || {
                diff.stories
                    .iter()
                    .flat_map(|story| story.diff_lines.iter().cloned())
                    .collect::<Vec<_>>()
                    .join("\n")
            });
            Ok(0)
        }
        Command::Pending { input } => {
            let document = Document::open_path(input, limits)?;
            let diff = docrs::textdiff::pending_changes(&document)?;
            emit(json_mode, diff.to_json(), || {
                if diff.is_empty() {
                    "no pending text changes".to_string()
                } else {
                    diff.stories
                        .iter()
                        .flat_map(|story| story.diff_lines.iter().cloned())
                        .collect::<Vec<_>>()
                        .join("\n")
                }
            });
            Ok(0)
        }
        Command::Compare {
            original,
            revised,
            author,
            date,
            block,
            materialize,
            acknowledge_protection,
            out,
        } => {
            let options = docrs::compare::CompareOptions {
                author: author.clone(),
                date: match date {
                    Some(text) => Some(docrs::clock::Timestamp::parse(text)?),
                    None => None,
                },
                granularity: if *block {
                    docrs::compare::Granularity::Block
                } else {
                    docrs::compare::Granularity::Word
                },
                materialize: match materialize.as_deref() {
                    None => None,
                    Some("accept") => Some(docrs::compare::Materialize::Accept),
                    Some("reject") => Some(docrs::compare::Materialize::Reject),
                    Some(other) => {
                        return Err(Error::invalid_argument(
                            "invalid_materialize",
                            format!("materialize must be 'accept' or 'reject', got {other:?}"),
                        ));
                    }
                },
                acknowledge_protection: *acknowledge_protection,
            };
            let result =
                docrs::compare::compare(&read(original)?, &read(revised)?, &options, limits)?;
            let patch = result.document.save(out)?;
            let value = json!({"schema": "docrs_compare", "version": 1, "compare": result.to_json(), "save": patch.to_json(), "out": out});
            emit(json_mode, value, || {
                format!(
                    "wrote {} ({} revisions, accept/reject verified)",
                    out.display(),
                    result.revision_count
                )
            });
            Ok(0)
        }
        Command::Revisions { input } => {
            let document = Document::open_path(input, limits)?;
            let revisions = document.revisions()?;
            emit(json_mode, revisions.to_json(), || {
                let mut out = format!("{} pending revisions", revisions.len());
                for revision in revisions.iter() {
                    let item = revision.to_json();
                    out.push_str(&format!(
                        "\n  {} by {} in {}: {:?}",
                        item["revision_type"].as_str().unwrap_or("?"),
                        item["author"].as_str().unwrap_or("?"),
                        item["story"].as_str().unwrap_or("?"),
                        item["text"].as_str().unwrap_or(""),
                    ));
                }
                out
            });
            Ok(0)
        }
        Command::Resolve {
            input,
            accept,
            reject: _,
            author,
            out,
            acknowledge_protection,
        } => {
            let mut document = Document::open_path(input, limits)?;
            if *acknowledge_protection {
                document.acknowledge_protection()?;
            }
            let mut revisions = document.revisions()?;
            let count = if *accept {
                revisions.accept_all(&mut document, author.as_deref())?
            } else {
                revisions.reject_all(&mut document, author.as_deref())?
            };
            let patch = document.save(out)?;
            let action = if *accept { "accepted" } else { "rejected" };
            let value = json!({"schema": "docrs_resolve", "version": 1, "action": action, "count": count, "save": patch.to_json(), "out": out});
            emit(json_mode, value, || {
                format!("wrote {} ({count} revisions {action})", out.display())
            });
            Ok(0)
        }
        Command::Append {
            input,
            source,
            styles,
            section,
            headers,
            out,
            acknowledge_protection,
        } => {
            let options = docrs::composition::AppendOptions {
                section: docrs::composition::SectionStart::parse(section)?,
                styles: docrs::composition::StylesMode::parse(styles)?,
                headers: docrs::composition::HeadersFrom::parse(headers)?,
            };
            let mut document = Document::open_path(input, limits)?;
            let source = Document::open_path(source, limits)?;
            if *acknowledge_protection {
                document.acknowledge_protection()?;
            }
            let report = document.append_document(&source, &options)?;
            let patch = document.save(out)?;
            emit_composition(json_mode, "docrs_append", &report, &patch, out);
            Ok(0)
        }
        Command::InsertFrom {
            input,
            source,
            start,
            anchor,
            end,
            count,
            exclude_start,
            exclude_end,
            styles,
            out,
            acknowledge_protection,
        } => {
            let options = docrs::composition::InsertBlocksOptions {
                end_anchor: end.as_deref().map(docrs::anchor::BlockTarget::Text),
                count: *count,
                styles: docrs::composition::StylesMode::parse(styles)?,
                include_start: !*exclude_start,
                include_end: !*exclude_end,
            };
            let mut document = Document::open_path(input, limits)?;
            let source = Document::open_path(source, limits)?;
            if *acknowledge_protection {
                document.acknowledge_protection()?;
            }
            let report = document.insert_blocks_from(
                &source,
                docrs::anchor::BlockTarget::Text(start),
                docrs::anchor::BlockTarget::Text(anchor),
                &options,
            )?;
            let patch = document.save(out)?;
            emit_composition(json_mode, "docrs_insert_from", &report, &patch, out);
            Ok(0)
        }
        Command::Insert {
            input,
            source,
            from,
            before,
            after,
            out,
            acknowledge_protection,
        } => {
            let source = edit::Source {
                format: markdown_input_format(source, from.as_deref())?,
                text: read_source(source, limits.max_source_bytes)?,
                images: source_directory(source),
            };
            save_edit(
                input,
                *acknowledge_protection,
                out,
                limits,
                json_mode,
                ("docrs_insert", "added"),
                |document| edit::insert(document, &source, place(before, after)),
            )
        }
        Command::Delete {
            input,
            from,
            to,
            out,
            acknowledge_protection,
        } => save_edit(
            input,
            *acknowledge_protection,
            out,
            limits,
            json_mode,
            ("docrs_delete", "deleted"),
            |document| edit::delete(document, from, to.as_deref()),
        ),
        Command::Move {
            input,
            from,
            to,
            before,
            after,
            out,
            acknowledge_protection,
        } => save_edit(
            input,
            *acknowledge_protection,
            out,
            limits,
            json_mode,
            ("docrs_move", "moved"),
            |document| edit::move_blocks(document, from, to.as_deref(), place(before, after)),
        ),
        Command::AddRow {
            input,
            values,
            after,
            table,
            out,
            acknowledge_protection,
        } => save_edit(
            input,
            *acknowledge_protection,
            out,
            limits,
            json_mode,
            ("docrs_add_row", "added"),
            |document| edit::add_row(document, table.as_deref(), after, values),
        ),
        Command::FromMarkdown { source, from } => {
            let format = markdown_input_format(&source.input, from.as_deref())?;
            convert(source, format, "docrs_from_markdown", limits, json_mode)
        }
        Command::FromHtml(source) => convert(
            source,
            InputFormat::Html,
            "docrs_from_html",
            limits,
            json_mode,
        ),
        Command::FromJson(source) => convert(
            source,
            InputFormat::Tiptap,
            "docrs_from_json",
            limits,
            json_mode,
        ),
        Command::MarkdownReference { out } => {
            let document = docrs::markdown::reference_document()?;
            let patch = document.save(out)?;
            emit(
                json_mode,
                json!({"schema": "docrs_markdown_reference", "version": 1, "save": patch.to_json(), "out": out}),
                || {
                    format!(
                        "wrote {} (restyle it in Word, then pass it as --reference)",
                        out.display()
                    )
                },
            );
            Ok(0)
        }
        Command::Layout {
            file,
            fonts,
            lines,
            pdf,
            stories,
            line_fingerprints,
        } => {
            let (document, _) = open_reference(Some(file), limits, false)?;
            let fonts = fonts::load(fonts)?;
            let txn = docrs::txn::Txn::new(&document);
            let main = document.package().main_part_name().to_string();
            if *stories {
                let salt = line_fingerprints
                    .as_deref()
                    .map(crate::fingerprint::Salt::read)
                    .transpose()?;
                let report = stories_report(&txn, &main, &fonts, salt.as_ref(), MAX_STORIES_BYTES)?;
                let mut out = std::io::BufWriter::new(std::io::stdout().lock());
                let written =
                    write_stories(&mut out, &report, json_mode).and_then(|()| out.flush());
                return stream::quiet_on_closed(written, "writing the report").map(|()| 0);
            }
            if *lines {
                let round = |v: f64| (v * 100.0).round() / 100.0;
                for (path, err) in &fonts.skipped {
                    eprintln!("docrs: font skipped: {}: {}", path.display(), err.message());
                }
                let closed = std::cell::Cell::new(false);
                let out = std::cell::RefCell::new(std::io::stdout().lock());
                let failed = |err: std::io::Error| {
                    closed.set(err.kind() == std::io::ErrorKind::BrokenPipe);
                    Error::io("write_failed", format!("writing a line: {err}"), err)
                };
                let write = |value: serde_json::Value| {
                    writeln!(out.borrow_mut(), "{value}").map_err(failed)
                };
                let target = if *pdf {
                    docrs::layout::LayoutTarget::Pdf {
                        allow_unembedded: false,
                    }
                } else {
                    docrs::layout::LayoutTarget::Word
                };
                let result = docrs::layout::records_for(
                    &txn,
                    &main,
                    &fonts.set,
                    target,
                    |looks, links| {
                        let links = Value::Array(links.iter().map(link_json).collect());
                        let head = serde_json::Map::from_iter([("links".to_string(), links)]);
                        let looks = looks.iter().map(|l| look_json(l, round));
                        let out = &mut *out.borrow_mut();
                        serde_json::to_writer(&mut *out, &stream::object(head, "looks", looks))
                            .map_err(std::io::Error::from)
                            .and_then(|()| writeln!(out))
                            .map_err(failed)
                    },
                    |record| write(record_json(&record, round)),
                );
                return match result {
                    Err(_) if closed.get() => Ok(0),
                    result => result.map(|()| 0),
                };
            }
            let layout = docrs::layout::layout_with(&txn, &main, &fonts.set)?;
            let tree = txn.tree(&main)?;
            let contents = tree
                .child_elements(tree.root())
                .find(|&n| docrs::wml::is_w(tree, n, "body"))
                .map(|body| paragraphs::contents_paragraphs(tree, body))
                .unwrap_or_default();
            let mut head = json!({
                "schema": "docrs_layout",
                "version": 1,
                "pages": layout.pages,
                "missing_fonts": layout.missing_fonts,
                "missing_font_candidates": layout.missing_font_candidates,
                "embedded_fonts": layout.embedded_fonts,
                "alt_name_fonts": layout.alt_name_fonts,
            });
            fonts.report_skipped(&mut head);
            let paragraphs = layout.placed.iter().map(|p| json!({
                "page": p.page,
                "y": (p.y * 100.0).round() / 100.0,
                "row_end": p.row_end,
                "text": p.node.filter(|_| !p.row_end).map(|n| paragraphs::shown_text(tree, n).chars().take(40).collect::<String>()),
                "toc": p.node.is_some_and(|n| contents.contains(&n)),
                "heading": p.node.filter(|_| !p.row_end).is_some_and(|n| tree.child_elements(n).any(|c| tree.local_name(c) == Some("bookmarkStart"))),
            }));
            stream::print(json_mode, fields(head), "paragraphs", paragraphs)?;
            Ok(0)
        }
        Command::Fonts { files, font_dirs } => {
            let loaded = fonts::load(&FontArgs {
                fonts: files.clone(),
                font_dirs: font_dirs.clone(),
                fallbacks: Vec::new(),
                aliases: Vec::new(),
                metric_aliases: false,
            })?;
            let value = json!({
                "schema": "docrs_fonts",
                "version": 1,
                "files": loaded.files.iter().map(|(path, faces)| json!({
                    "path": path,
                    "faces": faces.iter().map(|face| json!({
                        "family": face.family,
                        "bold": face.bold,
                        "italic": face.italic,
                        "style": fonts::style(face),
                        "variable": face.variable,
                        "word_family": face.word_family,
                        "cff": face.cff,
                        "embeddable": face.embeddable,
                        "subsettable": face.subsettable,
                    })).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
                "skipped": loaded.skipped_json(),
            });
            emit(json_mode, value, || fonts_text(&loaded));
            Ok(0)
        }
        Command::Pdf {
            input,
            out,
            images,
            preflight,
            strict,
            allow_unembedded,
            navigation,
            fonts,
        } => {
            let (document, set_aside) = open_reference(Some(input), limits, false)?;
            let out = match out {
                Some(out) if !preflight => out,
                _ => {
                    let report = docrs::pdf::preflight(&document)?;
                    let mut value = report.to_json();
                    value["set_aside"] = json!(set_aside);
                    emit(json_mode, value, || preflight_text(&report, &set_aside));
                    return Ok(0);
                }
            };
            refuse_overwriting(out, &[input])?;
            let fonts = fonts::load(fonts)?;
            let pdf = PdfFlags {
                strict: *strict,
                allow_unembedded: *allow_unembedded,
                outline: !navigation.no_outline,
                links: !navigation.no_links,
            };
            let (report, images) =
                write_pdf(&document, &fonts, pdf, limits, out, images.as_deref())?;
            let mut value = json!({"schema": "docrs_pdf", "version": 1, "pdf": report.to_json(), "set_aside": set_aside, "out": out});
            if !images.is_empty() {
                value["images"] = json!(images);
            }
            fonts.report_skipped(&mut value);
            emit(json_mode, value, || {
                let mut text = pdf_text(&report, out);
                for image in &images {
                    text.push_str(&format!("\n  image: {}", image.display()));
                }
                text.push_str(&fonts.skipped_text());
                text
            });
            Ok(0)
        }
        Command::MarkdownInspect {
            reference,
            styles,
            page_numbers,
            cover_page,
            no_cover_page,
            strict_package,
        } => {
            let (document, set_aside) = open_reference(Some(reference), limits, *strict_package)?;
            let options = docrs::markdown::MarkdownOptions {
                style_map: style_map(styles)?,
                page_numbers: *page_numbers,
                cover_page: cover_page_option(*cover_page, *no_cover_page),
                ..Default::default()
            };
            let mut inspection = docrs::markdown::inspect(&document, &options)?;
            inspection["reference_set_aside"] = json!(set_aside);
            let value = json!({
                "schema": "docrs_markdown_inspect",
                "version": 1,
                "inspection": inspection,
            });
            let text = serde_json::to_string_pretty(&value["inspection"]).unwrap_or_default();
            emit(json_mode, value, || text);
            Ok(0)
        }
        Command::MarkdownStyles {
            reference,
            styles,
            strict_package,
        } => {
            let (document, _) = open_reference(reference.as_deref(), limits, *strict_package)?;
            let roles = docrs::markdown::role_styles(&document, &style_map(styles)?)?;
            let value = json!({
                "schema": "docrs_markdown_styles",
                "version": 1,
                "roles": roles.iter().map(|(role, style)| json!({
                    "role": role.key(),
                    "candidates": role.candidates(),
                    "style": style,
                })).collect::<Vec<_>>(),
            });
            emit(json_mode, value, || {
                roles
                    .iter()
                    .map(|(role, style)| match style {
                        Some(style) => format!("{:<19} {}", role.key(), style.name),
                        None => format!(
                            "{:<19} missing (tries {}; added on conversion unless --strict-styles)",
                            role.key(),
                            role.candidates().join(", ")
                        ),
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            });
            Ok(0)
        }
        Command::Roundtrip { input, out } => {
            let document = Document::open_path(input, limits)?;
            let report = document.save(out)?;
            emit(json_mode, report.to_json(), || {
                format!(
                    "wrote {} ({})",
                    out.display(),
                    if report.verbatim_copy {
                        "verbatim copy"
                    } else {
                        "patched"
                    }
                )
            });
            Ok(0)
        }
    }
}

#[derive(Clone, Copy)]
struct PdfFlags {
    strict: bool,
    allow_unembedded: bool,
    outline: bool,
    links: bool,
}

fn write_pdf(
    document: &Document,
    fonts: &fonts::Loaded,
    flags: PdfFlags,
    limits: &Limits,
    out: &Path,
    images: Option<&Path>,
) -> Result<(docrs::pdf::PdfReport, Vec<std::path::PathBuf>)> {
    let mut options = docrs::pdf::PdfOptions::default();
    options.fonts = fonts.set.clone();
    options.strict = flags.strict;
    options.allow_unembedded = flags.allow_unembedded;
    options.outline = flags.outline;
    options.links = flags.links;
    if *limits == Limits::trusted() {
        options.limits = docrs::pdf::PdfLimits::trusted();
    }
    let (bytes, report) = docrs::pdf::render(document, &options)?;
    let drawn = images.map(|_| images::draw(&bytes)).transpose()?;
    docrs::package::save::write_atomic(out, &bytes, None)?;
    let images = match (images, drawn) {
        (Some(dir), Some(drawn)) => images::save(&drawn, dir)?,
        _ => Vec::new(),
    };
    Ok((report, images))
}

fn refuse_overwriting(out: &Path, inputs: &[&Path]) -> Result<()> {
    let destination = docrs::package::save::destination(out)?;
    let Some(target) = landing(&destination).filter(|path| is_regular(path)) else {
        return Ok(());
    };
    for input in inputs {
        if is_regular(input) && same_file::is_same_file(input, &target).unwrap_or(false) {
            return Err(Error::invalid_argument(
                "output_is_input",
                format!(
                    "{} is {}; write the PDF elsewhere",
                    out.display(),
                    input.display()
                ),
            ));
        }
    }
    Ok(())
}

fn is_regular(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.is_file())
}

fn landing(path: &Path) -> Option<std::path::PathBuf> {
    use std::path::Component;
    let absolute = std::path::absolute(path).ok()?;
    let mut components = absolute.components();
    let mut existing = std::path::PathBuf::new();
    let mut missing = None;
    for component in components.by_ref() {
        let next = existing.join(component);
        if std::fs::metadata(&next).is_err() {
            missing = Some(component);
            break;
        }
        existing = next;
    }
    let mut out = existing.canonicalize().ok()?;
    for component in missing.into_iter().chain(components) {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(name) => out.push(name),
            _ => {}
        }
    }
    Some(out)
}

fn pdf_text(report: &docrs::pdf::PdfReport, out: &Path) -> String {
    let mut text = format!(
        "wrote {} ({} pages, experimental)",
        out.display(),
        report.pages.unwrap_or(0)
    );
    text.push_str(&pdf_warnings_text(report));
    text
}

fn pdf_warnings_text(report: &docrs::pdf::PdfReport) -> String {
    let lines = |kind: &str, list: &[docrs::pdf::PdfWarning]| -> String {
        list.iter()
            .map(|item| format!("\n  {kind}: {}: {}", item.code, item.message))
            .collect()
    };
    lines("warning", &report.warnings) + &lines("note", &report.notes)
}

fn preflight_text(report: &docrs::pdf::PdfReport, set_aside: &[String]) -> String {
    let mut lines: Vec<String> = report
        .warnings
        .iter()
        .map(|warning| format!("{}: {}", warning.code, warning.message))
        .collect();
    if lines.is_empty() {
        lines.push("nothing a PDF would leave out".to_string());
    }
    lines.extend(set_aside.iter().map(|item| format!("  package: {item}")));
    lines.join("\n")
}

fn source_directory(input: &Path) -> std::path::PathBuf {
    if input.as_os_str() == "-" {
        std::path::PathBuf::from(".")
    } else {
        input.parent().map(Path::to_path_buf).unwrap_or_default()
    }
}

fn place<'a>(before: &'a Option<String>, after: &'a Option<String>) -> edit::Place<'a> {
    match (before, after) {
        (Some(block), _) => edit::Place::Before(block),
        (None, Some(block)) => edit::Place::After(block),
        (None, None) => edit::Place::End,
    }
}

fn save_edit(
    input: &Path,
    acknowledge_protection: bool,
    out: &Path,
    limits: &Limits,
    json_mode: bool,
    (schema, done): (&str, &str),
    change: impl FnOnce(&mut Document) -> Result<edit::Edited>,
) -> Result<u8> {
    let mut document = Document::open_path(input, limits)?;
    if acknowledge_protection {
        document.acknowledge_protection()?;
    }
    let edited = edit::edit(&mut document, change)?;
    let patch = document.save(out)?;
    let value = json!({"schema": schema, "version": 1, "count": edited.count, "warnings": edited.warnings, "save": patch.to_json(), "out": out});
    emit(json_mode, value, || {
        let mut text = format!(
            "wrote {} ({} {}{} {done})",
            out.display(),
            edited.count,
            edited.unit,
            if edited.count == 1 { "" } else { "s" },
        );
        for warning in &edited.warnings {
            let message = warning["message"].as_str().unwrap_or_default();
            match warning["line"].as_u64() {
                Some(line) => text.push_str(&format!("\n  warning (line {line}): {message}")),
                None => text.push_str(&format!("\n  warning: {message}")),
            }
        }
        text
    });
    Ok(0)
}

fn markdown_input_format(input: &Path, from: Option<&str>) -> Result<InputFormat> {
    let extension = input
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    match from {
        Some("markdown" | "md") => Ok(InputFormat::Markdown),
        Some("html") => Ok(InputFormat::Html),
        Some("tiptap" | "json") => Ok(InputFormat::Tiptap),
        Some(other) => Err(Error::invalid_argument(
            "invalid_format",
            format!("--from must be markdown, html or tiptap, got {other:?}"),
        )),
        None => Ok(match extension.as_deref() {
            Some("html" | "htm") => InputFormat::Html,
            Some("json") => InputFormat::Tiptap,
            _ => InputFormat::Markdown,
        }),
    }
}

fn convert(
    source: &ConvertArgs,
    format: InputFormat,
    schema: &str,
    limits: &Limits,
    json_mode: bool,
) -> Result<u8> {
    let ConvertArgs {
        input,
        reference,
        out,
        format: output_format,
        placeholder,
        append,
        styles,
        strict_styles,
        strict,
        allow_unembedded,
        resource_path,
        toc,
        no_toc,
        toc_depth,
        toc_title,
        shift_heading_level,
        smart,
        no_title_block,
        no_properties,
        no_captions,
        converter_lists,
        toc_page_numbers,
        no_toc_numbers,
        page_numbers,
        cover_page,
        no_cover_page,
        acknowledge_protection,
        strict_package,
        navigation,
        fonts,
    } = source;
    let fonts = fonts::load(fonts)?;
    let text = read_source(input, limits.max_source_bytes)?;
    let resource_dir = resource_path
        .clone()
        .or_else(|| Some(source_directory(input)));
    let options = MarkdownOptions {
        placement: match (placeholder, append) {
            (Some(marker), _) => Placement::Placeholder(marker.clone()),
            (None, true) => Placement::Append,
            (None, false) => Placement::ReplaceBody,
        },
        style_policy: if *strict_styles {
            StylePolicy::Strict
        } else {
            StylePolicy::Create
        },
        style_map: style_map(styles)?,
        resource_dir,
        smart_punctuation: *smart,
        toc: if *toc {
            Some(true)
        } else if *no_toc {
            Some(false)
        } else {
            None
        },
        toc_depth: *toc_depth,
        toc_title: toc_title.clone(),
        heading_offset: *shift_heading_level,
        title_block: !no_title_block,
        set_properties: !no_properties,
        figure_captions: !no_captions && format == InputFormat::Markdown,
        strict: *strict,
        template_lists: !converter_lists,
        toc_page_numbers: *toc_page_numbers,
        toc_numbers: !no_toc_numbers,
        page_numbers: *page_numbers,
        cover_page: cover_page_option(*cover_page, *no_cover_page),
        images: Default::default(),
        now: None,
    };
    let (mut document, set_aside) = open_reference(reference.as_deref(), limits, *strict_package)?;
    if *acknowledge_protection {
        document.acknowledge_protection()?;
    }
    let report =
        docrs::markdown::insert_source_with(&mut document, &text, format, &options, &fonts.set)?;
    let mut value = json!({"schema": schema, "version": 1, "markdown": report.to_json(), "reference_set_aside": set_aside, "out": out});
    let pdf = match output_format {
        OutputFormat::Docx => {
            value["save"] = document.save(out)?.to_json();
            None
        }
        OutputFormat::Pdf => {
            let inputs: Vec<&Path> = [Some(input.as_path()), reference.as_deref()]
                .into_iter()
                .flatten()
                .collect();
            refuse_overwriting(out, &inputs)?;
            let flags = PdfFlags {
                strict: *strict,
                allow_unembedded: *allow_unembedded,
                outline: !navigation.no_outline,
                links: !navigation.no_links,
            };
            let (pdf, _) = write_pdf(&document, &fonts, flags, limits, out, None)?;
            value["pdf"] = pdf.to_json();
            Some(pdf)
        }
    };
    fonts.report_skipped(&mut value);
    emit(json_mode, value, || {
        let c = &report.counts;
        let mut text = format!(
            "wrote {}{} ({} headings, {} paragraphs, {} list items, {} tables, {} images, {} footnotes, {} links)",
            out.display(),
            pdf.as_ref().map_or(String::new(), |pdf| format!(
                " as PDF ({} pages, experimental)",
                pdf.pages.unwrap_or(0)
            )),
            c.headings,
            c.paragraphs,
            c.list_items,
            c.tables,
            c.images,
            c.footnotes,
            c.links
        );
        for item in &set_aside {
            text.push_str(&format!("\n  reference package: {item}"));
        }
        text.push_str(&fonts.skipped_text());
        if let Some(pdf) = &pdf {
            text.push_str(&pdf_warnings_text(pdf));
        }
        if !report.created_styles.is_empty() {
            text.push_str(&format!(
                "\n  added styles missing from the reference: {}",
                report.created_styles.join(", ")
            ));
        }
        for warning in &report.warnings {
            match warning.line {
                Some(line) => {
                    text.push_str(&format!("\n  warning (line {line}): {}", warning.message))
                }
                None => text.push_str(&format!("\n  warning: {}", warning.message)),
            }
        }
        for note in &report.notes {
            text.push_str(&format!("\n  note: {}", note.message));
        }
        text
    });
    Ok(0)
}

fn fonts_text(loaded: &fonts::Loaded) -> String {
    let mut text = String::new();
    for (path, faces) in &loaded.files {
        text.push_str(&format!("{}\n", path.display()));
        for face in faces {
            let word = face
                .word_family
                .as_ref()
                .map(|name| format!("Word for Mac names it {name}"));
            let mut notes = Vec::new();
            if face.cff {
                notes.push("CFF outlines");
            }
            if face.variable {
                notes.push("variable: measured at its default instance");
            }
            if !face.embeddable {
                notes.push("its licence forbids embedding");
            } else if !face.subsettable {
                notes.push("its licence forbids subsetting");
            }
            notes.extend(word.as_deref());
            let notes = if notes.is_empty() {
                String::new()
            } else {
                format!(" ({})", notes.join("; "))
            };
            text.push_str(&format!(
                "  {:<28} {}{notes}\n",
                face.family,
                fonts::style(face)
            ));
        }
    }
    for (path, err) in &loaded.skipped {
        text.push_str(&format!("skipped {}: {}\n", path.display(), err.message()));
    }
    text.trim_end().to_string()
}

fn nothing_replaced(find: &str, refused: &[docrs::replace::RefusedMatch]) -> Error {
    use docrs::RefusalKind;
    let Some(first) = refused.first() else {
        return Error::refusal(
            RefusalKind::TargetNotFound,
            "no_match",
            format!("no match for {find:?} in any story part; nothing replaced"),
        );
    };
    let kind = [
        RefusalKind::MalformedPackage,
        RefusalKind::AmbiguousTarget,
        RefusalKind::TargetNotFound,
        RefusalKind::UnsupportedStructure,
        RefusalKind::BoundaryViolation,
        RefusalKind::RelationshipPolicy,
        RefusalKind::DocumentProtected,
    ]
    .into_iter()
    .find(|kind| kind.code() == first.code)
    .unwrap_or(RefusalKind::UnsupportedStructure);
    Error::refusal(
        kind,
        first.reason,
        format!(
            "all {} match(es) for {find:?} were refused; nothing replaced (first, in {}: {})",
            refused.len(),
            first.story,
            first.message
        ),
    )
}

fn open_reference(
    path: Option<&Path>,
    limits: &Limits,
    strict: bool,
) -> Result<(Document, Vec<String>)> {
    let tolerance = if strict {
        docrs::Tolerance::default()
    } else {
        docrs::Tolerance::word()
    };
    match path {
        Some(path) => Document::open_path_with(path, limits, tolerance),
        None => Ok((Document::new_with(limits)?, Vec::new())),
    }
}

fn record_json(record: &docrs::layout::Record, round: impl Fn(f64) -> f64) -> serde_json::Value {
    match record {
        docrs::layout::Record::Line(line) => {
            let runs: Vec<_> = line
                .runs
                .iter()
                .map(|run| json!({"text": run.text, "look": run.look}))
                .collect();
            json!({
                "page": line.page,
                "page_width": round(line.page_width),
                "page_height": round(line.page_height),
                "story": line.story,
                "x": round(line.x),
                "y": round(line.y),
                "width": round(line.width),
                "height": round(line.height),
                "baseline": round(line.baseline),
                "tabs": line.tabs.iter().map(|(from, to)| [round(*from), round(*to)]).collect::<Vec<_>>(),
                "leaders": line.leaders.iter().map(|leader| leader.as_ref().map(|run| json!({
                    "text": run.text.chars().next().map(String::from),
                    "x": run.origins.first().map(|x| round(*x)),
                    "count": run.origins.len(),
                }))).collect::<Vec<_>>(),
                "slack": round(line.slack),
                "gaps": line.gaps,
                "last": line.last,
                "align": line.align,
                "text": line.text,
                "runs": runs,
            })
        }
        docrs::layout::Record::Row(row) => {
            let cells: Vec<_> = row
                .cells
                .iter()
                .map(|cell| {
                    json!({
                        "x": round(cell.x),
                        "width": round(cell.width),
                        "from": round(cell.from),
                        "to": round(cell.to),
                        "fill": cell.fill.map(|rgb| rgb.to_string()),
                    })
                })
                .collect();
            let edges: Vec<_> = row
                .edges
                .iter()
                .map(|edge| {
                    json!({
                        "from": [round(edge.from.0), round(edge.from.1)],
                        "to": [round(edge.to.0), round(edge.to.1)],
                        "style": edge.border.style.name(),
                        "width": round(edge.border.width),
                        "colour": edge.border.colour.to_string(),
                    })
                })
                .collect();
            json!({
                "row": row.row,
                "page": row.page,
                "page_width": round(row.page_width),
                "page_height": round(row.page_height),
                "story": row.story,
                "x": round(row.x),
                "y": round(row.y),
                "width": round(row.width),
                "height": round(row.height),
                "first": row.first,
                "last": row.last,
                "repeat": row.repeat,
                "cells": cells,
                "edges": edges,
            })
        }
        _ => serde_json::Value::Null,
    }
}

const MAX_STORIES_BYTES: u64 = 256 << 20;

const LINE_BYTES: u64 = 100;
const OBJECT_BYTES: u64 = 200;
const POINT_BYTES: u64 = 10;

pub(crate) struct Stories {
    before: Value,
    after: Value,
    pages: Vec<Box<str>>,
}

pub(crate) fn stories_report(
    txn: &docrs::txn::Txn<'_>,
    main: &str,
    fonts: &fonts::Loaded,
    salt: Option<&crate::fingerprint::Salt>,
    budget: u64,
) -> Result<Stories> {
    let mut pages = Vec::new();
    let mut previous = None;
    let mut kept = 0u64;
    let refuse = |observed: u64, page: u32| {
        Error::limit("max_stories_bytes", budget, observed).context(format!(
            "layout --stories keeps at most {budget} bytes of pages under every limits \
             profile, --trusted included; page {page} passes it"
        ))
    };
    let document = docrs::layout::page_records(
        txn,
        main,
        &fonts.set,
        docrs::layout::LayoutTarget::Word,
        salt.is_some(),
        |record| {
            let points: usize = record.objects.iter().map(|o| o.polygon.len()).sum();
            let least = record.lines.len() as u64 * LINE_BYTES
                + record.objects.len() as u64 * OBJECT_BYTES
                + points as u64 * POINT_BYTES;
            if kept + least > budget {
                return Err(refuse(kept + least, record.page));
            }
            let page = page_text(&record, salt, &mut previous);
            kept += page.len() as u64;
            if kept > budget {
                return Err(refuse(kept, record.page));
            }
            pages.push(page.into_boxed_str());
            Ok(())
        },
    )?;
    Ok(Stories {
        before: json!({
            "compatibility_mode": document.compatibility_mode,
            "fonts_skipped": fonts.skipped.len(),
            "line_fingerprints": salt.is_some(),
            "missing_fonts": document.missing_fonts,
        }),
        after: json!({"schema": "docrs_layout_stories", "version": 2}),
        pages,
    })
}

pub(crate) fn write_stories(
    out: &mut impl Write,
    stories: &Stories,
    json_mode: bool,
) -> std::io::Result<()> {
    let mut after = stories.after.clone();
    if json_mode {
        after["schema_version"] = json!(1);
    }
    let fields = |value: &Value| {
        let text = if json_mode {
            value.to_string()
        } else {
            serde_json::to_string_pretty(value).unwrap_or_default()
        };
        let inner = text.strip_prefix('{').and_then(|t| t.strip_suffix('}'));
        inner.unwrap_or_default().trim_matches('\n').to_string()
    };
    let (before, after) = (fields(&stories.before), fields(&after));
    if json_mode {
        write!(out, "{{{before},\"pages\":[")?;
        for (index, page) in stories.pages.iter().enumerate() {
            let comma = if index == 0 { "" } else { "," };
            write!(out, "{comma}{page}")?;
        }
        return writeln!(out, "],{after}}}");
    }
    write!(out, "{{\n{before},\n  \"pages\": [")?;
    for (index, page) in stories.pages.iter().enumerate() {
        let comma = if index == 0 { "" } else { "," };
        writeln!(out, "{comma}")?;
        write_pretty(out, page)?;
    }
    let close = if stories.pages.is_empty() {
        "]"
    } else {
        "\n  ]"
    };
    writeln!(out, "{close},\n{after}\n}}")
}

pub(crate) fn write_pretty(out: &mut impl Write, compact: &str) -> std::io::Result<()> {
    let indent = |depth: usize| "  ".repeat(depth);
    let mut depth = 2;
    let mut text = String::with_capacity(compact.len() * 2);
    text.push_str(&indent(depth));
    let mut chars = compact.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            text.push(c);
            match c {
                '\\' => text.extend(chars.next()),
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                text.push(c);
            }
            '{' | '[' if matches!(chars.peek(), Some('}' | ']')) => {
                text.push(c);
                text.extend(chars.next());
            }
            '{' | '[' => {
                depth += 1;
                text.push(c);
                text.push('\n');
                text.push_str(&indent(depth));
            }
            '}' | ']' => {
                depth -= 1;
                text.push('\n');
                text.push_str(&indent(depth));
                text.push(c);
            }
            ',' => {
                text.push_str(",\n");
                text.push_str(&indent(depth));
            }
            ':' => text.push_str(": "),
            _ => text.push(c),
        }
        if text.len() > 1 << 16 {
            out.write_all(text.as_bytes())?;
            text.clear();
        }
    }
    out.write_all(text.as_bytes())
}

fn page_text(
    page: &docrs::layout::PageRecord,
    salt: Option<&crate::fingerprint::Salt>,
    previous: &mut Option<serde_json::Value>,
) -> String {
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let print = |line: &docrs::layout::StoryLine| {
        let text = line.text.as_deref()?;
        Some(prints(salt?, text, line.word_text.as_deref()))
    };
    let lines: Vec<_> = page
        .lines
        .iter()
        .map(|line| {
            let mut value = json!({
                "story": line.story,
                "top": round(line.top),
                "height": round(line.height),
                "x": round(line.x),
                "width": round(line.width),
                "right": round(line.right),
                "space_after": line.space_after.map(round),
                "in_table": line.in_table,
            });
            if let (Some(fields), Some(print)) = (value.as_object_mut(), print(line)) {
                fields.extend(print);
            }
            value
        })
        .collect();
    let table_lines = salt.map(|salt| table_lines(salt, &page.lines, round));
    let previous_last = previous.clone();
    let last = page.lines.iter().rev().find(|line| line.story == "body");
    if let Some(print) = last.and_then(print) {
        *previous = Some(print.into());
    }
    let para = |para: &docrs::layout::ParaRecord| {
        json!({
            "top": round(para.top),
            "bottom": round(para.bottom),
            "in_table": para.in_table,
            "continued": para.continued,
            "space_before": round(para.space_before),
            "space_after": round(para.space_after),
            "keep_next": para.keep_next,
            "keep_lines": para.keep_lines,
            "widow_control": para.widow_control,
            "page_break_before": para.page_break_before,
        })
    };
    let item = |item: &docrs::layout::ItemRecord| {
        let place = item.place.unwrap_or_default();
        json!({
            "kind": item.kind,
            "from_y": place.from_y,
            "y": place.y.map(round),
            "y_align": place.y_align,
            "from_x": place.from_x,
            "x": place.x.map(round),
            "x_align": place.x_align,
            "wrap": place.wrap,
            "text_box": item.text_box,
        })
    };
    let span = |(top, bottom): (f64, f64)| json!({"top": round(top), "bottom": round(bottom)});
    let story = |story: &docrs::layout::StoryRecord| {
        json!({
            "story": story.story,
            "part": story.part,
            "room": span(story.room),
            "extent": span(story.extent),
            "first_item": story.first_item.as_ref().map(item),
        })
    };
    let margins = &page.margins;
    let head = json!({
        "page": page.page,
        "section": page.section,
        "page_width": round(page.page_width),
        "page_height": round(page.page_height),
        "margins": {
            "top": round(margins.top),
            "bottom": round(margins.bottom),
            "header": round(margins.header),
            "footer": round(margins.footer),
            "left": round(margins.left),
            "right": round(margins.right),
        },
        "header": page.header.as_ref().map(story),
        "footer": page.footer.as_ref().map(story),
        "body_without_objects": span(page.body_without_objects),
        "body": span(page.body),
        "body_used": page.body_used.map(span),
        "cause": page.cause,
        "first_item": page.first_item.as_ref().map(item),
        "first_paragraph": page.first_paragraph.as_ref().map(para),
        "last_paragraph": page.last_paragraph.as_ref().map(para),
        "previous_last_line": salt.and(previous_last),
        "lines": lines,
        "table_lines": table_lines,
    });
    let objects = page.objects.iter().map(object_json);
    serde_json::to_string(&stream::object(fields(head), "objects", objects)).unwrap_or_default()
}

fn fields(head: Value) -> serde_json::Map<String, Value> {
    let Value::Object(fields) = head else {
        unreachable!("built as an object")
    };
    fields
}

fn object_json(object: &docrs::layout::ObjectRecord) -> impl serde::Serialize {
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let [top, bottom, left, right] = object.distance.map(round);
    let head = json!({
        "behind": object.behind,
        "distance": {"top": top, "bottom": bottom, "left": left, "right": right},
        "from": {"x": object.from.0, "y": object.from.1},
        "height": round(object.height),
        "id": object.id,
        "keeps": object.keeps,
        "kind": object.kind,
        "nested": object.nested,
        "story": object.story,
        "took_room": object.took_room,
        "width": round(object.width),
        "wrap": object.wrap,
        "wrap_text": object.wrap_text,
        "x": round(object.x),
        "y": round(object.y),
    });
    let polygon = object
        .polygon
        .iter()
        .map(move |&(x, y)| [round(x), round(y)]);
    stream::object(fields(head), "polygon", polygon)
}

fn prints(
    salt: &crate::fingerprint::Salt,
    text: &str,
    word: Option<&str>,
) -> serde_json::Map<String, serde_json::Value> {
    let (letters, fingerprint) = salt.line(text);
    let mut fields = serde_json::Map::new();
    fields.insert("letters".into(), json!(letters));
    fields.insert("fingerprint".into(), json!(fingerprint));
    if let Some(word) = word {
        fields.insert("word_fingerprint".into(), json!(salt.line(word).1));
    }
    fields
}

fn table_lines(
    salt: &crate::fingerprint::Salt,
    lines: &[docrs::layout::StoryLine],
    round: impl Fn(f64) -> f64,
) -> Vec<serde_json::Value> {
    let shares = |a: &docrs::layout::StoryLine, b: &docrs::layout::StoryLine| {
        let overlap = (a.top + a.height).min(b.top + b.height) - a.top.max(b.top);
        overlap >= a.height.min(b.height) / 2.0
    };
    let mut rows: Vec<Vec<&docrs::layout::StoryLine>> = Vec::new();
    for line in lines.iter().filter(|l| l.in_table && l.story == "body") {
        match rows.iter_mut().find(|row| shares(row[0], line)) {
            Some(row) => row.push(line),
            None => rows.push(vec![line]),
        }
    }
    let top = |row: &[&docrs::layout::StoryLine]| {
        row.iter()
            .map(|line| line.top)
            .fold(f64::INFINITY, f64::min)
    };
    rows.sort_by(|a, b| top(a).total_cmp(&top(b)));
    rows.into_iter()
        .map(|mut row| {
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            let joined = |text: fn(&docrs::layout::StoryLine) -> Option<&str>| -> String {
                row.iter().filter_map(|line| text(line)).collect()
            };
            let text = joined(|line| line.text.as_deref());
            let word = joined(|line| line.word_text.as_deref().or(line.text.as_deref()));
            let mut fields = prints(salt, &text, (word != text).then_some(word.as_str()));
            fields.insert("top".into(), json!(round(top(&row))));
            serde_json::Value::Object(fields)
        })
        .collect()
}

fn look_json(look: &docrs::layout::Appearance, round: impl Fn(f64) -> f64) -> serde_json::Value {
    let hex = |rgb: Option<docrs::layout::Rgb>| rgb.map(|rgb| rgb.to_string());
    json!({
        "metric": look.metric,
        "size": round(look.size),
        "rise": round(look.rise),
        "colour": look.colour.to_string(),
        "bold": look.bold,
        "italic": look.italic,
        "underline": look.underline.map(|u| json!({"style": u.style.name(), "colour": u.colour.to_string()})),
        "strike": look.strike.name(),
        "highlight": hex(look.highlight),
        "shade": hex(look.shade),
        "caps": look.caps.name(),
        "spacing": round(look.spacing),
        "scale": round(look.scale),
        "link": look.link,
    })
}

fn link_json(link: &docrs::layout::Link) -> serde_json::Value {
    match link {
        docrs::layout::Link::Uri(uri) => json!({"uri": uri}),
        docrs::layout::Link::Anchor(anchor) => json!({"anchor": anchor}),
        _ => serde_json::Value::Null,
    }
}
