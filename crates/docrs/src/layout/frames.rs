//! Each page's header and footer extents, body area and anchored objects
//! (`docrs layout --stories`): numbers and part names, no text.

use super::anchor::{Keeps, Placer, Rect};
use std::collections::HashMap;

use super::flow::{self, EPSILON, Line, PageCause, Point, RowSlice, Sink};
use super::fonts::{FontSet, LayoutTarget};
use super::furniture::{Extent, Floating, Frame};
use super::model::{Anchor, FramePlace, Model, NoteId, ObjectKind, Para, StoryId, Table};
use super::symbols::{pdf_text, word_pdf_text};
use super::{by_look, settle, story_name};
use crate::Result;
use crate::txn::Txn;

/// A page's stories and objects. Points from the page's top-left corner.
/// Experimental.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PageRecord {
    /// Physical page, from 1.
    pub page: u32,
    /// Into the document's sections, from 0.
    pub section: usize,
    pub page_width: f64,
    pub page_height: f64,
    /// `w:pgMar`'s top, bottom, header and footer distances, and the
    /// page's left and right margins.
    pub margins: Margins,
    pub header: Option<StoryRecord>,
    pub footer: Option<StoryRecord>,
    /// The body area the header's and footer's lines leave.
    pub body_without_objects: (f64, f64),
    /// The body area once their wrapping objects' bands are cleared.
    pub body: (f64, f64),
    /// The top of the body's first line or row part and the bottom of its
    /// last on the page; `None` when it has none.
    pub body_used: Option<(f64, f64)>,
    pub objects: Vec<ObjectRecord>,
    /// What ended the page before: `overflow`, `manual`,
    /// `page_break_before`, `keep_lines` or `section`; `None` on the first.
    pub cause: Option<&'static str>,
    /// The body's first line or row part on the page.
    pub first_item: Option<ItemRecord>,
    /// The paragraphs of the body's first and last lines on the page.
    pub first_paragraph: Option<ParaRecord>,
    pub last_paragraph: Option<ParaRecord>,
    /// Every story's lines on the page, in the order they are laid out.
    pub lines: Vec<StoryLine>,
}

/// What holds a story's first line or row part on a page. Experimental.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ItemRecord {
    /// `paragraph`, `frame` (`w:framePr`), `table` or `floating_table`
    /// (`w:tblpPr`); docrs lays frames and floating tables out in the flow,
    /// but for a footer's frame beside its lines.
    pub kind: &'static str,
    /// A frame's or floating table's placement.
    pub place: Option<FramePlace>,
    /// Its paragraph anchors a text box.
    pub text_box: bool,
}

/// A body paragraph at the top or bottom of a page. Experimental.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ParaRecord {
    /// Its line's top and bottom on the page.
    pub top: f64,
    pub bottom: f64,
    pub in_table: bool,
    /// The first: it started on an earlier page; the last: it goes on.
    pub continued: bool,
    pub space_before: f64,
    pub space_after: f64,
    pub keep_next: bool,
    pub keep_lines: bool,
    pub widow_control: bool,
    pub page_break_before: bool,
}

/// A line on a page. Experimental.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct StoryLine {
    pub story: String,
    pub top: f64,
    pub height: f64,
    /// Its label's or text's left, the width to the end of its text, and
    /// the right edge its text may reach.
    pub x: f64,
    pub width: f64,
    pub right: f64,
    /// Its paragraph's space after, on its last line.
    pub space_after: Option<f64>,
    /// In a table cell (only told apart in the body).
    pub in_table: bool,
    /// Its list label and text as docrs' PDF carries them, to fingerprint;
    /// filled only when asked for, and never to be printed.
    pub text: Option<String>,
    /// The same as Word for Mac's PDF carries it, when that differs: a
    /// symbol font's codes as their low bytes.
    pub word_text: Option<String>,
}

/// A page's margins in points. Experimental.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Margins {
    pub top: f64,
    pub bottom: f64,
    pub header: f64,
    pub footer: f64,
    pub left: f64,
    pub right: f64,
}

/// A header or footer on a page. Experimental.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct StoryRecord {
    /// `header1`, `footer2`…
    pub story: String,
    pub part: String,
    /// The height its lines take from the header (footer) distance, as
    /// the body is pushed by: their content height with paragraph
    /// spacing, or the shown lines' when it is cut short.
    pub room: (f64, f64),
    /// `room` and its anchored objects with their distance from text.
    pub extent: (f64, f64),
    /// Its first line or row part on the page.
    pub first_item: Option<ItemRecord>,
}

