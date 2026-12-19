use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use base64::Engine;
use docrs::View;
use docrs::markdown::{InputFormat, MarkdownOptions};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::schemars::{self, JsonSchema};
use rmcp::{ErrorData, ServerHandler, tool, tool_handler, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::check;
use crate::documents::{self, Settings, Source};
use crate::edit::{self, Place, TableChange, Target};
use crate::failure::{Failure, Outcome};
use crate::fonts::Fonts;
use crate::paths::Workspace;
use crate::render::{self, Rendered};
use crate::session::{self, Books, Changed};

const MAX_PAGES_PER_VIEW: usize = 8;
const MAX_PAGES_CHECKED: u32 = 50;
const MAX_TEXT: usize = 60_000;
const CHECK_WIDTH: u32 = 200;
const EDIT_WIDTH: u32 = 800;

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Format {
    Markdown,
    Html,
    Tiptap,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CreateDocument {
    #[schemars(
        description = "The document's text. Give this or source_path. Pictures are read relative to the server's directory."
    )]
    source: Option<String>,
    #[schemars(
        description = "A Markdown (.md), HTML (.html) or TipTap JSON (.json) file to convert. Pictures are read relative to it."
    )]
    source_path: Option<String>,
    #[schemars(
        description = "How to read the source. Default: by source_path's extension, else markdown. In HTML, put color, background-color, font-size and font-family on a <span> around the text, and text-align on the paragraph, heading or cell; other CSS is left out."
    )]
    format: Option<Format>,
    #[schemars(description = "Where to write the Word file, such as report.docx.")]
    docx: Option<String>,
    #[schemars(description = "Where to write the PDF, such as report.pdf.")]
    pdf: Option<String>,
    #[schemars(
        description = "A .docx whose styles, margins, headers and footers the document takes."
    )]
    template: Option<String>,
    #[schemars(description = "Add a table of contents.")]
    toc: Option<bool>,
    #[schemars(description = "Add page numbers in the footer when the template has none.")]
    #[serde(default)]
    page_numbers: bool,
    #[schemars(
        description = "Write nothing if anything would be lost or changed, such as a missing picture or a substituted font."
    )]
    #[serde(default)]
    strict: bool,
    #[schemars(
        description = "Replace an existing file not made in this session. Only when the user wants it replaced."
    )]
    #[serde(default)]
    overwrite: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ViewPages {
    #[schemars(description = "A .docx or .pdf file.")]
    path: String,
    #[schemars(description = "Page numbers from 1, at most 8. Default: the first 4.")]
    pages: Option<Vec<u32>>,
    #[schemars(description = "Image width in pixels, 200 to 1600. Default: 1000.")]
    width: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CheckDocument {
    #[schemars(description = "A .docx or .pdf file. A .docx is checked in more depth.")]
    path: String,
    #[schemars(description = "Texts the document must hold, such as names, totals and dates.")]
    #[serde(default)]
    must_contain: Vec<String>,
    #[schemars(description = "Fail when the document is longer than this many pages.")]
    max_pages: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ReadDocument {
    #[schemars(description = "A .docx file, or a PDF made in this session.")]
    path: String,
    #[schemars(description = "Page numbers from 1. Default: every page.")]
    pages: Option<Vec<u32>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct InspectTemplate {
    #[schemars(description = "The .docx file to use as a template.")]
    path: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct BlockTarget {
    #[schemars(
        description = "Text in the block: a paragraph, heading or table cell. Enough of it to be the only match, or the whole text."
    )]
    text: Option<String>,
    #[schemars(
        description = "The block's number from read_document or the last edit, to choose between blocks with the same text. Alone only for a block without text, such as a picture."
    )]
    block: Option<usize>,
}

