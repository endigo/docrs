use std::collections::HashMap;

use super::shapes::{CODES_PER_FONT, write_type3};
use super::{FaceRef, FontResources, PdfFont};
use crate::layout::colr::Layer;
use crate::pdf::decorate;
use crate::pdf::table::Cap;
use crate::pdf::writer::{Dict, Object, Ref, Writer, name, write_hex, write_name, write_number};
use crate::{Error, Result};

#[derive(Default)]
pub(in crate::pdf) struct Colours {
    glyphs: Vec<Painted>,
    known: HashMap<(FaceRef, u16, bool), usize>,
    codes: Vec<Code>,
    alpha: Dict,
}

pub(in crate::pdf) struct Glyph<'a> {
    pub face: FaceRef,
    pub glyph: u16,
    pub width: f64,
    pub layers: &'a [Layer],
}

struct Painted {
    face: FaceRef,
    width: f64,
    bounds: [f64; 4],
    proc: Ref,
    codes: Vec<usize>,
}

struct Code {
    glyph: usize,
    text: String,
}

impl Colours {
    pub(in crate::pdf) fn use_zero_width(
        &mut self,
        writer: &mut Writer,
        fonts: &mut FontResources,
        face: FaceRef,
        text: &str,
        cap: Cap,
    ) -> Result<(PdfFont, u16)> {
        self.use_glyph_inner(
            writer,
            fonts,
            Glyph {
                face,
                glyph: 0,
                width: 0.0,
                layers: &[],
            },
            text,
            true,
            cap,
        )
    }

    pub(in crate::pdf) fn use_glyph(
        &mut self,
        writer: &mut Writer,
        fonts: &mut FontResources,
        glyph: Glyph<'_>,
        text: &str,
        cap: Cap,
    ) -> Result<(PdfFont, u16)> {
        self.use_glyph_inner(writer, fonts, glyph, text, false, cap)
    }

    fn use_glyph_inner(
        &mut self,
        writer: &mut Writer,
        fonts: &mut FontResources,
        glyph: Glyph<'_>,
        text: &str,
        zero_width: bool,
        cap: Cap,
    ) -> Result<(PdfFont, u16)> {
        let key = (glyph.face, glyph.glyph, zero_width);
        let at = match self.known.get(&key) {
            Some(&at) => at,
            None => {
                let proc = self.paint(writer, fonts, &glyph, cap)?;
                let at = self.glyphs.len();
                self.glyphs.push(Painted {
                    face: glyph.face,
                    width: glyph.width,
                    bounds: fonts.bounds(glyph.face),
                    proc,
                    codes: Vec::new(),
                });
                self.known.insert(key, at);
                at
            }
        };
        let codes = &mut self.glyphs[at].codes;
        let code = match codes.iter().find(|&&code| self.codes[code].text == text) {
            Some(&code) => code,
            None => {
                let code = self.codes.len();
                self.codes.push(Code {
                    glyph: at,
                    text: text.to_string(),
                });
                codes.push(code);
                code
            }
        };
        Ok((
            PdfFont::Colour(code / CODES_PER_FONT),
            (code % CODES_PER_FONT + 1) as u16,
        ))
    }

    fn paint(
        &mut self,
        writer: &mut Writer,
        fonts: &mut FontResources,
        glyph: &Glyph<'_>,
        cap: Cap,
    ) -> Result<Ref> {
        let mut out = Vec::new();
        write_number(&mut out, glyph.width)?;
        out.extend_from_slice(b" 0 d0\n");
        let font = glyph.face.resource_name();
        for layer in glyph.layers {
            let cid = fonts.use_glyph(glyph.face, layer.glyph, "")?;
            out.extend_from_slice(b"q ");
            if let Some([r, g, b, a]) = layer.colour {
                decorate::colour(&mut out, [r, g, b])?;
                out.extend_from_slice(b"rg ");
                if a < 255 {
                    let state = format!("A{a}");
                    self.alpha.set(
                        &state,
                        Dict::new()
                            .with("Type", name("ExtGState"))
                            .with("ca", f64::from(a) / 255.0),
                    );
                    write_name(&mut out, &state)?;
                    out.extend_from_slice(b" gs ");
                }
            }
            out.extend_from_slice(b"BT ");
            write_name(&mut out, &font)?;
            out.extend_from_slice(b" 1000 Tf 100 Tz 0 Tr 1 0 0 1 0 0 Tm ");
            write_hex(&mut out, &cid.to_be_bytes());
            out.extend_from_slice(b" Tj ET Q\n");
            cap.check(out.len())?;
        }
        let proc = writer.alloc()?;
        writer.stream(proc, Dict::new(), &out)?;
        Ok(proc)
    }

    pub(in crate::pdf) fn finish(
        self,
        writer: &mut Writer,
        fonts: &[(String, Ref)],
    ) -> Result<Vec<(String, Ref)>> {
        if self.codes.is_empty() {
            return Ok(Vec::new());
        }
        let alpha = if self.alpha.is_empty() {
            None
        } else {
            let at = writer.alloc()?;
            writer.dict(at, self.alpha)?;
            Some(at)
        };
        let fonts: HashMap<&str, Ref> = fonts
            .iter()
            .map(|(name, at)| (name.as_str(), *at))
            .collect();
        self.codes
            .chunks(CODES_PER_FONT)
            .enumerate()
            .map(|(index, codes)| {
                let mut procs = Dict::new();
                let mut bases = Dict::new();
                let mut differences = vec![Object::from(1_i64)];
                let mut widths = Vec::new();
                let mut bounds = [0.0_f64; 4];
                for code in codes {
                    let glyph = &self.glyphs[code.glyph];
                    let font = glyph.face.resource_name();
                    let base = fonts.get(font.as_str()).ok_or_else(|| {
                        Error::internal("pdf_font_unchecked", "a COLR layer font was not embedded")
                    })?;
                    bases.set(&font, *base);
                    let label = format!("g{}", code.glyph);
                    procs.set(&label, glyph.proc);
                    differences.push(name(&label));
                    widths.push(glyph.width.into());
                    let [left, bottom, right, top] = glyph.bounds;
                    bounds = [
                        bounds[0].min(left),
                        bounds[1].min(bottom),
                        bounds[2].max(right),
                        bounds[3].max(top),
                    ];
                }
                let mut resources = Dict::new().with("Font", bases);
                if let Some(alpha) = alpha {
                    resources.set("ExtGState", alpha);
                }
                let texts = codes
                    .iter()
                    .enumerate()
                    .map(|(at, code)| (at as u16 + 1, code.text.as_str()));
                let font =
                    write_type3(writer, bounds, procs, differences, widths, texts, resources)?;
                Ok((PdfFont::Colour(index).resource_name(), font))
            })
            .collect()
    }
}
