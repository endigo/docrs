//! The built-in symbol font: a Type 3 font with the shapes of the
//! converter's bullets and ballot boxes and of the symbols a run's font may
//! lack, placed and sized as Word's fonts draw them, and a box for any
//! other symbol nothing else draws.

use std::f64::consts::PI;

use super::to_unicode;
use crate::Result;
use crate::layout::fonts::{SYNTHETIC_BOLD_SYMBOL_ADVANCE, fallback_symbol, gothic_advance};
use crate::pdf::writer::{Dict, Object, Ref, Writer, name, write_number};

/// The least ink-free margin a fitted fallback symbol keeps on each side,
/// in thousandths of an em.
const SIDE_BEARING: f64 = 50.0;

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
    /// A fallback symbol as MS Gothic draws it, at an advance in
    /// millionths of an em, emboldened for a bold run.
    Fallback {
        ch: char,
        width: u32,
        bold: bool,
    },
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

    /// MS Gothic's shape of fallback symbol `ch`, at `advance` (ems).
    pub(crate) fn fallback(ch: char, advance: f64, bold: bool) -> Option<Shape> {
        fallback_symbol(ch).then(|| Shape::Fallback {
            ch,
            width: (advance * 1e6).round() as u32,
            bold,
        })
    }

    fn name(self) -> String {
        let name = match self {
            Shape::Bullet => "bullet",
            Shape::Square => "square",
            Shape::Ring => "ring",
            Shape::WhiteBullet => "whitebullet",
            Shape::Ballot => "ballot",
            Shape::BallotChecked => "ballotcheck",
            Shape::BallotCrossed => "ballotx",
            Shape::Unknown => "unknown",
            Shape::Blank => "space",
            Shape::Fallback { ch, width, bold } => {
                let weight = if bold { ".bold" } else { "" };
                return format!("uni{:04X}.{width}{weight}", ch as u32);
            }
        };
        name.to_string()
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
            Shape::Fallback { width, .. } => f64::from(width) / 1000.0,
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
            Shape::Fallback { ch, .. } => {
                let paths = match ch {
                    '\u{2610}'..='\u{2612}' => {
                        Shape::of(ch).map_or_else(Vec::new, |s| s.outline().1)
                    }
                    _ => gothic(ch),
                };
                (bounds(&paths), paths)
            }
        }
    }

    /// The scale and shift that fit a fallback symbol's shape to its
    /// advance: none at MS Gothic's own; else centred, and shrunk to keep
    /// [`SIDE_BEARING`] on each side.
    fn fit(self) -> Option<(f64, f64)> {
        let Shape::Fallback { ch, .. } = self else {
            return None;
        };
        let width = self.width();
        if (width - 1000.0 * gothic_advance(ch)).abs() < 0.5 {
            return None;
        }
        let ([x0, _, x1, _], _) = self.outline();
        let scale = ((width - 2.0 * SIDE_BEARING) / (x1 - x0)).min(1.0);
        Some((scale, (width - (x1 - x0) * scale) / 2.0 - x0 * scale))
    }

    /// The bounding box as drawn, fitted and emboldened.
    fn bbox(self) -> [f64; 4] {
        let ([x0, y0, x1, y1], _) = self.outline();
        let [x0, y0, x1, y1] = match self.fit() {
            Some((scale, dx)) => [x0 * scale + dx, y0 * scale, x1 * scale + dx, y1 * scale],
            None => [x0, y0, x1, y1],
        };
        let half = self.bold_ink() / 2.0;
        [x0, y0 - half, x1 + 2.0 * half, y1 + half]
    }

    /// The ink a bold fallback symbol adds across and up, in thousandths of
    /// an em: Word for Mac's extra advance.
    fn bold_ink(self) -> f64 {
        match self {
            Shape::Fallback { bold: true, .. } => 1000.0 * SYNTHETIC_BOLD_SYMBOL_ADVANCE,
            _ => 0.0,
        }
    }

    /// Where the shape is filled: once, or, emboldened, around a circle of
    /// half [`Shape::bold_ink`] moved right by as much, so the ink widens
    /// into the extra advance.
    fn offsets(self) -> Vec<(f64, f64)> {
        let half = self.bold_ink() / 2.0;
        if half == 0.0 {
            return vec![(0.0, 0.0)];
        }
        (0..8)
            .map(|at| {
                let angle = f64::from(at) * PI / 4.0;
                (half + half * angle.cos(), half * angle.sin())
            })
            .collect()
    }

    /// The glyph procedure: `d1`, then at each of its [`Shape::offsets`]
    /// its closed paths filled even-odd and the outlines of its lines filled
    /// nonzero. A `d1` glyph takes the colour of its text (ISO 32000-1,
    /// 9.6.5); a stroke here would take the stroking colour in some viewers,
    /// and text rendering modes do not apply to it (9.3.6), so a bold one is
    /// filled again, not stroked.
    fn procedure(self) -> Result<Vec<u8>> {
        let (_, paths) = self.outline();
        let mut out = Vec::new();
        for value in [self.width(), 0.0].into_iter().chain(self.bbox()) {
            write_number(&mut out, value)?;
            out.push(b' ');
        }
        out.extend_from_slice(b"d1\n");
        let (lines, closed): (Vec<&Path>, Vec<&Path>) = paths
            .iter()
            .partition(|path| matches!(path, Path::Line(..)));
        let fit = self
            .fit()
            .map(|(scale, dx)| [scale, 0.0, 0.0, scale, dx, 0.0]);
        let offsets = self.offsets();
        let moved = offsets.len() > 1;
        for (x, y) in offsets {
            let place = moved.then_some([1.0, 0.0, 0.0, 1.0, x, y]);
            if moved {
                out.extend_from_slice(b"q\n");
            }
            for matrix in [place, fit].into_iter().flatten() {
                for value in matrix {
                    write_number(&mut out, value)?;
                    out.push(b' ');
                }
                out.extend_from_slice(b"cm\n");
            }
            for (paths, fill) in [(&closed, "f*\n"), (&lines, "f\n")] {
                if paths.is_empty() {
                    continue;
                }
                for path in paths {
                    path.write(&mut out)?;
                }
                out.extend_from_slice(fill.as_bytes());
            }
            if moved {
                out.extend_from_slice(b"Q\n");
            }
        }
        Ok(out)
    }
}