impl From<BlockTarget> for Target {
    fn from(target: BlockTarget) -> Target {
        Target {
            text: target.text,
            block: target.block,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddContent {
    #[schemars(description = "The document: a .docx, or a PDF made in this session.")]
    path: String,
    #[schemars(
        description = "The new content. Give this or source_path. Pictures are read relative to the server's directory."
    )]
    source: Option<String>,
    #[schemars(description = "A .md, .html or .json (TipTap) file holding the new content.")]
    source_path: Option<String>,
    #[schemars(
        description = "How to read the source. Default: by source_path's extension, else markdown. In HTML, put color, background-color, font-size and font-family on a <span> around the text, and text-align on the paragraph, heading or cell; other CSS is left out."
    )]
    format: Option<Format>,
    #[schemars(description = "Put the content after this block.")]
    after: Option<BlockTarget>,
    #[schemars(
        description = "Put the content before this block. Without after or before, it goes at the end."
    )]
    before: Option<BlockTarget>,
    #[schemars(
        description = "Change a Word file not made in this session. Only when the user wants that file changed."
    )]
    #[serde(default)]
    overwrite: bool,
    #[schemars(description = "Return a picture of the changed page. Default: true.")]
    picture: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ReplaceText {
    #[schemars(description = "The document: a .docx, or a PDF made in this session.")]
    path: String,
    #[schemars(
        description = "The text to change, within one paragraph or cell, as read_document shows it. It must match once, unless all is true."
    )]
    old_text: String,
    #[schemars(description = "The text to put there. Empty deletes old_text.")]
    new_text: String,
    #[schemars(description = "Only look in the block with this number.")]
    block: Option<usize>,
    #[schemars(
        description = "Replace every match, in headers, footers and notes too. Default: false."
    )]
    #[serde(default)]
    all: bool,
    #[schemars(
        description = "Change a Word file not made in this session. Only when the user wants that file changed."
    )]
    #[serde(default)]
    overwrite: bool,
    #[schemars(description = "Return a picture of the changed page. Default: true.")]
    picture: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ReplaceContent {
    #[schemars(description = "The document: a .docx, or a PDF made in this session.")]
    path: String,
    #[schemars(description = "The block to replace, or the first of them.")]
    from: BlockTarget,
    #[schemars(description = "The last block to replace. Default: only the from block.")]
    to: Option<BlockTarget>,
    #[schemars(
        description = "The new content. Give this or source_path. Pictures are read relative to the server's directory."
    )]
    source: Option<String>,
    #[schemars(description = "A .md, .html or .json (TipTap) file holding the new content.")]
    source_path: Option<String>,
    #[schemars(
        description = "How to read the source. Default: by source_path's extension, else markdown. In HTML, put color, background-color, font-size and font-family on a <span> around the text, and text-align on the paragraph, heading or cell; other CSS is left out."
    )]
    format: Option<Format>,
    #[schemars(
        description = "Change a Word file not made in this session. Only when the user wants that file changed."
    )]
    #[serde(default)]
    overwrite: bool,
    #[schemars(description = "Return a picture of the changed page. Default: true.")]
    picture: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct DeleteContent {
    #[schemars(description = "The document: a .docx, or a PDF made in this session.")]
    path: String,
    #[schemars(description = "The block to delete, or the first of them.")]
    from: BlockTarget,
    #[schemars(description = "The last block to delete. Default: only the from block.")]
    to: Option<BlockTarget>,
    #[schemars(
        description = "Change a Word file not made in this session. Only when the user wants that file changed."
    )]
    #[serde(default)]
    overwrite: bool,
    #[schemars(description = "Return a picture of the changed page. Default: true.")]
    picture: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct MoveContent {
    #[schemars(description = "The document: a .docx, or a PDF made in this session.")]
    path: String,
    #[schemars(description = "The block to move, or the first of them.")]
    from: BlockTarget,
    #[schemars(description = "The last block to move. Default: only the from block.")]
    to: Option<BlockTarget>,
    #[schemars(description = "Put it after this block.")]
    after: Option<BlockTarget>,
    #[schemars(
        description = "Put it before this block. Without after or before, it goes at the end."
    )]
    before: Option<BlockTarget>,
    #[schemars(
        description = "Change a Word file not made in this session. Only when the user wants that file changed."
    )]
    #[serde(default)]
    overwrite: bool,
    #[schemars(description = "Return a picture of the changed page. Default: true.")]
    picture: Option<bool>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum TableAction {
    SetCell,
    AddRow,
    DeleteRow,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EditTable {
    #[schemars(description = "The document: a .docx, or a PDF made in this session.")]
    path: String,
    #[schemars(
        description = "Text in the table, or the table's block number and some of its text."
    )]
    table: BlockTarget,
    #[schemars(
        description = "set_cell needs row, column and text; add_row needs values; delete_row needs row."
    )]
    action: TableAction,
    #[schemars(
        description = "Row number from 1, the heading row included. For add_row: the row to add after, by default the last."
    )]
    row: Option<usize>,
    #[schemars(description = "Column number from 1.")]
    column: Option<usize>,
    #[schemars(description = "The cell's new text.")]
    text: Option<String>,
    #[schemars(description = "The new row's cell texts, from the first column.")]
    #[serde(default)]
    values: Vec<String>,
    #[schemars(
        description = "Change a Word file not made in this session. Only when the user wants that file changed."
    )]
    #[serde(default)]
    overwrite: bool,
    #[schemars(description = "Return a picture of the changed page. Default: true.")]
    picture: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct UndoEdit {
    #[schemars(description = "The document: a .docx, or a PDF made in this session.")]
    path: String,
    #[schemars(description = "Return a picture of the changed page. Default: true.")]
    picture: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SaveAs {
    #[schemars(description = "The document: a .docx, or a PDF made in this session.")]
    path: String,
    #[schemars(
        description = "The file to write, ending in .pdf or .docx. Later edits of the document also redraw a PDF written from it."
    )]
    to: String,
    #[schemars(
        description = "Replace an existing file not made in this session. Only when the user wants it replaced."
    )]
    #[serde(default)]
    overwrite: bool,
}

