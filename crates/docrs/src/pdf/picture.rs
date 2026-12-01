//! Pictures on the page: an inline one where layout put its box, an
//! anchored one where its position puts it, behind or in front of the text.

use std::collections::HashSet;

use super::image::{self, ImageResources};
use super::preflight::unsupported_image;
use super::writer::{Dict, Writer, write_name, write_number};
use super::{IMAGE_DOWNSAMPLED, PdfLimits, Tally};
use crate::layout::anchor::Placed;
pub(super) use crate::layout::anchor::Rect;
use crate::layout::model::{Object, ObjectKind, Picture};
use crate::txn::Txn;
use crate::{Error, Result};

/// An anchored object drawn on the open page.
struct Layer {
    furniture: bool,
    behind: bool,
    order: u32,
    content: Vec<u8>,
}

pub(super) struct Pictures {
    images: ImageResources,
    limits: PdfLimits,
    /// Parts already counted in a warning.
    warned: HashSet<String>,
    layers: Vec<Layer>,
    /// The bytes of `layers`' content.
    layered: usize,
    pub(super) tally: Tally,
    pub(super) notes: Tally,
}

/// A row-vector affine matrix, as `cm` takes it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Matrix([f64; 6]);

impl Matrix {
    fn translate(x: f64, y: f64) -> Matrix {
        Matrix([1.0, 0.0, 0.0, 1.0, x, y])
    }

    fn scale(x: f64, y: f64) -> Matrix {
        Matrix([x, 0.0, 0.0, y, 0.0, 0.0])
    }

    /// Clockwise as seen on the page; PDF's y axis points up.
    fn clockwise(degrees: f64) -> Matrix {
        let (sin, cos) = (-degrees.to_radians()).sin_cos();
        Matrix([cos, sin, -sin, cos, 0.0, 0.0])
    }

    /// `self`, then `next`.
    fn then(self, next: Matrix) -> Matrix {
        let [a, b, c, d, e, f] = self.0;
        let [a2, b2, c2, d2, e2, f2] = next.0;
        Matrix([
            a * a2 + b * c2,
            a * b2 + b * d2,
            c * a2 + d * c2,
            c * b2 + d * d2,
            e * a2 + f * c2 + e2,
            e * b2 + f * d2 + f2,
        ])
    }

    fn write(self, out: &mut Vec<u8>) -> Result<()> {
        for value in self.0 {
            write_number(out, value)?;
            out.push(b' ');
        }
        out.extend_from_slice(b"cm\n");
        Ok(())
    }
}

impl Pictures {
    pub(super) fn new(limits: PdfLimits) -> Self {
        Pictures {
            images: ImageResources::default(),
            limits,
            warned: HashSet::new(),
            layers: Vec::new(),
            layered: 0,
            tally: Tally::default(),
            notes: Tally::default(),
        }
    }

    /// An anchored object, into its layer on the open page.
    pub(super) fn anchored(
        &mut self,
        writer: &mut Writer,
        txn: &Txn<'_>,
        object: &Object,
        placed: &Placed<'_>,
        page_height: f64,
    ) -> Result<()> {
        let mut content = Vec::new();
        self.draw(writer, txn, object, placed.rect, page_height, &mut content)?;
        let (anchor, furniture) = (placed.anchor, placed.furniture);
        if !content.is_empty() {
            self.layered += content.len();
            self.layers.push(Layer {
                furniture,
                behind: anchor.behind,
                order: anchor.order,
                content,
            });
        }
        Ok(())
    }

    /// A header's or footer's text box, drawn in its own layer.
    pub(super) fn text_box(&mut self, behind: bool, order: u32, content: Vec<u8>) {
        self.layered += content.len();
        self.layers.push(Layer {
            furniture: true,
            behind,
            order,
            content,
        });
    }

    /// The bytes of the open page's layers.
    pub(super) fn layered(&self) -> usize {
        self.layered
    }

    /// The page's content stream: the headers' and footers' layer under
    /// the body's, each its behind-text objects, its text, then its
    /// in-front objects, by `relativeHeight`.
    pub(super) fn page_stream(&mut self, furniture: &[u8], body: &[u8]) -> Vec<u8> {
        let mut layers = std::mem::take(&mut self.layers);
        self.layered = 0;
        layers.sort_by_key(|layer| layer.order);
        let mut stream = Vec::new();
        for (in_furniture, text) in [(true, furniture), (false, body)] {
            for behind in [true, false] {
                if !behind {
                    stream.extend_from_slice(text);
                }
                for layer in layers
                    .iter()
                    .filter(|l| l.furniture == in_furniture && l.behind == behind)
                {
                    stream.extend_from_slice(&layer.content);
                }
            }
        }
        stream
    }

    /// The `/XObject` resources, when there are images.
    pub(super) fn resources(&self) -> Option<Dict> {
        let dict = self.images.resources();
        (!dict.is_empty()).then_some(dict)
    }