/// An anchored object on a page, where the PDF painter draws it.
/// Experimental.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ObjectRecord {
    /// `body`, `header1`, `footnotes`…
    pub story: String,
    /// `wp:docPr id`.
    pub id: Option<u32>,
    /// `picture`, `text_box`, `rule` or `other`.
    pub kind: &'static str,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// `relativeFrom` across and down.
    pub from: (&'static str, &'static str),
    /// `none`, `top_and_bottom`, `square` or `contour`.
    pub wrap: &'static str,
    /// `wrapText`: `bothSides`, `left`, `right` or `largest`.
    pub wrap_text: Option<&'static str>,
    /// `wp:wrapPolygon`'s points on the page.
    pub polygon: Vec<(f64, f64)>,
    /// `distT`, `distB`, `distL` and `distR` in points.
    pub distance: [f64; 4],
    pub behind: bool,
    /// A header's or footer's: `band` (it keeps the body out of its
    /// height), `beside` (text would wrap beside it, not modelled) or
    /// `nothing`. `None` for the body's and notes', which take no room.
    pub keeps: Option<&'static str>,
    /// A header's or footer's anchored in a table cell or a text box,
    /// which the layout gives no band: it keeps `nothing`.
    pub nested: bool,
    /// Its band moved the body's top or bottom.
    pub took_room: bool,
}

/// What `layout --stories` reports of the whole document. Experimental.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct DocumentRecord {
    /// The settings' `w:compatSetting compatibilityMode`.
    pub compatibility_mode: Option<i64>,
    /// The font families measured with a substitute.
    pub missing_fonts: Vec<String>,
}

/// Every page's [`PageRecord`] of `main`, laid out for `target` with fields
/// settled. Experimental.
#[doc(hidden)]
pub fn page_records(
    txn: &Txn<'_>,
    main: &str,
    fonts: &FontSet,
    target: LayoutTarget,
    texts: bool,
    each: impl FnMut(PageRecord) -> Result<()>,
) -> Result<DocumentRecord> {
    let (settled, _) = settle(txn, main, fonts, target)?;
    let mut dump = FrameDump {
        model: &settled.model,
        open: None,
        page: None,
        furniture: Vec::new(),
        placer: Placer::default(),
        lines: Vec::new(),
        furniture_items: Vec::new(),
        row_bottom: f64::NEG_INFINITY,
        texts: texts.then(HashMap::new),
        each,
    };
    settled.paginate(&mut dump)?;
    dump.flush()?;
    Ok(DocumentRecord {
        compatibility_mode: settled.model.compatibility_mode,
        missing_fonts: settled.layout.missing_fonts,
    })
}

struct FrameDump<'m, F> {
    model: &'m Model,
    open: Option<PageRecord>,
    page: Option<flow::PageStart>,
    /// The page's header and footer objects, before its frame.
    furniture: Vec<(StoryId, u32, ObjectRecord)>,
    placer: Placer,
    /// The page's header and footer lines, before its frame.
    lines: Vec<StoryLine>,
    /// Their first items.
    furniture_items: Vec<(StoryId, ItemRecord)>,
    /// The bottom of the page's lowest body row part.
    row_bottom: f64,
    /// Each note's mark, when lines' texts are asked for.
    texts: Option<HashMap<NoteId, String>>,
    each: F,
}