struct Shared {
    workspace: Workspace,
    fonts: Fonts,
    books: Mutex<Books>,
}

#[derive(Clone)]
pub struct Server(Arc<Shared>);

#[derive(PartialEq, Eq)]
enum Kind {
    Docx,
    Pdf,
}

fn kind(path: &Path) -> Outcome<Kind> {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase());
    match extension.as_deref() {
        Some("docx" | "dotx" | "docm") => Ok(Kind::Docx),
        Some("pdf") => Ok(Kind::Pdf),
        _ => Err(Failure::new(
            "unknown_file_type",
            "expected a .docx or .pdf file",
        )),
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Outcome<T> + Send + 'static,
) -> Outcome<T> {
    tokio::task::spawn_blocking(work).await.unwrap_or_else(|_| {
        Err(Failure::new(
            "internal_panic",
            "docrs stopped on this document; this is a bug in docrs",
        ))
    })
}

fn reply(outcome: Outcome<Value>) -> Result<CallToolResult, ErrorData> {
    reply_with(outcome.map(|value| vec![ContentBlock::text(value.to_string())]))
}

fn reply_with(outcome: Outcome<Vec<ContentBlock>>) -> Result<CallToolResult, ErrorData> {
    Ok(match outcome {
        Ok(content) => CallToolResult::success(content),
        Err(Failure(error)) => CallToolResult::error(vec![ContentBlock::text(
            json!({"error": error}).to_string(),
        )]),
    })
}

fn pictures(rendered: Rendered) -> Vec<ContentBlock> {
    let mut content = Vec::new();
    for page in rendered.pages {
        content.push(ContentBlock::text(format!(
            "Page {} of {}",
            page.page, rendered.total
        )));
        content.push(ContentBlock::image(
            base64::engine::general_purpose::STANDARD.encode(page.png),
            "image/png",
        ));
    }
    content
}

#[tool_router]
impl Server {
    pub fn new(workspace: Workspace, fonts: Fonts) -> Server {
        Server(Arc::new(Shared {
            workspace,
            fonts,
            books: Mutex::default(),
        }))
    }