    /// `object` at `rect` into `out`, on a page `page_height` tall.
    pub(super) fn draw(
        &mut self,
        writer: &mut Writer,
        txn: &Txn<'_>,
        object: &Object,
        rect: Rect,
        page_height: f64,
        out: &mut Vec<u8>,
    ) -> Result<()> {
        let ObjectKind::Picture(picture) = &object.kind else {
            return Ok(());
        };
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return Ok(());
        }
        let frame = frame(picture, rect, page_height);
        match self.xobject(writer, txn, picture)? {
            Some(name) => drawn(out, frame, picture, rect, &name),
            None => placeholder(out, frame, rect),
        }
    }

    /// The XObject name of the picture's part, written the first time it
    /// is used; `None` when it cannot be drawn.
    fn xobject(
        &mut self,
        writer: &mut Writer,
        txn: &Txn<'_>,
        picture: &Picture,
    ) -> Result<Option<String>> {
        let Some(part) = &picture.part else {
            return Ok(None);
        };
        let Some(data) = txn.binary(part) else {
            return Ok(None);
        };
        match self.images.add(writer, part, &data, &self.limits) {
            Ok(placed) => {
                let (name, warnings) = (placed.name.clone(), placed.warnings.clone());
                let reduced = placed.reduced_from.map(|[width, height]| {
                    format!(
                        "{part}: {width} × {height} drawn as {} × {}",
                        placed.width, placed.height
                    )
                });
                if self.warned.insert(part.clone()) {
                    for code in warnings {
                        self.tally.note(code, "image", None, None);
                    }
                    if let Some(reduced) = reduced {
                        self.notes
                            .note(IMAGE_DOWNSAMPLED, "image", None, Some(reduced));
                    }
                }
                Ok(Some(name))
            }
            Err(err) if undrawable(&err) => {
                let content_type = txn.content_type(part).unwrap_or_default();
                // Preflight already counts the formats it knows by type.
                if unsupported_image(&content_type, part).is_none()
                    && self.warned.insert(part.clone())
                {
                    let subject = if err.reason() == image::UNSUPPORTED {
                        "image"
                    } else {
                        "unreadable image"
                    };
                    self.tally.note(image::UNSUPPORTED, subject, None, None);
                }
                Ok(None)
            }
            Err(err) => Err(err),
        }
    }
}

/// An inline object's extent in its box, whose bottom-left corner is at
/// `x`, `baseline`.
pub(super) fn inline_rect(object: &Object, x: f64, baseline: f64) -> Rect {
    let [left, _, _, bottom] = object.effect;
    Rect {
        x: x + left,
        y: baseline - bottom - object.height,
        width: object.width,
        height: object.height,
    }
}

/// A picture the PDF shows as a placeholder; every other error refuses.
fn undrawable(err: &Error) -> bool {
    matches!(err.reason(), image::UNSUPPORTED | image::MALFORMED)
}

/// The matrix from the picture's own space, `rect`'s size with its
/// origin at the bottom-left, to the page: flipped, then rotated
/// clockwise about the centre.
fn frame(picture: &Picture, rect: Rect, page_height: f64) -> Matrix {
    let centre = (
        rect.x + rect.width / 2.0,
        page_height - rect.y - rect.height / 2.0,
    );
    let flip = |on: bool| if on { -1.0 } else { 1.0 };
    Matrix::translate(-rect.width / 2.0, -rect.height / 2.0)
        .then(Matrix::scale(flip(picture.flip_h), flip(picture.flip_v)))
        .then(Matrix::clockwise(picture.rotation))
        .then(Matrix::translate(centre.0, centre.1))
}

/// A crop side's bounds: all of the image cut off, or ten times its size
/// added.
const CROP_SIDE: (f64, f64) = (-10.0, 1.0);

/// The least share of the image a crop shows and still draws: one in ten
/// thousand. Less, and the image stretched over the picture would be
/// beyond what a content stream writes.
const MIN_SHOWN: f64 = 1e-4;

/// The image stretched over the uncropped picture and clipped to `rect`.
fn drawn(
    out: &mut Vec<u8>,
    frame: Matrix,
    picture: &Picture,
    rect: Rect,
    name: &str,
) -> Result<()> {
    let [left, top, right, bottom] = picture
        .crop
        .map(|side| side.clamp(CROP_SIDE.0, CROP_SIDE.1));
    let (shown_x, shown_y) = (1.0 - left - right, 1.0 - top - bottom);
    if shown_x < MIN_SHOWN || shown_y < MIN_SHOWN {
        return Ok(());
    }
    let (width, height) = (rect.width / shown_x, rect.height / shown_y);
    out.extend_from_slice(b"q\n");
    frame.write(out)?;
    if picture.crop.iter().any(|&side| side > 0.0) {
        rectangle(out, rect)?;
        out.extend_from_slice(b"W n\n");
    }
    Matrix([width, 0.0, 0.0, height, -left * width, -bottom * height]).write(out)?;
    write_name(out, name)?;
    out.extend_from_slice(b" Do\nQ\n");
    Ok(())
}

/// A grey box with a cross, where a picture cannot be drawn.
fn placeholder(out: &mut Vec<u8>, frame: Matrix, rect: Rect) -> Result<()> {
    out.extend_from_slice(b"q\n");
    frame.write(out)?;
    out.extend_from_slice(b"0.9 g 0.6 G 0.5 w\n");
    rectangle(out, rect)?;
    out.extend_from_slice(b"B\n0 0 m ");
    for value in [rect.width, rect.height] {
        write_number(out, value)?;
        out.push(b' ');
    }
    out.extend_from_slice(b"l ");
    write_number(out, rect.width)?;
    out.extend_from_slice(b" 0 m 0 ");
    write_number(out, rect.height)?;
    out.extend_from_slice(b" l S\nQ\n");
    Ok(())
}

/// `0 0 width height re`.
fn rectangle(out: &mut Vec<u8>, rect: Rect) -> Result<()> {
    out.extend_from_slice(b"0 0 ");
    for value in [rect.width, rect.height] {
        write_number(out, value)?;
        out.push(b' ');
    }
    out.extend_from_slice(b"re\n");
    Ok(())
}

/// Clips what follows to `band`, given from the top of a page `page` tall.
pub(super) fn clip_to(out: &mut Vec<u8>, band: Rect, page: f64) -> Result<()> {
    for value in [band.x, page - band.y - band.height, band.width, band.height] {
        write_number(out, value)?;
        out.push(b' ');
    }
    out.extend_from_slice(b"re W n\n");
    Ok(())
}