/// MS Gothic's glyph of fallback symbol `ch`, from its bounding box and
/// stroke widths (Word for Mac's copy).
fn gothic(ch: char) -> Vec<Path> {
    let line = |width, points: &[(f64, f64)]| Path::Line(width, points.to_vec());
    let ring = |outer: [f64; 4], inner| vec![Path::Ellipse(outer), Path::Ellipse(inner)];
    let frame = |outer: [f64; 4], inner| vec![Path::Rect(outer), Path::Rect(inner)];
    let outlined = |outer: Vec<(f64, f64)>, inner| vec![Path::Polygon(outer), Path::Polygon(inner)];
    match ch {
        '\u{2713}' => vec![line(90.0, &[(205.0, 245.0), (305.0, 25.0), (815.0, 705.0)])],
        '\u{2714}' => vec![line(
            125.0,
            &[(200.0, 430.0), (270.0, 80.0), (840.0, 640.0)],
        )],
        '\u{2715}' => cross(88.0, [180.0, 39.0, 820.0, 676.0]),
        '\u{2716}' => cross(249.0, [234.0, 96.0, 764.0, 623.0]),
        '\u{2717}' => vec![
            line(80.0, &[(273.0, -31.0), (750.0, 637.0)]),
            line(80.0, &[(410.0, 613.0), (672.0, 94.0)]),
        ],
        '\u{2718}' => vec![
            line(120.0, &[(258.0, 51.0), (773.0, 625.0)]),
            line(120.0, &[(313.0, 637.0), (645.0, 98.0)]),
        ],
        '\u{2190}' => vec![arrow(945.0, 47.0, &LONG_HEAD, false, |u, v| (u, 357.0 + v))],
        '\u{2192}' => vec![arrow(59.0, 957.0, &LONG_HEAD, false, |u, v| (u, 357.0 + v))],
        '\u{2191}' => vec![arrow(-62.0, 809.0, &LONG_HEAD, false, |u, v| {
            (504.0 + v, u)
        })],
        '\u{2193}' => vec![arrow(809.0, -62.0, &LONG_HEAD, false, |u, v| {
            (504.0 + v, u)
        })],
        '\u{2194}' => vec![arrow(12.0, 488.0, &SHORT_HEAD, true, |u, v| (u, 361.0 + v))],
        '\u{21D2}' => vec![
            Path::Rect([82.0, 219.0, 780.0, 297.0]),
            Path::Rect([82.0, 430.0, 780.0, 508.0]),
            line(80.0, &[(635.0, 131.0), (867.0, 363.0), (635.0, 596.0)]),
        ],
        '\u{25A0}' => vec![Path::Rect([145.0, -16.0, 863.0, 703.0])],
        '\u{25A1}' => frame([129.0, -16.0, 875.0, 730.0], [207.0, 59.0, 797.0, 652.0]),
        '\u{25AA}' => vec![Path::Rect([172.0, 281.0, 328.0, 438.0])],
        '\u{25AB}' => frame([172.0, 281.0, 328.0, 438.0], [199.0, 309.0, 301.0, 410.0]),
        '\u{25CF}' => vec![Path::Ellipse([94.0, -51.0, 906.0, 762.0])],
        '\u{25CB}' => ring([82.0, -62.0, 918.0, 773.0], [172.0, 27.0, 828.0, 684.0]),
        '\u{25E6}' => ring([141.0, 246.0, 359.0, 465.0], [168.0, 273.0, 332.0, 438.0]),
        '\u{25C6}' => vec![Path::Polygon(diamond(504.0, 355.0, 422.0))],
        '\u{25C7}' => outlined(diamond(500.0, 355.0, 449.0), diamond(500.0, 355.0, 340.0)),
        '\u{2605}' => vec![Path::Polygon(star(496.0, 333.0, 468.0))],
        '\u{2606}' => outlined(star(500.0, 313.0, 464.0), star(500.0, 313.0, 251.0)),
        '\u{25B2}' => vec![Path::Polygon(vec![
            (94.0, 31.0),
            (914.0, 31.0),
            (504.0, 742.0),
        ])],
        '\u{25B3}' => outlined(
            vec![(74.0, 35.0), (922.0, 35.0), (500.0, 750.0)],
            vec![(211.0, 109.0), (785.0, 109.0), (500.0, 598.0)],
        ),
        '\u{25BC}' => vec![Path::Polygon(vec![
            (94.0, 680.0),
            (918.0, 680.0),
            (506.0, -23.0),
        ])],
        '\u{25BD}' => outlined(
            vec![(74.0, 711.0), (922.0, 711.0), (500.0, -8.0)],
            vec![(211.0, 637.0), (785.0, 637.0), (500.0, 145.0)],
        ),
        '\u{25B6}' => vec![Path::Polygon(vec![
            (47.0, 121.0),
            (47.0, 594.0),
            (465.0, 359.0),
        ])],
        '\u{25C0}' => vec![Path::Polygon(vec![
            (449.0, 121.0),
            (449.0, 594.0),
            (31.0, 359.0),
        ])],
        '\u{25BA}' => vec![Path::Polygon(vec![
            (98.0, 168.0),
            (98.0, 547.0),
            (453.0, 359.0),
        ])],
        _ => Vec::new(),
    }
}