    #[tool(
        description = "Start a document: make a Word file, a PDF or both from Markdown, HTML or TipTap JSON, optionally in the style of a Word template. Reports what was left out or changed. Look at the result with view_pages, then change it with the editing tools instead of making it again.",
        annotations(read_only_hint = false, open_world_hint = false)
    )]
    async fn create_document(
        &self,
        Parameters(request): Parameters<CreateDocument>,
    ) -> Result<CallToolResult, ErrorData> {
        let shared = self.0.clone();
        reply(blocking(move || shared.create(request)).await)
    }

    #[tool(
        description = "See a document: draws pages of a Word file or PDF as images. Word files are drawn by docrs, close to but not exactly as Word lays them out.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn view_pages(
        &self,
        Parameters(request): Parameters<ViewPages>,
    ) -> Result<CallToolResult, ErrorData> {
        reply_with(self.view(request).await)
    }

    #[tool(
        description = "Check a finished document: that it opens, its headings, leftover placeholder text, what a PDF leaves out, blank or nearly empty pages and text off the page, plus the texts and page limit you expect. Gives a verdict of pass, warn or fail.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn check_document(
        &self,
        Parameters(request): Parameters<CheckDocument>,
    ) -> Result<CallToolResult, ErrorData> {
        reply(self.check(request).await)
    }

    #[tool(
        description = "Read a document's current text as numbered blocks (paragraphs, headings, tables) with their page and style, and its headers, footers and notes. Read before editing, like a source file.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn read_document(
        &self,
        Parameters(request): Parameters<ReadDocument>,
    ) -> Result<CallToolResult, ErrorData> {
        let shared = self.0.clone();
        reply(blocking(move || shared.read(&request)).await)
    }

    #[tool(
        description = "See what create_document would take from a Word template: the style for each kind of element, headers and footers, the cover page, and problems to fix.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn inspect_template(
        &self,
        Parameters(request): Parameters<InspectTemplate>,
    ) -> Result<CallToolResult, ErrorData> {
        let shared = self.0.clone();
        reply(blocking(move || shared.inspect(&request.path)).await)
    }

    #[tool(
        description = "Add a piece to a document: paragraphs, headings, lists, tables, pictures or whole sections, at the end or next to a block. Saves the Word file, redraws its PDF and returns a picture of the changed page.",
        annotations(read_only_hint = false, open_world_hint = false)
    )]
    async fn add_content(
        &self,
        Parameters(request): Parameters<AddContent>,
    ) -> Result<CallToolResult, ErrorData> {
        let picture = request.picture.unwrap_or(true);
        reply_with(self.edit(picture, move |shared| shared.add(request)).await)
    }

    #[tool(
        description = "Change words in place and keep their formatting. Works in paragraphs, table cells, headers, footers and notes. Saves and redraws.",
        annotations(read_only_hint = false, open_world_hint = false)
    )]
    async fn replace_text(
        &self,
        Parameters(request): Parameters<ReplaceText>,
    ) -> Result<CallToolResult, ErrorData> {
        let picture = request.picture.unwrap_or(true);
        reply_with(
            self.edit(picture, move |shared| shared.replace_text(request))
                .await,
        )
    }

    #[tool(
        description = "Replace a block, or a run of blocks, with new content: rewrite a section, restyle a heading, rebuild a table. Saves and redraws.",
        annotations(read_only_hint = false, open_world_hint = false)
    )]
    async fn replace_content(
        &self,
        Parameters(request): Parameters<ReplaceContent>,
    ) -> Result<CallToolResult, ErrorData> {
        let picture = request.picture.unwrap_or(true);
        reply_with(
            self.edit(picture, move |shared| shared.replace_content(request))
                .await,
        )
    }

    #[tool(
        description = "Delete a block, or a run of blocks. Saves and redraws.",
        annotations(read_only_hint = false, open_world_hint = false)
    )]
    async fn delete_content(
        &self,
        Parameters(request): Parameters<DeleteContent>,
    ) -> Result<CallToolResult, ErrorData> {
        let picture = request.picture.unwrap_or(true);
        reply_with(
            self.edit(picture, move |shared| shared.delete(request))
                .await,
        )
    }

    #[tool(
        description = "Move a block, or a run of blocks such as a whole section, to another place exactly as it is. Saves and redraws.",
        annotations(read_only_hint = false, open_world_hint = false)
    )]
    async fn move_content(
        &self,
        Parameters(request): Parameters<MoveContent>,
    ) -> Result<CallToolResult, ErrorData> {
        let picture = request.picture.unwrap_or(true);
        reply_with(
            self.edit(picture, move |shared| shared.move_content(request))
                .await,
        )
    }

    #[tool(
        description = "Change one table cell, or add or delete a row, and keep the table's formatting. Saves and redraws.",
        annotations(read_only_hint = false, open_world_hint = false)
    )]
    async fn edit_table(
        &self,
        Parameters(request): Parameters<EditTable>,
    ) -> Result<CallToolResult, ErrorData> {
        let picture = request.picture.unwrap_or(true);
        reply_with(
            self.edit(picture, move |shared| shared.edit_table(request))
                .await,
        )
    }

    #[tool(
        description = "Take back the last change to a document; call it again to go further back. Saves and redraws.",
        annotations(read_only_hint = false, open_world_hint = false)
    )]
    async fn undo_edit(
        &self,
        Parameters(request): Parameters<UndoEdit>,
    ) -> Result<CallToolResult, ErrorData> {
        let picture = request.picture.unwrap_or(true);
        reply_with(
            self.edit(picture, move |shared| shared.undo(&request))
                .await,
        )
    }

    #[tool(
        description = "Write a document under another name: a Word file as a PDF, or a copy to work on so the user's file stays as it is.",
        annotations(read_only_hint = false, open_world_hint = false)
    )]
    async fn save_as(
        &self,
        Parameters(request): Parameters<SaveAs>,
    ) -> Result<CallToolResult, ErrorData> {
        let shared = self.0.clone();
        reply(blocking(move || shared.save_as(&request)).await)
    }

    async fn edit(
        &self,
        picture: bool,
        work: impl FnOnce(&Shared) -> Outcome<Changed> + Send + 'static,
    ) -> Outcome<Vec<ContentBlock>> {
        let shared = self.0.clone();
        let mut changed = blocking(move || work(&shared)).await?;
        let mut images = Vec::new();
        if let (true, Some(pdf)) = (picture, changed.pdf) {
            match render::pages(pdf, EDIT_WIDTH, &changed.pages).await {
                Ok(rendered) => images = pictures(rendered),
                Err(failure) => changed.report["picture"] = json!(failure.message()),
            }
        }
        let mut content = vec![ContentBlock::text(changed.report.to_string())];
        content.extend(images);
        Ok(content)
    }

    async fn view(&self, request: ViewPages) -> Outcome<Vec<ContentBlock>> {
        let wanted = request.pages.unwrap_or_else(|| vec![1, 2, 3, 4]);
        if wanted.is_empty() || wanted.len() > MAX_PAGES_PER_VIEW || wanted.contains(&0) {
            return Err(Failure::new(
                "invalid_pages",
                format!("give 1 to {MAX_PAGES_PER_VIEW} page numbers, counted from 1"),
            ));
        }
        let width = request.width.unwrap_or(1000);
        if !(200..=1600).contains(&width) {
            return Err(Failure::new(
                "invalid_width",
                "width must be 200 to 1600 pixels",
            ));
        }
        let shared = self.0.clone();
        let pdf = blocking(move || shared.pdf_of(&request.path)).await?;
        let rendered = render::pages(pdf, width, &wanted).await?;
        if rendered.pages.is_empty() {
            return Err(Failure::new(
                "page_not_found",
                format!("the document has {} pages", rendered.total),
            ));
        }
        Ok(pictures(rendered))
    }

    async fn check(&self, request: CheckDocument) -> Outcome<Value> {
        let expected = check::expected(request.must_contain, request.max_pages)?;
        let path = self.0.workspace.input(&request.path)?;
        let shared = self.0.clone();
        let word = match kind(&path)? {
            Kind::Docx => Some(blocking(move || Ok(documents::open(&path))).await?),
            Kind::Pdf => shared.word_of(&path).map(|bytes| {
                let document = session::open(&bytes?)?;
                Ok((document, Vec::new()))
            }),
        };
        let verdict = match word {
            Some(opened) => blocking(move || check::docx(opened, &expected, &shared.fonts)).await?,
            None => {
                let pdf = blocking(move || shared.pdf_of(&request.path)).await?;
                let pages: Vec<u32> = (1..=MAX_PAGES_CHECKED).collect();
                check::pdf(render::pages(pdf, CHECK_WIDTH, &pages).await, &expected)
            }
        };
        Ok(json!(verdict))
    }
}