impl<F: FnMut(PageRecord) -> Result<()>> FrameDump<'_, F> {
    fn flush(&mut self) -> Result<()> {
        match self.open.take() {
            Some(record) => (self.each)(record),
            None => Ok(()),
        }
    }

    fn story(&self, extent: Extent, floating: &[(StoryId, Floating)]) -> StoryRecord {
        let part = self
            .model
            .stories
            .iter()
            .find(|s| s.id == extent.story)
            .map_or_else(String::new, |s| s.part.clone());
        let (top, bottom) = floating
            .iter()
            .filter(|(story, _)| *story == extent.story)
            .map(|(_, f)| f.reach())
            .fold((extent.top, extent.bottom), |(top, bottom), (t, b)| {
                (top.min(t), bottom.max(b))
            });
        StoryRecord {
            story: story_name(extent.story),
            part,
            room: (extent.top, extent.bottom),
            extent: (top, bottom),
            first_item: self
                .furniture_items
                .iter()
                .find(|(story, _)| *story == extent.story)
                .map(|(_, item)| *item),
        }
    }

    fn object(&self, story: StoryId, anchor: &Anchor, rect: Rect) -> ObjectRecord {
        let kind = match self.model.objects[anchor.object as usize].kind {
            ObjectKind::Picture(_) => "picture",
            ObjectKind::TextBox(_) => "text_box",
            ObjectKind::Rule => "rule",
            ObjectKind::Unsupported => "other",
        };
        ObjectRecord {
            story: story_name(story),
            id: anchor.id,
            kind,
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
            from: (anchor.x.from.name(), anchor.y.from.name()),
            wrap: anchor.wrap.name(),
            wrap_text: anchor.wrap_text,
            polygon: anchor
                .polygon
                .iter()
                .map(|(x, y)| (rect.x + x * rect.width, rect.y + y * rect.height))
                .collect(),
            distance: anchor.distance,
            behind: anchor.behind,
            keeps: None,
            nested: false,
            took_room: false,
        }
    }

    /// A line or row part from `top` to `bottom` of `story`, `item` when
    /// it is the story's first on the page.
    fn used(&mut self, story: StoryId, top: f64, bottom: f64, item: ItemRecord) {
        if matches!(story, StoryId::Header(_) | StoryId::Footer(_)) {
            if !self.furniture_items.iter().any(|(s, _)| *s == story) {
                self.furniture_items.push((story, item));
            }
            return;
        }
        let Some(record) = self.open.as_mut().filter(|_| story == StoryId::Body) else {
            return;
        };
        record.body_used = Some(match record.body_used {
            Some((t, b)) => (t.min(top), b.max(bottom)),
            None => {
                record.first_item = Some(item);
                (top, bottom)
            }
        });
    }

    fn line_record(&self, at: Point, para: &Para, line: &Line, origins: &[f64]) -> StoryLine {
        let runs = self.texts.as_ref().map(|marks| {
            let (_, label_origins) = line.origins(para);
            let label = para
                .label
                .as_ref()
                .filter(|_| line.label.is_some())
                .map(|label| by_look(&label.pieces, &label_origins, 0.0, marks));
            (label, by_look(&line.drawn(para), origins, 0.0, marks))
        });
        let text = |carried: fn(&str, char) -> char| {
            let (label, body) = runs.as_ref()?;
            let body = self.carried_text(body, carried);
            Some(match label {
                Some(label) => format!("{} {body}", self.carried_text(label, carried)),
                None => body,
            })
        };
        let (text, word_text) = (text(pdf_text), text(word_pdf_text));
        let start = at.x + line.start;
        let x = line.label.map_or(start, |label| start.min(at.x + label));
        StoryLine {
            story: story_name(para.story),
            top: at.y,
            height: line.height,
            x,
            width: start + line.width - x,
            right: at.x + line.right,
            space_after: ends_para(para, line).then(|| para.after_spacing()),
            in_table: para.story == StoryId::Body && at.y < self.row_bottom - EPSILON,
            word_text: word_text.filter(|word| Some(word) != text.as_ref()),
            text,
        }
    }
}

fn ends_para(para: &Para, line: &Line) -> bool {
    line.pieces.end as usize >= para.pieces.len()
}

fn para_record(para: &Para, line: &StoryLine, continued: bool) -> ParaRecord {
    ParaRecord {
        top: line.top,
        bottom: line.top + line.height,
        in_table: line.in_table,
        continued,
        space_before: para.before,
        space_after: para.after_spacing(),
        keep_next: para.keep_next,
        keep_lines: para.keep_lines,
        widow_control: para.widow_control,
        page_break_before: para.page_break_before,
    }
}

impl<F> FrameDump<'_, F> {
    /// `runs`' characters as a PDF's text carries them, by `carried`.
    fn carried_text(&self, runs: &[super::RunRecord], carried: fn(&str, char) -> char) -> String {
        runs.iter()
            .flat_map(|run| {
                let look = &self.model.looks[run.look as usize];
                run.text
                    .chars()
                    .map(move |ch| carried(&self.model.faces[look.face(ch) as usize].family, ch))
            })
            .collect()
    }

    fn holds_text_box(&self, para: &Para) -> bool {
        para.anchors.iter().any(|anchor| {
            matches!(
                self.model.objects[anchor.object as usize].kind,
                ObjectKind::TextBox(_)
            )
        })
    }
}

