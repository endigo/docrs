//! Vector forms for COLR glyphs.

use std::collections::HashMap;

use skrifa::instance::Size;
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider, Tag};

use super::decorate;
use super::font::{FaceRef, FontResources};
use super::table::Cap;
use super::writer::{Dict, Object, Ref, Writer, name, write_name, write_numbers};
use crate::layout::colr::Layer;
use crate::{Error, Result};

#[derive(Default)]
pub(super) struct Forms {
    known: HashMap<(FaceRef, u16), usize>,
    forms: Vec<Ref>,
}

impl Forms {
    pub(super) fn add(
        &mut self,
        writer: &mut Writer,
        fonts: &FontResources,
        key: (FaceRef, u16),
        layers: &[Layer],
        cap: Cap,
    ) -> Result<usize> {
        if let Some(&at) = self.known.get(&key) {
            return Ok(at);
        }
        let (data, index, variation) = fonts.outline_source(key.0);
        let font = FontRef::from_index(data, index).map_err(|_| outline_error(key.1))?;
        let location = font
            .axes()
            .location(variation.iter().map(|(tag, value)| (Tag::new(tag), *value)));
        let outlines = font.outline_glyphs();
        let mut pen = Pen::new(cap);
        let mut alpha = Dict::new();
        for layer in layers {
            pen.out.extend_from_slice(b"q ");
            if let Some([r, g, b, a]) = layer.colour {
                decorate::colour(&mut pen.out, [r, g, b])?;
                pen.out.extend_from_slice(b"rg ");
                if a < 255 {
                    let state = format!("A{a}");
                    alpha.set(
                        &state,
                        Dict::new()
                            .with("Type", name("ExtGState"))
                            .with("ca", f64::from(a) / 255.0),
                    );
                    write_name(&mut pen.out, &state)?;
                    pen.out.extend_from_slice(b" gs ");
                }
            }
            let settings = DrawSettings::unhinted(Size::new(1000.0), &location);
            outlines
                .get(GlyphId::new(layer.glyph.into()))
                .ok_or_else(|| outline_error(layer.glyph))?
                .draw(settings, &mut pen)
                .map_err(|_| outline_error(layer.glyph))?;
            pen.out.extend_from_slice(b"f Q\n");
            cap.check(pen.out.len())?;
            if let Some(error) = pen.error {
                return Err(error);
            }
        }
        let bbox = if pen.bounds[0] <= pen.bounds[2] {
            pen.bounds
        } else {
            [0.0; 4]
        };
        let mut resources = Dict::new();
        if !alpha.is_empty() {
            resources.set("ExtGState", alpha);
        }
        let form = writer.alloc()?;
        writer.stream(
            form,
            Dict::new()
                .with("Type", name("XObject"))
                .with("Subtype", name("Form"))
                .with("BBox", bbox.map(Object::from).to_vec())
                .with(
                    "Matrix",
                    [0.001, 0.0, 0.0, 0.001, 0.0, 0.0]
                        .map(Object::from)
                        .to_vec(),
                )
                .with("Resources", resources),
            &pen.out,
        )?;
        let at = self.forms.len();
        self.forms.push(form);
        self.known.insert(key, at);
        Ok(at)
    }

    pub(super) fn resources(&self, xobjects: &mut Dict) {
        for (at, &form) in self.forms.iter().enumerate() {
            xobjects.set(&resource(at), form);
        }
    }
}

pub(super) fn draw(out: &mut Vec<u8>, form: usize, matrix: [f64; 6]) -> Result<()> {
    out.extend_from_slice(b"q ");
    write_numbers(out, matrix)?;
    out.extend_from_slice(b"cm ");
    write_name(out, &resource(form))?;
    out.extend_from_slice(b" Do Q\n");
    Ok(())
}

fn resource(at: usize) -> String {
    format!("Colr{at}")
}

fn outline_error(glyph: u16) -> Error {
    Error::malformed(
        "pdf_font_outline_unreadable",
        format!("the outline of COLR glyph {glyph} cannot be read"),
    )
}

struct Pen {
    out: Vec<u8>,
    cap: Cap,
    error: Option<Error>,
    bounds: [f64; 4],
    from: [f64; 2],
}

impl Pen {
    fn new(cap: Cap) -> Self {
        Self {
            out: Vec::new(),
            cap,
            error: None,
            bounds: [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
            from: [0.0; 2],
        }
    }

    fn path(&mut self, points: &[[f64; 2]], op: &[u8]) {
        if self.error.is_some() {
            return;
        }
        for &[x, y] in points {
            self.bounds[0] = self.bounds[0].min(x);
            self.bounds[1] = self.bounds[1].min(y);
            self.bounds[2] = self.bounds[2].max(x);
            self.bounds[3] = self.bounds[3].max(y);
            self.from = [x, y];
        }
        if let Err(error) = write_numbers(&mut self.out, points.iter().flatten().copied())
            .and_then(|()| self.cap.check(self.out.len() + op.len()))
        {
            self.error = Some(error);
            return;
        }
        self.out.extend_from_slice(op);
    }
}

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path(&[[x.into(), y.into()]], b"m\n");
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.path(&[[x.into(), y.into()]], b"l\n");
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let [x, y] = [f64::from(x), f64::from(y)];
        let [cx, cy] = [f64::from(cx), f64::from(cy)];
        let [sx, sy] = self.from;
        self.path(
            &[
                [(sx + 2.0 * cx) / 3.0, (sy + 2.0 * cy) / 3.0],
                [(x + 2.0 * cx) / 3.0, (y + 2.0 * cy) / 3.0],
                [x, y],
            ],
            b"c\n",
        );
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.path(
            &[
                [cx0.into(), cy0.into()],
                [cx1.into(), cy1.into()],
                [x.into(), y.into()],
            ],
            b"c\n",
        );
    }

    fn close(&mut self) {
        self.path(&[], b"h\n");
    }
}