#[tool_handler(
    name = "docrs",
    instructions = "Build and change Word and PDF documents the way you edit code: in small steps, looking at each result. 1) Start with create_document, giving both a docx and a pdf name and the user's template if there is one; it can hold the whole text or only the first part. For a file that exists, make a copy with save_as, or edit it with overwrite: true if the user wants that. 2) Read the numbered blocks with read_document. 3) Change one thing at a time: add_content, replace_text, replace_content, move_content, delete_content, edit_table. Each saves the Word file, redraws the PDF and returns a picture of the changed page: look at it before the next step, and use undo_edit if it is wrong. Name a block by its text. 4) At the end look at every page with view_pages and call check_document with the facts that must be there. A PDF can be edited when it was made in this session, because its Word version is kept. Paths are relative to the server's directory. Word may break lines and pages slightly differently from the pictures."
)]
impl ServerHandler for Server {}

impl Shared {
    fn create(&self, request: CreateDocument) -> Outcome<Value> {
        if request.docx.is_none() && request.pdf.is_none() {
            return Err(Failure::new(
                "no_output",
                "give docx, pdf or both as file names to write",
            ));
        }
        let (source, input) = self.source(request.source, request.source_path, request.format)?;
        let mut inputs: Vec<PathBuf> = input.into_iter().collect();
        let template = request
            .template
            .as_deref()
            .map(|path| self.workspace.input(path))
            .transpose()?;
        inputs.extend(template.clone());
        let output = |path: &Option<String>, extension| {
            path.as_deref()
                .map(|path| {
                    self.workspace
                        .output(path, extension, request.overwrite, &inputs)
                })
                .transpose()
        };
        let docx = output(&request.docx, "docx")?;
        let pdf = output(&request.pdf, "pdf")?;
        let settings = Settings {
            template,
            toc: request.toc,
            page_numbers: request.page_numbers,
            strict: request.strict,
        };
        let built = documents::build(&source, &settings, &self.fonts)?;
        let mut files = Vec::new();
        let word = built.document.patch_bytes()?.0;
        if let Some(target) = &docx {
            files.push((target.clone(), word.clone()));
        }
        let mut warnings: Vec<Value> = built
            .report
            .warnings
            .iter()
            .map(|warning| json!({"code": warning.code, "message": warning.message, "line": warning.line}))
            .collect();
        let mut pages = None;
        if let Some(target) = &pdf {
            let drawn = documents::draw(&built.document, &self.fonts, request.strict)?;
            pages = drawn.report.pages;
            warnings.extend(
                drawn
                    .report
                    .warnings
                    .iter()
                    .map(|warning| json!({"code": warning.code, "message": warning.message})),
            );
            files.push((target.clone(), drawn.pdf));
        }
        let mut books = self.books();
        let mut written = Vec::new();
        for (target, bytes) in files {
            self.workspace.write(&target, &bytes)?;
            written.push(json!({"path": self.workspace.show(&target), "bytes": bytes.len()}));
        }
        books.made(docx, pdf, word);
        Ok(json!({
            "files": written,
            "pages": pages,
            "counts": built.report.counts,
            "styles_added": built.report.created_styles,
            "warnings": warnings,
        }))
    }

