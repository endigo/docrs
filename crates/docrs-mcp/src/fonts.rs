use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use docrs::layout::{FontKind, FontSet, FontSetBuilder};
use docrs::pdf::UsedFont;
use fontdb::{Database, FaceInfo, Source, Style, Weight};

macro_rules! bundled {
    ($($name:literal),* $(,)?) => {
        [$(include_bytes!(concat!("../fonts/", $name, ".ttf")).as_slice()),*]
    };
}

const BUNDLED: [&[u8]; 12] = bundled![
    "Carlito-Regular",
    "Carlito-Italic",
    "Carlito-Bold",
    "Carlito-BoldItalic",
    "Caladea-Regular",
    "Caladea-Italic",
    "Caladea-Bold",
    "Caladea-BoldItalic",
    "Cousine-Regular",
    "Cousine-Italic",
    "Cousine-Bold",
    "Cousine-BoldItalic",
];

const STAND_INS: [(&str, &str); 3] = [
    ("Calibri", "Carlito"),
    ("Cambria", "Caladea"),
    ("Courier New", "Cousine"),
];

const LIBERATION: [&str; 3] = ["Liberation Sans", "Liberation Serif", "Liberation Mono"];

const WIDE: [(FontKind, [&str; 3]); 3] = [
    (
        FontKind::Serif,
        ["Times New Roman", "Liberation Serif", "DejaVu Serif"],
    ),
    (FontKind::Sans, ["Arial", "Liberation Sans", "DejaVu Sans"]),
    (
        FontKind::Mono,
        ["Courier New", "Liberation Mono", "DejaVu Sans Mono"],
    ),
];

const SYMBOLS: [&str; 2] = ["Cambria Math", "Segoe UI Symbol"];

const EMOJI: [&str; 4] = [
    "Apple Color Emoji",
    "Noto Color Emoji",
    "Noto Emoji",
    "Segoe UI Emoji",
];

const WORD_FOR_MAC: &str = "/Applications/Microsoft Word.app/Contents/Resources/DFonts";

pub struct Fonts {
    dirs: Vec<PathBuf>,
    installed: OnceLock<Database>,
}

impl Fonts {
    pub fn new(dirs: Vec<PathBuf>) -> Fonts {
        Fonts {
            dirs,
            installed: OnceLock::new(),
        }
    }

    pub fn for_used(&self, used: &[UsedFont], every_symbol: bool) -> FontSet {
        let mut chosen = Chosen {
            builder: FontSet::builder(),
            files: HashSet::new(),
        };
        for data in BUNDLED {
            let _ = chosen.builder.add(data);
        }
        let mut lacking = false;
        for font in used.iter().filter(|font| !font.embedded) {
            lacking |= !font
                .candidates
                .iter()
                .any(|family| self.add(&mut chosen, family, Some((font.bold, font.italic))));
        }
        if lacking {
            for family in LIBERATION {
                self.add(&mut chosen, family, None);
            }
            chosen.builder.metric_aliases();
        }
        let mut fallbacks = [
            (FontKind::Serif, "Caladea"),
            (FontKind::Sans, "Carlito"),
            (FontKind::Mono, "Cousine"),
        ];
        if every_symbol {
            for ((_, fallback), (_, families)) in fallbacks.iter_mut().zip(WIDE) {
                if let Some(found) = families
                    .into_iter()
                    .find(|family| self.add(&mut chosen, family, None))
                {
                    *fallback = found;
                }
            }
            for family in SYMBOLS {
                self.add(&mut chosen, family, None);
            }
            if let Some(found) = EMOJI
                .into_iter()
                .find(|family| self.add(&mut chosen, family, None))
                && found != EMOJI[0]
            {
                chosen.builder.alias(EMOJI[0], found);
            }
        }
        let found = chosen.builder.build();
        for (family, stand_in) in STAND_INS {
            if !found.provides(family) {
                chosen.builder.alias(family, stand_in);
            }
        }
        for (kind, family) in fallbacks {
            chosen.builder.fallback(kind, family);
        }
        chosen.builder.build()
    }

    fn installed(&self) -> &Database {
        self.installed.get_or_init(|| {
            let mut database = Database::new();
            for dir in &self.dirs {
                database.load_fonts_dir(dir);
            }
            database.load_system_fonts();
            if Path::new(WORD_FOR_MAC).is_dir() {
                database.load_fonts_dir(WORD_FOR_MAC);
            }
            database
        })
    }

    fn add(&self, chosen: &mut Chosen, family: &str, style: Option<(bool, bool)>) -> bool {
        let faces: Vec<&FaceInfo> = self
            .installed()
            .faces()
            .filter(|face| {
                face.families
                    .iter()
                    .any(|(name, _)| name.eq_ignore_ascii_case(family))
            })
            .collect();
        let picked = match style.and_then(|style| closest(&faces, style)) {
            Some(face) => vec![face],
            None => faces,
        };
        picked.into_iter().filter(|face| chosen.add(face)).count() > 0
    }
}

struct Chosen {
    builder: FontSetBuilder,
    files: HashSet<PathBuf>,
}

impl Chosen {
    fn add(&mut self, face: &FaceInfo) -> bool {
        let (Source::File(path) | Source::SharedFile(path, _)) = &face.source else {
            return false;
        };
        if self.files.contains(path) {
            return true;
        }
        let added = std::fs::read(path).is_ok_and(|bytes| self.builder.add(bytes).is_ok());
        if added {
            self.files.insert(path.clone());
        }
        added
    }
}

fn closest<'f>(faces: &[&'f FaceInfo], style: (bool, bool)) -> Option<&'f FaceInfo> {
    let wanted = if style.0 {
        Weight::BOLD
    } else {
        Weight::NORMAL
    };
    faces
        .iter()
        .copied()
        .filter(|face| style_of(face) == style)
        .min_by_key(|face| face.weight.0.abs_diff(wanted.0))
}

fn style_of(face: &FaceInfo) -> (bool, bool) {
    (face.weight >= Weight::SEMIBOLD, face.style != Style::Normal)
}

#[cfg(test)]
mod tests {
    use fontdb::{ID, Stretch};

    use super::*;

    fn face(name: &str, weight: u16, style: Style) -> FaceInfo {
        FaceInfo {
            id: ID::dummy(),
            source: Source::File(PathBuf::from(name)),
            index: 0,
            families: Vec::new(),
            post_script_name: name.to_string(),
            style,
            weight: Weight(weight),
            stretch: Stretch::Normal,
            monospaced: false,
        }
    }

    #[test]
    fn a_light_face_does_not_stand_for_the_regular_one() {
        let faces = [
            face("Light", 300, Style::Normal),
            face("Regular", 400, Style::Normal),
            face("Italic", 400, Style::Italic),
            face("Black", 900, Style::Normal),
            face("Bold", 700, Style::Normal),
        ];
        let faces: Vec<&FaceInfo> = faces.iter().collect();
        let name = |style| closest(&faces, style).map(|face| face.post_script_name.as_str());
        assert_eq!(name((false, false)), Some("Regular"));
        assert_eq!(name((true, false)), Some("Bold"));
        assert_eq!(name((false, true)), Some("Italic"));
        assert_eq!(name((true, true)), None);
    }
}