impl<F: FnMut(PageRecord) -> Result<()>> Sink for FrameDump<'_, F> {
    fn page(&mut self, page: &flow::PageStart) -> Result<()> {
        self.flush()?;
        self.page = Some(*page);
        self.placer.new_page();
        self.furniture.clear();
        self.lines.clear();
        self.furniture_items.clear();
        self.row_bottom = f64::NEG_INFINITY;
        Ok(())
    }

    fn lines_moved(&mut self, by: f64) -> Result<()> {
        self.placer.lines_moved(by);
        Ok(())
    }

    fn margin_from(&mut self, top: f64) -> Result<()> {
        self.placer.margin_from(top);
        Ok(())
    }

    fn note(&mut self, note: NoteId, mark: &str) -> Result<()> {
        if let Some(marks) = self.texts.as_mut() {
            marks.insert(note, mark.to_string());
        }
        Ok(())
    }

    fn frame(&mut self, frame: &Frame<'_>) -> Result<()> {
        let Some(start) = self.page else {
            return Ok(());
        };
        let page = self.model.sections[start.section].page.on(start.odd);
        let objects = std::mem::take(&mut self.furniture)
            .into_iter()
            .map(|(story, object, record)| {
                let banded = frame
                    .floating
                    .iter()
                    .find(|(s, f)| *s == story && f.anchor.object == object);
                match banded {
                    Some((_, floating)) => ObjectRecord {
                        keeps: Some(floating.keeps.name()),
                        took_room: floating.took_room,
                        ..record
                    },
                    None => ObjectRecord {
                        keeps: Some(Keeps::Nothing.name()),
                        nested: true,
                        ..record
                    },
                }
            })
            .collect();
        self.open = Some(PageRecord {
            page: start.number,
            section: start.section,
            page_width: page.width,
            page_height: page.height,
            margins: Margins {
                top: signed(page.top, page.exact_top),
                bottom: signed(page.bottom, page.exact_bottom),
                header: page.header,
                footer: page.footer,
                left: page.left,
                right: page.right,
            },
            header: frame.header.map(|e| self.story(e, frame.floating)),
            footer: frame.footer.map(|e| self.story(e, frame.floating)),
            body_without_objects: (frame.open.top, frame.open.bottom),
            body: (frame.body.top, frame.body.bottom),
            body_used: None,
            objects,
            cause: start.cause.map(PageCause::name),
            first_item: None,
            first_paragraph: None,
            last_paragraph: None,
            lines: std::mem::take(&mut self.lines),
        });
        Ok(())
    }

    fn line(&mut self, at: Point, para: &Para, line: &Line) -> Result<()> {
        let item = ItemRecord {
            kind: if para.frame.is_some() {
                "frame"
            } else {
                "paragraph"
            },
            place: para.frame,
            text_box: self.holds_text_box(para),
        };
        self.used(para.story, at.y, at.y + line.height, item);
        let Some(start) = self.page else {
            return Ok(());
        };
        let page = self.model.sections[start.section].page.on(start.odd);
        let (origins, _) = line.origins(para);
        let record = self.line_record(at, para, line, &origins);
        match self.open.as_mut() {
            Some(open) => {
                if para.story == StoryId::Body {
                    let last = para_record(para, &record, !ends_para(para, line));
                    open.first_paragraph
                        .get_or_insert_with(|| para_record(para, &record, line.pieces.start > 0));
                    open.last_paragraph = Some(last);
                }
                open.lines.push(record);
            }
            None => self.lines.push(record),
        }
        let placed = self.placer.line(
            &page,
            start.odd,
            &self.model.objects,
            at,
            para,
            line,
            &origins,
        );
        for placed in placed {
            let record = self.object(para.story, placed.anchor, placed.rect);
            if placed.furniture {
                self.furniture
                    .push((para.story, placed.anchor.object, record));
            } else if let Some(open) = self.open.as_mut() {
                open.objects.push(record);
            }
        }
        Ok(())
    }

    fn row(&mut self, origin: Point, table: &Table, _: usize, slice: &RowSlice) -> Result<()> {
        let bottom = origin.y + slice.height;
        let item = ItemRecord {
            kind: if table.floating.is_some() {
                "floating_table"
            } else {
                "table"
            },
            place: table.floating,
            text_box: false,
        };
        self.used(table.story, origin.y, bottom, item);
        if table.story == StoryId::Body {
            self.row_bottom = self.row_bottom.max(bottom);
        }
        Ok(())
    }
}

/// A margin as `w:pgMar` gives it: negative when exact.
fn signed(margin: f64, exact: bool) -> f64 {
    if exact { -margin } else { margin }
}
