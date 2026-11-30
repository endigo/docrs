//! The built-in symbol font: a Type 3 font with the shapes of the
//! converter's bullets and ballot boxes, placed and sized as Word's fonts
//! draw them, and a box for any other symbol nothing else draws.

use super::to_unicode;
use crate::Result;
use crate::pdf::writer::{Dict, Object, Ref, Writer, name, write_number};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Bullet,
    Square,
    Ring,
    WhiteBullet,
    Ballot,
    BallotChecked,
    BallotCrossed,
    Unknown,
    /// A space: nothing.
    Blank,
}

impl Shape {
    /// The converter's shape for `meaning`: its list bullets (Symbol's •,
    /// Wingdings' ▪, Courier New's o and ◦) and its task-list boxes.
    pub(crate) fn of(meaning: char) -> Option<Shape> {
        Some(match meaning {
            '\u{2022}' => Shape::Bullet,
            '\u{25AA}' => Shape::Square,
            'o' => Shape::Ring,
            '\u{25E6}' => Shape::WhiteBullet,
            '\u{2610}' => Shape::Ballot,
            '\u{2611}' => Shape::BallotChecked,
            '\u{2612}' => Shape::BallotCrossed,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Shape::Bullet => "bullet",
            Shape::Square => "square",
            Shape::Ring => "ring",
            Shape::WhiteBullet => "whitebullet",
            Shape::Ballot => "ballot",
            Shape::BallotChecked => "ballotcheck",
            Shape::BallotCrossed => "ballotx",
            Shape::Unknown => "unknown",
            Shape::Blank => "space",
        }
    }

    /// The advance in thousandths of an em.
    pub(crate) fn width(self) -> f64 {
        match self {
            Shape::Bullet => 460.0,
            Shape::Square => 457.5,
            Shape::Ring | Shape::WhiteBullet => 600.0,
            Shape::Ballot | Shape::BallotChecked | Shape::BallotCrossed => 1000.0,
            Shape::Unknown => 600.0,
            Shape::Blank => 500.0,
        }
    }

    /// The glyph's bounding box and outline in thousandths of an em, from
    /// the glyphs of Word for Mac's fonts: Symbol U+F0B7, Wingdings U+F0A7,
    /// Courier New `o` and U+25E6, MS Gothic U+2610-2612.
    fn outline(self) -> ([f64; 4], Vec<Path>) {
        let ballot = |outer: [f64; 4], inner: [f64; 4]| vec![Path::Rect(outer), Path::Rect(inner)];
        match self {
            Shape::Bullet => (
                [52.0, 103.0, 409.0, 460.0],
                vec![Path::Ellipse([52.0, 103.0, 409.0, 460.0])],
            ),
            Shape::Square => (
                [84.5, 217.0, 373.5, 506.0],
                vec![Path::Rect([84.5, 217.0, 373.5, 506.0])],
            ),
            Shape::Ring => (
                [71.0, -16.0, 529.0, 438.0],
                vec![
                    Path::Ellipse([71.0, -16.0, 529.0, 438.0]),
                    Path::Ellipse([112.0, 25.0, 488.0, 396.0]),
                ],
            ),
            Shape::WhiteBullet => (
                [179.0, 190.0, 421.0, 431.5],
                vec![
                    Path::Ellipse([179.0, 190.0, 421.0, 431.5]),
                    Path::Ellipse([216.5, 227.0, 384.0, 394.5]),
                ],
            ),
            Shape::Ballot => (
                [133.0, 0.0, 871.0, 734.0],
                ballot([133.0, 0.0, 871.0, 734.0], [172.0, 47.0, 828.0, 688.0]),
            ),
            Shape::BallotChecked => {
                let mut paths = ballot([133.0, -8.0, 871.0, 727.0], [172.0, 39.0, 828.0, 680.0]);
                paths.push(Path::Line(
                    85.0,
                    vec![(210.0, 340.0), (335.0, 110.0), (885.0, 640.0)],
                ));
                ([78.0, -8.0, 930.0, 727.0], paths)
            }
            Shape::BallotCrossed => {
                let mut paths = ballot([133.0, -12.0, 867.0, 723.0], [172.0, 35.0, 824.0, 676.0]);
                paths.push(Path::Line(44.0, vec![(218.0, 70.0), (786.0, 637.0)]));
                paths.push(Path::Line(44.0, vec![(218.0, 637.0), (786.0, 70.0)]));
                ([133.0, -12.0, 867.0, 723.0], paths)
            }
            Shape::Unknown => (
                [75.0, 0.0, 525.0, 700.0],
                ballot([75.0, 0.0, 525.0, 700.0], [125.0, 50.0, 475.0, 650.0]),
            ),
            Shape::Blank => ([0.0; 4], Vec::new()),
        }
    }

    /// The glyph procedure: `d1`, then its closed paths filled even-odd and
    /// the outlines of its lines filled nonzero. A `d1` glyph takes the
    /// colour of its text (ISO 32000-1, 9.6.5); a stroke here would take the
    /// stroking colour in some viewers.
    fn procedure(self) -> Result<Vec<u8>> {
        let (bbox, paths) = self.outline();
        let mut out = Vec::new();
        for value in [self.width(), 0.0].into_iter().chain(bbox) {
            write_number(&mut out, value)?;
            out.push(b' ');
        }
        out.extend_from_slice(b"d1\n");
        let (lines, closed): (Vec<&Path>, Vec<&Path>) = paths
            .iter()
            .partition(|path| matches!(path, Path::Line(..)));
        for (paths, fill) in [(closed, "f*\n"), (lines, "f\n")] {
            if paths.is_empty() {
                continue;
            }
            for path in paths {
                path.write(&mut out)?;
            }
            out.extend_from_slice(fill.as_bytes());
        }
        Ok(out)
    }
}

enum Path {
    /// `[x0, y0, x1, y1]`.
    Rect([f64; 4]),
    /// Inscribed in `[x0, y0, x1, y1]`.
    Ellipse([f64; 4]),
    /// A polyline of a width, with butt caps and round joins.
    Line(f64, Vec<(f64, f64)>),
}

/// A quarter ellipse's control points lie this far along its radii.
const KAPPA: f64 = 0.552_284_75;

impl Path {
    fn write(&self, out: &mut Vec<u8>) -> Result<()> {
        let mut ops: Vec<(Vec<f64>, &str)> = Vec::new();
        match self {
            Path::Rect([x0, y0, x1, y1]) => ops.push((vec![*x0, *y0, x1 - x0, y1 - y0], "re")),
            Path::Ellipse([x0, y0, x1, y1]) => {
                let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                let (rx, ry) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
                let (kx, ky) = (rx * KAPPA, ry * KAPPA);
                ops.push((vec![cx + rx, cy], "m"));
                for segment in [
                    [rx, ky, kx, ry, 0.0, ry],
                    [-kx, ry, -rx, ky, -rx, 0.0],
                    [-rx, -ky, -kx, -ry, 0.0, -ry],
                    [kx, -ry, rx, -ky, rx, 0.0],
                ] {
                    let point =
                        |at: usize| segment[at] + if at.is_multiple_of(2) { cx } else { cy };
                    ops.push(((0..6).map(point).collect(), "c"));
                }
                ops.push((vec![], "h"));
            }
            Path::Line(width, points) => return outline_line(out, width / 2.0, points),
        }
        for (operands, operator) in ops {
            for value in operands {
                write_number(out, value)?;
                out.push(b' ');
            }
            out.extend_from_slice(operator.as_bytes());
            out.push(b'\n');
        }
        Ok(())
    }
}

/// The outline of the polyline through `points`, `half` to each side: a
/// rectangle per segment and a disc per join, all counterclockwise, so a
/// nonzero fill covers their union.
fn outline_line(out: &mut Vec<u8>, half: f64, points: &[(f64, f64)]) -> Result<()> {
    for segment in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (segment[0], segment[1]);
        let length = (x1 - x0).hypot(y1 - y0);
        let (dx, dy) = (-(y1 - y0) / length * half, (x1 - x0) / length * half);
        for (at, (x, y)) in [
            (x0 - dx, y0 - dy),
            (x1 - dx, y1 - dy),
            (x1 + dx, y1 + dy),
            (x0 + dx, y0 + dy),
        ]
        .into_iter()
        .enumerate()
        {
            for value in [x, y] {
                write_number(out, value)?;
                out.push(b' ');
            }
            out.extend_from_slice(if at == 0 { b"m\n" } else { b"l\n" });
        }
        out.extend_from_slice(b"h\n");
    }
    let joins = points.len().saturating_sub(1);
    for &(x, y) in points.iter().take(joins).skip(1) {
        Path::Ellipse([x - half, y - half, x + half, y + half]).write(out)?;
    }
    Ok(())
}

