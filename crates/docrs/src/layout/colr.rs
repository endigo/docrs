//! COLR version 0 solid layers and the default CPAL palette.

use super::fonts::{FontError, Parsed, be16, be32};

#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(feature = "pdf"), allow(dead_code))]
pub(crate) struct Layer {
    pub(crate) glyph: u16,
    pub(crate) colour: Option<[u8; 4]>,
}

#[derive(Debug)]
pub(super) struct Colr {
    bases: Vec<Base>,
    layers: Vec<Layer>,
}

#[derive(Debug)]
struct Base {
    glyph: u16,
    first: u16,
    count: u16,
}

impl Colr {
    pub(super) fn read(
        colr: &[u8],
        cpal: &[u8],
        glyphs: u32,
        budget: &mut usize,
    ) -> Parsed<Option<Self>> {
        let Some((bases, layers)) = records(colr) else {
            return Ok(None);
        };
        *budget = budget
            .checked_sub(layers.len() / 4)
            .ok_or(FontError::TooLarge)?;
        Ok(Self::parse(bases, layers, palette(cpal), glyphs))
    }

    fn parse(bases: &[u8], layers: &[u8], palette: Option<&[u8]>, glyphs: u32) -> Option<Self> {
        let palette = palette?;
        let layers = layers
            .as_chunks::<4>()
            .0
            .iter()
            .map(|record| {
                let glyph = be16(record, 0)?;
                let index = be16(record, 2)?;
                let colour = if index == 0xFFFF {
                    None
                } else {
                    let at = usize::from(index) * 4;
                    let &[b, g, r, a] = palette.get(at..at + 4)? else {
                        return None;
                    };
                    Some([r, g, b, a])
                };
                (u32::from(glyph) < glyphs).then_some(Layer { glyph, colour })
            })
            .collect::<Option<Vec<_>>>()?;
        let mut previous = None;
        let mut parsed = Vec::with_capacity(bases.len() / 6);
        for record in bases.as_chunks::<6>().0 {
            let glyph = be16(record, 0)?;
            if u32::from(glyph) >= glyphs || previous.is_some_and(|prev| prev >= glyph) {
                return None;
            }
            previous = Some(glyph);
            let first = be16(record, 2)?;
            let count = be16(record, 4)?;
            if count != 0 && usize::from(first) + usize::from(count) <= layers.len() {
                parsed.push(Base {
                    glyph,
                    first,
                    count,
                });
            }
        }
        Some(Self {
            bases: parsed,
            layers,
        })
    }

    pub(super) fn layers(&self, glyph: u16) -> Option<&[Layer]> {
        let base = &self.bases[self
            .bases
            .binary_search_by_key(&glyph, |base| base.glyph)
            .ok()?];
        let first = usize::from(base.first);
        Some(&self.layers[first..first + usize::from(base.count)])
    }
}

fn records(colr: &[u8]) -> Option<(&[u8], &[u8])> {
    let header = match be16(colr, 0)? {
        0 => 14,
        1 => 34,
        _ => return None,
    };
    let bases = usize::from(be16(colr, 2)?);
    let layers = usize::from(be16(colr, 12)?);
    if bases == 0 || layers == 0 {
        return None;
    }
    let base_at = be32(colr, 4)? as usize;
    let layer_at = be32(colr, 8)? as usize;
    if base_at < header || layer_at < header {
        return None;
    }
    let base_end = base_at.checked_add(bases * 6)?;
    let layer_end = layer_at.checked_add(layers * 4)?;
    if base_at < layer_end && layer_at < base_end {
        return None;
    }
    Some((colr.get(base_at..base_end)?, colr.get(layer_at..layer_end)?))
}

fn palette(cpal: &[u8]) -> Option<&[u8]> {
    let version = be16(cpal, 0)?;
    if version > 1 {
        return None;
    }
    let entries = usize::from(be16(cpal, 2)?);
    let palettes = usize::from(be16(cpal, 4)?);
    let colours = usize::from(be16(cpal, 6)?);
    let at = be32(cpal, 8)? as usize;
    let first = usize::from(be16(cpal, 12)?);
    let header = 12 + 2 * palettes + if version == 1 { 12 } else { 0 };
    if palettes == 0 || entries == 0 || at < header || first + entries > colours {
        return None;
    }
    let records = cpal.get(at..at.checked_add(colours * 4)?)?;
    records.get(first * 4..(first + entries) * 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLR: &[u8] = &[
        0, 0, 0, 1, 0, 0, 0, 14, 0, 0, 0, 20, 0, 2, 0, 1, 0, 0, 0, 2, 0, 2, 0, 0, 0, 3, 255, 255,
    ];
    const CPAL: &[u8] = &[0, 0, 0, 1, 0, 1, 0, 1, 0, 0, 0, 14, 0, 0, 10, 20, 30, 40];

    #[test]
    fn truncated_colr_and_cpal_tables_do_not_panic_or_yield_partial_layers() {
        for end in 0..COLR.len() {
            assert!(
                Colr::read(&COLR[..end], CPAL, 4, &mut 20)
                    .unwrap()
                    .is_none(),
                "COLR {end}"
            );
        }
        for end in 0..CPAL.len() {
            assert!(
                Colr::read(COLR, &CPAL[..end], 4, &mut 20)
                    .unwrap()
                    .is_none(),
                "CPAL {end}"
            );
        }
    }

    #[test]
    fn layer_records_cannot_bypass_the_face_parse_budget() {
        assert!(matches!(
            Colr::read(COLR, CPAL, 4, &mut 1),
            Err(FontError::TooLarge)
        ));
        let colr = Colr::read(COLR, CPAL, 4, &mut 2).unwrap().unwrap();
        assert_eq!(colr.layers(1).unwrap().len(), 2);
    }
}