/// Two strokes of `width` across `[x0, y0, x1, y1]`.
fn cross(width: f64, [x0, y0, x1, y1]: [f64; 4]) -> Vec<Path> {
    vec![
        Path::Line(width, vec![(x0, y0), (x1, y1)]),
        Path::Line(width, vec![(x0, y1), (x1, y0)]),
    ]
}

/// The corners of a square standing on its point, `half` from its centre
/// to each.
fn diamond(x: f64, y: f64, half: f64) -> Vec<(f64, f64)> {
    vec![(x - half, y), (x, y + half), (x + half, y), (x, y - half)]
}

/// A five-pointed star, point up, its outer points `radius` from the centre.
fn star(x: f64, y: f64, radius: f64) -> Vec<(f64, f64)> {
    (0..10)
        .map(|at| {
            let reach = if at % 2 == 0 { radius } else { 0.38 * radius };
            let angle = PI / 2.0 + f64::from(at) * PI / 5.0;
            (x + reach * angle.cos(), y + reach * angle.sin())
        })
        .collect()
}

/// An arrowhead's barbs, back from the tip along the shaft and out from its
/// axis: the outer and inner corners, then where they meet the shaft.
struct Head {
    outer: (f64, f64),
    inner: (f64, f64),
    join: f64,
    half_shaft: f64,
}