/// The codes drawn with the built-in fonts: each shape and the text it
/// extracts as gets one, from 1, and every 255 codes start a font of their
/// own.
#[derive(Default)]
pub(crate) struct Shapes {
    codes: Vec<(Shape, String)>,
}

/// One-byte codes from 1.
const CODES_PER_FONT: usize = 255;

impl Shapes {
    /// The font (from 0) and code that draw `shape` and extract as `text`.
    pub(crate) fn code(&mut self, shape: Shape, text: &str) -> (usize, u8) {
        let at = match self
            .codes
            .iter()
            .position(|(s, t)| *s == shape && t == text)
        {
            Some(at) => at,
            None => {
                self.codes.push((shape, text.to_string()));
                self.codes.len() - 1
            }
        };
        (at / CODES_PER_FONT, (at % CODES_PER_FONT + 1) as u8)
    }

    /// How many fonts the codes take.
    pub(crate) fn fonts(&self) -> usize {
        self.codes.len().div_ceil(CODES_PER_FONT)
    }

    /// Writes font `font`.
    pub(crate) fn write(&self, font: usize, writer: &mut Writer) -> Result<Ref> {
        let codes = self
            .codes
            .chunks(CODES_PER_FONT)
            .nth(font)
            .unwrap_or_default();
        let mut shapes: Vec<Shape> = Vec::new();
        for (shape, _) in codes {
            if !shapes.contains(shape) {
                shapes.push(*shape);
            }
        }
        let mut procs = Dict::new();
        let mut bbox = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for shape in &shapes {
            let proc = writer.alloc()?;
            writer.stream(proc, Dict::new(), &shape.procedure()?)?;
            procs.set(shape.name(), proc);
            let (own, _) = shape.outline();
            for at in 0..4 {
                bbox[at] = if at < 2 {
                    bbox[at].min(own[at])
                } else {
                    bbox[at].max(own[at])
                };
            }
        }
        let mut differences = vec![Object::from(1_i64)];
        differences.extend(codes.iter().map(|(shape, _)| name(shape.name())));
        let widths: Vec<Object> = codes
            .iter()
            .map(|(shape, _)| shape.width().into())
            .collect();
        let to_unicode = writer.alloc()?;
        let texts = codes
            .iter()
            .enumerate()
            .map(|(at, (_, text))| (at as u16 + 1, text.as_str()));
        writer.stream(to_unicode, Dict::new(), &to_unicode::cmap(texts, 1))?;
        let font = writer.alloc()?;
        writer.dict(
            font,
            Dict::new()
                .with("Type", name("Font"))
                .with("Subtype", name("Type3"))
                .with("FontBBox", bbox.map(Object::from).to_vec())
                .with(
                    "FontMatrix",
                    [0.001, 0.0, 0.0, 0.001, 0.0, 0.0]
                        .map(Object::from)
                        .to_vec(),
                )
                .with("CharProcs", procs)
                .with(
                    "Encoding",
                    Dict::new()
                        .with("Type", name("Encoding"))
                        .with("Differences", differences),
                )
                .with("FirstChar", 1_i64)
                .with("LastChar", codes.len() as i64)
                .with("Widths", widths)
                .with("ToUnicode", to_unicode)
                .with("Resources", Dict::new()),
        )?;
        Ok(font)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Viewers differ on the colour a stroke takes in a `d1` glyph.
    #[test]
    fn glyphs_only_fill_so_they_take_their_text_s_colour() {
        for shape in [
            Shape::Bullet,
            Shape::Square,
            Shape::Ring,
            Shape::WhiteBullet,
            Shape::Ballot,
            Shape::BallotChecked,
            Shape::BallotCrossed,
            Shape::Unknown,
            Shape::Blank,
        ] {
            let procedure = String::from_utf8(shape.procedure().unwrap()).unwrap();
            let painting: Vec<&str> = procedure
                .split_whitespace()
                .filter(|op| ["S", "s", "B", "B*", "b", "b*", "f", "f*"].contains(op))
                .collect();
            assert_eq!(
                painting.is_empty(),
                shape == Shape::Blank,
                "{shape:?}: {procedure}"
            );
            assert!(
                painting.iter().all(|op| op.starts_with('f')),
                "{shape:?}: {procedure}"
            );
        }
    }
}
