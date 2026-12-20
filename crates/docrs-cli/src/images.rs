use std::path::{Path, PathBuf};

use docrs::{Error, Result};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};

const PIXELS_PER_POINT: f32 = 110.0 / 72.0;
const MAX_SIDE: f32 = 2400.0;

pub fn draw(pdf: &[u8]) -> Result<Vec<Vec<u8>>> {
    let failed = |why: String| Error::internal("pdf_not_drawn", why);
    let pdf = Pdf::new(pdf.to_vec()).map_err(|error| failed(format!("{error:?}")))?;
    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    pdf.pages()
        .iter()
        .map(|page| {
            let (width, height) = page.render_dimensions();
            let scale = PIXELS_PER_POINT.min(MAX_SIDE / width.max(height));
            hayro::render(
                page,
                &cache,
                &interpreter,
                &RenderSettings::default(),
                &PixmapSettings {
                    x_scale: scale,
                    y_scale: scale,
                    bg_color: WHITE,
                },
            )
            .into_png()
            .map_err(|error| failed(format!("{error:?}")))
        })
        .collect()
}

pub fn save(images: &[Vec<u8>], dir: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)
        .map_err(|error| Error::io("write_failed", format!("creating {}", dir.display()), error))?;
    images
        .iter()
        .enumerate()
        .map(|(index, png)| {
            let path = dir.join(format!("page-{}.png", index + 1));
            docrs::package::save::write_atomic(&path, png, None)?;
            Ok(path)
        })
        .collect()
}