const LONG_HEAD: Head = Head {
    outer: (223.0, 170.0),
    inner: (238.0, 154.0),
    join: 148.0,
    half_shaft: 37.0,
};

const SHORT_HEAD: Head = Head {
    outer: (168.0, 170.0),
    inner: (184.0, 154.0),
    join: 113.0,
    half_shaft: 37.0,
};

/// The outline of an arrow from `tail` to `tip` along its axis, with a head
/// at the tail too when `both`; `place` maps a point along and across the
/// axis onto the glyph.
fn arrow(
    tail: f64,
    tip: f64,
    head: &Head,
    both: bool,
    place: impl Fn(f64, f64) -> (f64, f64),
) -> Path {
    let toward = (tip - tail).signum();
    let side = |end: f64, back: f64, across: f64| {
        let barbs = [
            (end, 0.0),
            (end - back * head.outer.0, across * head.outer.1),
            (end - back * head.inner.0, across * head.inner.1),
            (end - back * head.join, across * head.half_shaft),
        ];
        barbs.into_iter()
    };
    let mut points: Vec<(f64, f64)> = side(tip, toward, -1.0).collect();
    if both {
        points.extend(side(tail, -toward, -1.0).rev());
        points.extend(side(tail, -toward, 1.0).skip(1));
    } else {
        points.extend([(tail, -head.half_shaft), (tail, head.half_shaft)]);
    }
    points.extend(side(tip, toward, 1.0).skip(1).rev());
    Path::Polygon(points.into_iter().map(|(u, v)| place(u, v)).collect())
}

/// The box around `paths`, a line's ends padded by half its width.
fn bounds(paths: &[Path]) -> [f64; 4] {
    let mut bbox = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut cover = |x: f64, y: f64, pad: f64| {
        bbox = [
            bbox[0].min(x - pad),
            bbox[1].min(y - pad),
            bbox[2].max(x + pad),
            bbox[3].max(y + pad),
        ];
    };
    for path in paths {
        match path {
            Path::Rect([x0, y0, x1, y1]) | Path::Ellipse([x0, y0, x1, y1]) => {
                cover(*x0, *y0, 0.0);
                cover(*x1, *y1, 0.0);
            }
            Path::Polygon(points) => points.iter().for_each(|&(x, y)| cover(x, y, 0.0)),
            Path::Line(width, points) => points.iter().for_each(|&(x, y)| cover(x, y, width / 2.0)),
        }
    }
    bbox
}

