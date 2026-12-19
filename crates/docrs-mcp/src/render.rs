use std::io::{Read, Write};
use std::process::Stdio;
use std::time::Duration;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::failure::{Failure, Outcome};

const TIME_LIMIT: Duration = Duration::from_secs(30);
const MAX_HEIGHT: f32 = 2400.0;

#[derive(Serialize, Deserialize)]
struct Header {
    total: u32,
    pages: Vec<PageHeader>,
}

#[derive(Serialize, Deserialize)]
struct PageHeader {
    page: u32,
    blank: bool,
    bytes: usize,
}

pub struct Rendered {
    pub total: u32,
    pub pages: Vec<Page>,
}

pub struct Page {
    pub page: u32,
    pub blank: bool,
    pub png: Vec<u8>,
}

pub fn worker(width: u32, wanted: &[u32]) -> Result<(), Box<dyn std::error::Error>> {
    let mut data = Vec::new();
    std::io::stdin().lock().read_to_end(&mut data)?;
    let pdf = Pdf::new(data).map_err(|error| error.to_string())?;
    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let mut header = Header {
        total: pdf.pages().len() as u32,
        pages: Vec::new(),
    };
    let mut images = Vec::new();
    for &number in wanted {
        let Some(page) = (number as usize)
            .checked_sub(1)
            .and_then(|index| pdf.pages().get(index))
        else {
            continue;
        };
        let (page_width, page_height) = page.render_dimensions();
        let scale = (width as f32 / page_width).min(MAX_HEIGHT / page_height);
        let pixmap = hayro::render(
            page,
            &cache,
            &interpreter,
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        let blank = pixmap.data_as_u8_slice().iter().all(|&byte| byte == 255);
        let png = pixmap.into_png().map_err(|error| format!("{error:?}"))?;
        header.pages.push(PageHeader {
            page: number,
            blank,
            bytes: png.len(),
        });
        images.push(png);
    }
    let header = serde_json::to_vec(&header)?;
    let mut out = std::io::stdout().lock();
    out.write_all(&(header.len() as u32).to_le_bytes())?;
    out.write_all(&header)?;
    for png in images {
        out.write_all(&png)?;
    }
    out.flush()?;
    Ok(())
}

pub async fn pages(pdf: Vec<u8>, width: u32, wanted: &[u32]) -> Outcome<Rendered> {
    let failed = |why: String| Failure::new("pdf_not_rendered", why);
    let list: Vec<String> = wanted.iter().map(u32::to_string).collect();
    let program = std::env::current_exe().map_err(|error| failed(error.to_string()))?;
    let mut child = tokio::process::Command::new(program)
        .args(["render-pages", "--width", &width.to_string(), "--pages"])
        .arg(list.join(","))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| failed(error.to_string()))?;
    let (Some(mut stdin), Some(mut stdout), Some(mut stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        return Err(failed("no connection to the page renderer".to_string()));
    };
    let mut output = Vec::new();
    let mut complaint = Vec::new();
    let work = async {
        let (_, read, _) = tokio::join!(
            async move {
                let _ = stdin.write_all(&pdf).await;
                drop(stdin);
            },
            stdout.read_to_end(&mut output),
            stderr.read_to_end(&mut complaint),
        );
        read?;
        child.wait().await
    };
    let status = tokio::time::timeout(TIME_LIMIT, work)
        .await
        .map_err(|_| {
            failed(format!(
                "the pages took longer than {} seconds",
                TIME_LIMIT.as_secs()
            ))
        })?
        .map_err(|error| failed(error.to_string()))?;
    if !status.success() {
        let complaint = String::from_utf8_lossy(&complaint);
        let line = complaint
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("the page renderer stopped");
        return Err(failed(line.to_string()));
    }
    parse(&output).ok_or_else(|| failed("the page renderer gave no pages".to_string()))
}

fn parse(output: &[u8]) -> Option<Rendered> {
    let (size, rest) = output.split_first_chunk::<4>()?;
    let (header, mut images) = rest.split_at_checked(u32::from_le_bytes(*size) as usize)?;
    let header: Header = serde_json::from_slice(header).ok()?;
    let mut pages = Vec::new();
    for page in header.pages {
        let (png, after) = images.split_at_checked(page.bytes)?;
        images = after;
        pages.push(Page {
            page: page.page,
            blank: page.blank,
            png: png.to_vec(),
        });
    }
    Some(Rendered {
        total: header.total,
        pages,
    })
}