    fn books(&self) -> std::sync::MutexGuard<'_, Books> {
        self.books.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn word_of(&self, pdf: &Path) -> Option<Outcome<Vec<u8>>> {
        self.books().word_of(pdf)
    }

    fn source(
        &self,
        text: Option<String>,
        path: Option<String>,
        format: Option<Format>,
    ) -> Outcome<(Source, Option<PathBuf>)> {
        match (text, path) {
            (Some(text), None) => {
                documents::within_limit(text.len() as u64)?;
                let source = Source {
                    text,
                    format: input_format(format, None),
                    images: self.workspace.root().to_path_buf(),
                };
                Ok((source, None))
            }
            (None, Some(path)) => {
                let path = self.workspace.input(&path)?;
                let source = Source {
                    text: documents::read_source(&path)?,
                    format: input_format(format, Some(&path)),
                    images: path.parent().map(Path::to_path_buf).unwrap_or_default(),
                };
                Ok((source, Some(path)))
            }
            _ => Err(Failure::new(
                "one_source",
                "give either source or source_path",
            )),
        }
    }

    fn change(
        &self,
        path: &str,
        overwrite: bool,
        apply: impl FnOnce(&mut docrs::Document) -> Outcome<Vec<Value>>,
    ) -> Outcome<Changed> {
        let path = self.workspace.input(path)?;
        kind(&path)?;
        self.books()
            .change(&path, &self.workspace, &self.fonts, overwrite, apply)
    }