enum Path {
    /// `[x0, y0, x1, y1]`.
    Rect([f64; 4]),
    /// Inscribed in `[x0, y0, x1, y1]`.
    Ellipse([f64; 4]),
    Polygon(Vec<(f64, f64)>),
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
            Path::Polygon(points) => {
                for (at, &(x, y)) in points.iter().enumerate() {
                    ops.push((vec![x, y], if at == 0 { "m" } else { "l" }));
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
            procs.set(&shape.name(), proc);
            let own = shape.bbox();
            for at in 0..4 {
                bbox[at] = if at < 2 {
                    bbox[at].min(own[at])
                } else {
                    bbox[at].max(own[at])
                };
            }
        }
        let mut differences = vec![Object::from(1_i64)];
        differences.extend(codes.iter().map(|(shape, _)| name(&shape.name())));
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

    /// Each fallback symbol, regular and bold, at MS Gothic's advance and
    /// at the narrowest and widest Word's cascade gives.
    fn fallback_shapes() -> impl Iterator<Item = Shape> {
        ('\u{2190}'..='\u{2718}').flat_map(|ch| {
            [gothic_advance(ch), 0.472, 1.0]
                .into_iter()
                .flat_map(move |advance| [false, true].map(|bold| (advance, bold)))
                .filter_map(move |(advance, bold)| Shape::fallback(ch, advance, bold))
        })
    }

    #[test]
    fn every_fallback_symbol_is_inked_within_its_advance_and_ms_gothic_s_line() {
        assert_eq!(fallback_shapes().count(), 2 * 3 * 33);
        for shape in fallback_shapes() {
            let [x0, y0, x1, y1] = shape.bbox();
            let advance = shape.width() + shape.bold_ink();
            assert!(!shape.outline().1.is_empty(), "{shape:?}");
            assert!(x0 >= 0.0 && x1 <= advance, "{shape:?}");
            assert!(y0 >= -36.0 / 0.256 && y1 <= 220.0 / 0.256, "{shape:?}");
        }
    }

    #[test]
    fn a_bold_fallback_symbol_is_filled_again_around_its_place_widening_by_word_s_extra_advance() {
        let regular = Shape::fallback('\u{25A0}', 1.0, false).unwrap();
        let bold = Shape::fallback('\u{25A0}', 1.0, true).unwrap();
        assert_ne!(regular.name(), bold.name());
        let [x0, y0, x1, y1] = regular.bbox();
        let [bx0, by0, bx1, by1] = bold.bbox();
        assert_eq!([bx0, bx1 - x1], [x0, 20.0]);
        assert_eq!([y0 - by0, by1 - y1], [10.0, 10.0]);
        let fills = |shape: Shape| {
            let procedure = String::from_utf8(shape.procedure().unwrap()).unwrap();
            procedure
                .split_whitespace()
                .filter(|op| *op == "f*")
                .count()
        };
        assert_eq!((fills(regular), fills(bold)), (1, 8));
    }

    #[test]
    fn a_fallback_symbol_keeps_ms_gothic_s_place_at_its_advance_and_is_centred_at_another() {
        let own = Shape::fallback('\u{2713}', gothic_advance('\u{2713}'), false).unwrap();
        assert_eq!(own.fit(), None);
        assert_eq!(own.bbox(), own.outline().0);
        let narrow = Shape::fallback('\u{2713}', 0.749, false).unwrap();
        let [x0, _, x1, _] = narrow.bbox();
        assert!((x0 - SIDE_BEARING).abs() < 1e-9 && (749.0 - x1 - SIDE_BEARING).abs() < 1e-9);
        let wide = Shape::fallback('\u{2194}', 1.0, false).unwrap();
        let [x0, _, x1, _] = wide.bbox();
        assert_eq!(wide.fit().map(|(scale, _)| scale), Some(1.0));
        assert!((x0 - (1000.0 - x1)).abs() < 1e-9);
    }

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
        ]
        .into_iter()
        .chain(fallback_shapes())
        {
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