    fn add(&self, request: AddContent) -> Outcome<Changed> {
        let (source, _) = self.source(request.source, request.source_path, request.format)?;
        let place = place(request.before, request.after)?;
        self.change(&request.path, request.overwrite, |document| {
            edit::add(document, &source, &place)
        })
    }

    fn replace_text(&self, request: ReplaceText) -> Outcome<Changed> {
        self.change(&request.path, request.overwrite, |document| {
            edit::replace_text(
                document,
                &request.old_text,
                &request.new_text,
                request.block,
                request.all,
            )
        })
    }

    fn replace_content(&self, request: ReplaceContent) -> Outcome<Changed> {
        let (source, _) = self.source(request.source, request.source_path, request.format)?;
        let (from, to) = (request.from.into(), request.to.map(Target::from));
        self.change(&request.path, request.overwrite, |document| {
            edit::replace_content(document, &from, to.as_ref(), &source)
        })
    }

    fn delete(&self, request: DeleteContent) -> Outcome<Changed> {
        let (from, to) = (request.from.into(), request.to.map(Target::from));
        self.change(&request.path, request.overwrite, |document| {
            edit::delete(document, &from, to.as_ref())
        })
    }

    fn move_content(&self, request: MoveContent) -> Outcome<Changed> {
        let (from, to) = (request.from.into(), request.to.map(Target::from));
        let place = place(request.before, request.after)?;
        self.change(&request.path, request.overwrite, |document| {
            edit::move_content(document, &from, to.as_ref(), &place)
        })
    }

    fn edit_table(&self, request: EditTable) -> Outcome<Changed> {
        let missing = |what: &str| Failure::new("missing_argument", format!("give {what}"));
        let change = match request.action {
            TableAction::SetCell => TableChange::SetCell {
                row: request.row.ok_or_else(|| missing("row"))?,
                column: request.column.ok_or_else(|| missing("column"))?,
                text: request.text.ok_or_else(|| missing("text"))?,
            },
            TableAction::AddRow if request.values.is_empty() => return Err(missing("values")),
            TableAction::AddRow => TableChange::AddRow {
                after: request.row,
                values: request.values,
            },
            TableAction::DeleteRow => TableChange::DeleteRow {
                row: request.row.ok_or_else(|| missing("row"))?,
            },
        };
        let table = request.table.into();
        self.change(&request.path, request.overwrite, |document| {
            edit::change_table(document, &table, &change)
        })
    }

    fn undo(&self, request: &UndoEdit) -> Outcome<Changed> {
        let path = self.workspace.input(&request.path)?;
        kind(&path)?;
        self.books().undo(&path, &self.workspace, &self.fonts)
    }

    fn save_as(&self, request: &SaveAs) -> Outcome<Value> {
        let from = self.workspace.input(&request.path)?;
        let mut books = self.books();
        let (word, kept) = match kind(&from)? {
            Kind::Docx => (documents::read(&from)?, true),
            Kind::Pdf => (
                books
                    .word_of(&from)
                    .unwrap_or_else(|| Err(session::no_word_version()))?,
                false,
            ),
        };
        let document = session::open(&word)?;
        let target = |extension| {
            self.workspace.output(
                &request.to,
                extension,
                request.overwrite,
                std::slice::from_ref(&from),
            )
        };
        let mut warnings = Vec::new();
        let mut pages = None;
        let (target, bytes) = if kind(Path::new(&request.to))? == Kind::Pdf {
            let target = target("pdf")?;
            let drawn = documents::draw(&document, &self.fonts, false)?;
            pages = drawn.report.pages;
            warnings.extend(
                drawn
                    .report
                    .warnings
                    .iter()
                    .map(|warning| json!({"code": warning.code, "message": warning.message})),
            );
            self.workspace.write(&target, &drawn.pdf)?;
            if kept {
                books.attach(&from, None, Some(target.clone()));
            }
            (target, drawn.pdf.len())
        } else {
            let target = target("docx")?;
            self.workspace.write(&target, &word)?;
            if !kept {
                books.attach(&from, Some(target.clone()), None);
            }
            (target, word.len())
        };
        Ok(json!({
            "files": [{"path": self.workspace.show(&target), "bytes": bytes}],
            "pages": pages,
            "warnings": warnings,
        }))
    }

    fn pdf_of(&self, path: &str) -> Outcome<Vec<u8>> {
        let path = self.workspace.input(path)?;
        match kind(&path)? {
            Kind::Pdf => documents::read(&path),
            Kind::Docx => {
                let (document, _) = documents::open(&path)?;
                Ok(documents::draw(&document, &self.fonts, false)?.pdf)
            }
        }
    }

    fn read(&self, request: &ReadDocument) -> Outcome<Value> {
        let path = self.workspace.input(&request.path)?;
        let document = match kind(&path)? {
            Kind::Docx => documents::open(&path)?.0,
            Kind::Pdf => {
                let word = self
                    .word_of(&path)
                    .unwrap_or_else(|| Err(session::no_word_version()))?;
                session::open(&word)?
            }
        };
        let items = edit::items(&document)?;
        let drawn = documents::draw(&document, &self.fonts, false);
        let pages = drawn
            .as_ref()
            .map(|drawn| session::pages(&document, &items, drawn))
            .unwrap_or_default();
        let mut room = MAX_TEXT;
        let mut truncated = false;
        let mut blocks = Vec::new();
        for index in 0..items.len() {
            let page = pages.get(&index);
            let wanted = match (&request.pages, page) {
                (Some(wanted), Some((from, to))) => {
                    wanted.iter().any(|page| (from..=to).contains(&page))
                }
                (Some(_), None) => false,
                (None, _) => true,
            };
            if !wanted {
                continue;
            }
            let block = session::block(&items, index, &pages, false);
            let size = block.to_string().len();
            if size > room {
                truncated = true;
                break;
            }
            room -= size;
            blocks.push(block);
        }
        let main = edit::main_part(&document);
        let mut others = serde_json::Map::new();
        for block in document.blocks(View::Current)? {
            let text = block.text.trim();
            if block.part() == main || text.is_empty() || text.len() > room {
                continue;
            }
            room -= text.len();
            let name = Path::new(block.part())
                .file_stem()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let story = others.entry(name).or_insert_with(|| json!([]));
            if let Value::Array(texts) = story {
                texts.push(json!(text));
            }
        }
        Ok(json!({
            "pages": drawn.as_ref().ok().and_then(|drawn| drawn.report.pages),
            "pages_unknown_because": drawn.as_ref().err().map(Failure::message),
            "total_blocks": items.len(),
            "blocks": blocks,
            "headers_footers_notes": others,
            "truncated": truncated,
        }))
    }

    fn inspect(&self, path: &str) -> Outcome<Value> {
        let (document, set_aside) = documents::open(&self.workspace.input(path)?)?;
        let mut inspection = docrs::markdown::inspect(&document, &MarkdownOptions::default())?;
        inspection["set_aside"] = json!(set_aside);
        Ok(inspection)
    }
}

fn place(before: Option<BlockTarget>, after: Option<BlockTarget>) -> Outcome<Place> {
    match (before, after) {
        (None, None) => Ok(Place::End),
        (Some(target), None) => Ok(Place::Before(target.into())),
        (None, Some(target)) => Ok(Place::After(target.into())),
        (Some(_), Some(_)) => Err(Failure::new("one_place", "give before or after, not both")),
    }
}

fn input_format(given: Option<Format>, path: Option<&Path>) -> InputFormat {
    let extension = path
        .and_then(Path::extension)
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase());
    match (given, extension.as_deref()) {
        (Some(Format::Markdown), _) => InputFormat::Markdown,
        (Some(Format::Html), _) | (None, Some("html" | "htm")) => InputFormat::Html,
        (Some(Format::Tiptap), _) | (None, Some("json")) => InputFormat::Tiptap,
        (None, _) => InputFormat::Markdown,
    }
}
