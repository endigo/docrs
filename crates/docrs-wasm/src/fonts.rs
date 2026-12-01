//! Font sets the caller loads once and passes to conversions by registry
//! id. The registry lives in the instance's memory: `js/index.js` keeps the
//! files and registers them again on a fresh instance.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use docrs::Error;
use docrs::layout::{FontInfo, FontSet};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use crate::{js_error, js_length, profile, set_fields, to_js};

/// Font budgets of a `limits` profile.
#[derive(Debug, Clone, Copy)]
pub struct FontLimits {
    /// One face: a font file's length, or for a face of a collection the
    /// bytes it reads ([`face_bytes`]).
    pub file_bytes: u64,
    /// A collection's length, held whole however few bytes its faces read.
    pub collection_bytes: u64,
    /// Every file's length, collections whole.
    pub set_bytes: u64,
    pub faces: u64,
    /// Font set handles alive at once (counted by `js/index.js`).
    pub sets: u64,
}

impl FontLimits {
    pub const DEFAULT: FontLimits = FontLimits {
        file_bytes: 32 << 20,
        collection_bytes: 48 << 20,
        set_bytes: 64 << 20,
        faces: 64,
        sets: 64,
    };
    pub const SERVERLESS: FontLimits = FontLimits {
        file_bytes: 8 << 20,
        collection_bytes: 12 << 20,
        set_bytes: 16 << 20,
        faces: 24,
        sets: 8,
    };

    /// Refuse files by their sizes alone, before any is read: a
    /// collection by its own cap, its faces once it is read.
    fn check_files(&self, sizes: &[FileSize]) -> Result<(), Error> {
        let count = sizes.len() as u64;
        if count > self.faces {
            return Err(Error::limit("max_font_faces", self.faces, count));
        }
        self.check(&Tally::of(sizes))
    }

    fn check(&self, tally: &Tally) -> Result<(), Error> {
        if tally.largest_face > self.file_bytes {
            return Err(Error::limit(
                "max_font_file_bytes",
                self.file_bytes,
                tally.largest_face,
            ));
        }
        if tally.largest_collection > self.collection_bytes {
            return Err(Error::limit(
                "max_font_collection_bytes",
                self.collection_bytes,
                tally.largest_collection,
            ));
        }
        if tally.bytes > self.set_bytes {
            return Err(Error::limit(
                "max_font_set_bytes",
                self.set_bytes,
                tally.bytes,
            ));
        }
        if tally.faces > self.faces {
            return Err(Error::limit("max_font_faces", self.faces, tally.faces));
        }
        Ok(())
    }
}

/// A font file's length, and whether it is a collection (`ttcf`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileSize {
    pub bytes: u64,
    pub collection: bool,
}

impl FileSize {
    pub fn of(head: &[u8], bytes: u64) -> FileSize {
        FileSize {
            bytes,
            collection: head.starts_with(b"ttcf"),
        }
    }
}

/// What the budgets are checked against.
#[derive(Debug, Clone, Copy, Default)]
struct Tally {
    largest_face: u64,
    largest_collection: u64,
    bytes: u64,
    faces: u64,
}

impl Tally {
    /// Before the files are read, a collection's faces count as nothing.
    fn of(sizes: &[FileSize]) -> Tally {
        let mut tally = Tally::default();
        for size in sizes {
            tally.bytes = tally.bytes.saturating_add(size.bytes);
            if size.collection {
                tally.largest_collection = tally.largest_collection.max(size.bytes);
            } else {
                tally.largest_face = tally.largest_face.max(size.bytes);
            }
        }
        tally
    }
}

/// Faces read from one collection, as `docrs` reads them.
const MAX_COLLECTION_FACES: usize = 64;

/// The bytes the largest of a collection's first 64 faces reads: its table
/// directory and the tables it lists, each clipped to the file, as a copy of
/// that face alone would hold them. The whole file when a face's directory
/// cannot be read.
fn face_bytes(data: &[u8]) -> u64 {
    let whole = data.len() as u64;
    let count = be32(data, 8).map_or(0, |count| count as usize);
    (0..count.min(MAX_COLLECTION_FACES))
        .map(|face| {
            be32(data, 12 + 4 * face)
                .and_then(|offset| one_face_bytes(data, offset as usize))
                .unwrap_or(whole)
        })
        .max()
        .unwrap_or(whole)
}

fn one_face_bytes(data: &[u8], offset: usize) -> Option<u64> {
    let tables = usize::from(be16(data, offset.checked_add(4)?)?);
    let directory = 12 + 16 * tables;
    offset.checked_add(directory)?;
    let mut total = directory as u64;
    for record in (0..tables).map(|at| offset + 12 + 16 * at) {
        let start = be32(data, record + 8)? as usize;
        let length = be32(data, record + 12)? as usize;
        total = total.saturating_add(length.min(data.len().saturating_sub(start)) as u64);
    }
    Some(total)
}

fn be16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        data.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}

fn be32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        data.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

/// A font set and the sizes of the files it was built from, which every
/// call checks against its own profile.
#[derive(Debug, Clone, Default)]
pub struct LoadedFonts {
    pub set: FontSet,
    tally: Tally,
}

impl LoadedFonts {
    pub fn check(&self, limits: &FontLimits) -> Result<(), Error> {
        limits.check(&Tally {
            faces: self.set.faces().len() as u64,
            ..self.tally
        })
    }
}

/// Options of `loadFonts`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct FontOptions {
    pub limits: Option<String>,
    /// Family a document names → family of the set to lay it out with.
    pub aliases: BTreeMap<String, String>,
}

/// Build a set from `files` under `limits`, refusing them all when one
/// cannot be read (the error names its index), and the number of faces
/// each file gave. A collection's faces are measured before it is parsed.
pub fn load(
    files: impl Iterator<Item = Vec<u8>>,
    sizes: &[FileSize],
    options: &FontOptions,
    limits: &FontLimits,
) -> Result<(LoadedFonts, Vec<usize>), (Error, Option<usize>)> {
    limits.check_files(sizes).map_err(|err| (err, None))?;
    let mut tally = Tally::of(sizes);
    let mut builder = FontSet::builder();
    let mut per_file = Vec::with_capacity(sizes.len());
    for (at, file) in files.enumerate() {
        let face = if file.starts_with(b"ttcf") {
            face_bytes(&file)
        } else {
            file.len() as u64
        };
        if face > limits.file_bytes {
            let err = Error::limit("max_font_file_bytes", limits.file_bytes, face);
            return Err((err.context(format!("fonts[{at}]")), Some(at)));
        }
        tally.largest_face = tally.largest_face.max(face);
        let faces = builder
            .add(file)
            .map_err(|err| (err.context(format!("fonts[{at}]")), Some(at)))?;
        per_file.push(faces.len());
    }
    for (family, to) in &options.aliases {
        builder.alias(family, to);
    }
    let loaded = LoadedFonts {
        set: builder.build(),
        tally,
    };
    loaded.check(limits).map_err(|err| (err, None))?;
    Ok((loaded, per_file))
}

#[derive(Default)]
struct Registry {
    sets: HashMap<u32, LoadedFonts>,
    next: u32,
}

thread_local! {
    static REGISTRY: RefCell<Registry> = RefCell::default();
}

/// Live sets are capped by `js/index.js`, which counts its handles across
/// instances; here they only need ids that are never reused.
fn register(loaded: LoadedFonts) -> Result<u32, Error> {
    REGISTRY.with_borrow_mut(|registry| {
        let id = registry.next.checked_add(1).ok_or_else(|| {
            Error::limit(
                "max_font_registrations",
                u64::from(u32::MAX),
                u64::from(u32::MAX) + 1,
            )
        })?;
        registry.next = id;
        registry.sets.insert(id, loaded);
        Ok(id)
    })
}

/// The set registered as `id`.
pub fn registered(id: u32) -> Result<LoadedFonts, Error> {
    REGISTRY
        .with_borrow(|registry| registry.sets.get(&id).cloned())
        .ok_or_else(|| {
            Error::invalid_argument(
                "font_set_unknown",
                format!("fonts: no font set is registered as {id} in this instance"),
            )
        })
}

/// The registry id `options.fonts` gives, if any.
pub fn id_of(value: &JsValue) -> Result<u32, Error> {
    value
        .as_f64()
        .filter(|id| id.fract() == 0.0 && (1.0..=f64::from(u32::MAX)).contains(id))
        .map(|id| id as u32)
        .ok_or_else(|| {
            Error::invalid_argument(
                "invalid_options",
                "fonts must be a font set from loadFonts or loadFontManifest",
            )
        })
}

fn faces_to_js(faces: &[FontInfo]) -> JsValue {
    to_js(&serde_json::Value::Array(
        faces
            .iter()
            .map(|face| {
                serde_json::json!({
                    "family": face.family,
                    "bold": face.bold,
                    "italic": face.italic,
                    "variable": face.variable,
                    "cff": face.cff,
                    "embeddable": face.embeddable,
                    "subsettable": face.subsettable,
                })
            })
            .collect(),
    ))
}

/// `loadFonts` options, refusing unknown ones (serde-wasm-bindgen reads only
/// the fields it knows).
fn font_options(options: Option<js_sys::Object>) -> Result<FontOptions, Error> {
    let Some(options) = options else {
        return Ok(FontOptions::default());
    };
    let given = set_fields(&options);
    for key in js_sys::Object::keys(&given).iter() {
        let name = key.as_string().unwrap_or_default();
        if !matches!(name.as_str(), "limits" | "aliases") {
            return Err(Error::invalid_argument(
                "invalid_options",
                format!("unknown font option {name:?}"),
            ));
        }
    }
    serde_wasm_bindgen::from_value(given.into())
        .map_err(|err| Error::invalid_argument("invalid_options", format!("font options: {err}")))
}

/// Register `files` (an array of `Uint8Array`) as one font set: `{ id,
/// faces, perFile }`, `perFile` the number of faces each file gave. Internal to `js/index.js`, which wraps it as `loadFonts`.
#[wasm_bindgen(js_name = registerFonts, skip_typescript)]
pub fn register_fonts(files: JsValue, options: Option<js_sys::Object>) -> Result<JsValue, JsValue> {
    let files: Vec<js_sys::Uint8Array> = files
        .dyn_into::<js_sys::Array>()
        .ok()
        .and_then(|files| files.iter().map(|file| file.dyn_into().ok()).collect())
        .ok_or_else(|| {
            js_error(&Error::invalid_argument(
                "invalid_argument",
                "files must be an array of Uint8Array",
            ))
        })?;
    let options = font_options(options).map_err(|err| js_error(&err))?;
    let sizes: Vec<FileSize> = files
        .iter()
        .map(|file| FileSize::of(&file.subarray(0, 4).to_vec(), js_length(file)))
        .collect();
    let limits = profile(options.limits.as_deref())
        .map_err(|err| js_error(&err))?
        .1
        .fonts;
    let (loaded, per_file) = load(
        files.iter().map(|file| file.to_vec()),
        &sizes,
        &options,
        &limits,
    )
    .map_err(|(err, file)| {
        let js = js_error(&err);
        if let Some(file) = file {
            let _ = js_sys::Reflect::set(&js, &"file".into(), &(file as u32).into());
        }
        js
    })?;
    let faces = faces_to_js(loaded.set.faces());
    let id = register(loaded).map_err(|err| js_error(&err))?;
    let result = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&result, &"id".into(), &id.into());
    let _ = js_sys::Reflect::set(&result, &"faces".into(), &faces);
    let _ = js_sys::Reflect::set(
        &result,
        &"perFile".into(),
        &to_js(&serde_json::json!(per_file)),
    );
    Ok(result.into())
}

/// The font budgets of a `limits` profile, which `js/index.js` checks
/// before it copies or fetches anything and to cap its live handles.
#[wasm_bindgen(js_name = fontLimits, skip_typescript)]
pub fn font_limits(limits: Option<String>) -> Result<JsValue, JsValue> {
    let limits = profile(limits.as_deref())
        .map_err(|err| js_error(&err))?
        .1
        .fonts;
    Ok(to_js(&serde_json::json!({
        "fileBytes": limits.file_bytes,
        "collectionBytes": limits.collection_bytes,
        "setBytes": limits.set_bytes,
        "faces": limits.faces,
        "sets": limits.sets,
    })))
}

/// Release the set registered as `id`; whether it was registered.
#[wasm_bindgen(js_name = freeFonts, skip_typescript)]
pub fn free_fonts(id: u32) -> bool {
    REGISTRY.with_borrow_mut(|registry| registry.sets.remove(&id).is_some())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn font(name: &str) -> Vec<u8> {
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/fixtures/fonts")
                .join(name),
        )
        .unwrap()
    }

    fn sizes_of(files: &[Vec<u8>]) -> Vec<FileSize> {
        files
            .iter()
            .map(|file| FileSize::of(file, file.len() as u64))
            .collect()
    }

    fn plain(bytes: u64) -> FileSize {
        FileSize {
            bytes,
            collection: false,
        }
    }

    /// A collection of `faces` faces that all read `ttf`'s tables, each
    /// through a directory of its own, followed by `padding` bytes no face
    /// reads.
    fn collection(ttf: &[u8], faces: usize, padding: usize) -> Vec<u8> {
        let tables = usize::from(u16::from_be_bytes([ttf[4], ttf[5]]));
        let directory = 12 + 16 * tables;
        let header = 12 + 4 * faces;
        let data = header + faces * directory;
        let mut out = b"ttcf\0\x01\0\0".to_vec();
        out.extend_from_slice(&(faces as u32).to_be_bytes());
        for face in 0..faces {
            out.extend_from_slice(&((header + face * directory) as u32).to_be_bytes());
        }
        for _ in 0..faces {
            let mut copy = ttf[..directory].to_vec();
            for record in (0..tables).map(|at| 12 + 16 * at + 8) {
                let offset = u32::from_be_bytes(copy[record..record + 4].try_into().unwrap());
                copy[record..record + 4].copy_from_slice(&(offset + data as u32).to_be_bytes());
            }
            out.extend_from_slice(&copy);
        }
        out.extend_from_slice(ttf);
        out.resize(out.len() + padding, 0);
        out
    }

    fn load_all(
        files: Vec<Vec<u8>>,
        limits: Option<&str>,
    ) -> Result<LoadedFonts, (Error, Option<usize>)> {
        let sizes = sizes_of(&files);
        let limits = profile(limits).unwrap().1.fonts;
        load(files.into_iter(), &sizes, &FontOptions::default(), &limits).map(|(loaded, _)| loaded)
    }

    #[test]
    fn one_bad_file_refuses_the_set_and_names_it() {
        let serif = font("liberation/LiberationSerif-Regular.ttf");
        let (err, file) = load_all(vec![serif.clone(), b"not a font".to_vec()], None).unwrap_err();
        assert_eq!(file, Some(1));
        assert_eq!(err.reason(), "font_format_unsupported");
        assert!(err.message().starts_with("fonts[1]: "), "{err}");
        let loaded = load_all(vec![serif], None).unwrap();
        assert_eq!(loaded.set.faces()[0].family, "Liberation Serif");
    }

    #[test]
    fn a_set_loaded_under_default_budgets_is_checked_against_each_call_s() {
        let serif = font("liberation/LiberationSerif-Regular.ttf");
        let loaded = load_all(vec![serif.clone(); 25], None).unwrap();
        assert!(loaded.check(&FontLimits::DEFAULT).is_ok());
        let err = loaded.check(&FontLimits::SERVERLESS).unwrap_err();
        assert_eq!(err.reason(), "max_font_faces");
        let (err, file) = load_all(vec![serif; 25], Some("serverless")).unwrap_err();
        assert_eq!((err.reason(), file), ("max_font_faces", None));
    }

    #[test]
    fn sizes_are_refused_before_the_files_are_read() {
        let limits = FontLimits::SERVERLESS;
        let options = FontOptions::default();
        let (err, _) = load(
            std::iter::empty(),
            &[plain((8 << 20) + 1)],
            &options,
            &limits,
        )
        .unwrap_err();
        assert_eq!(err.reason(), "max_font_file_bytes");
        let (err, _) =
            load(std::iter::empty(), &[plain(6 << 20); 3], &options, &limits).unwrap_err();
        assert_eq!(err.reason(), "max_font_set_bytes");
        let big = FileSize {
            bytes: (12 << 20) + 1,
            collection: true,
        };
        let (err, _) = load(std::iter::empty(), &[big], &options, &limits).unwrap_err();
        assert_eq!(err.reason(), "max_font_collection_bytes");
        let fits = FileSize {
            bytes: 10 << 20,
            collection: true,
        };
        let (err, _) = load(
            std::iter::empty(),
            &[fits, plain(7 << 20)],
            &options,
            &limits,
        )
        .unwrap_err();
        assert_eq!(err.reason(), "max_font_set_bytes");
    }

    #[test]
    fn faces_are_counted_per_file() {
        let serif = font("liberation/LiberationSerif-Regular.ttf");
        let inter = font("inter/Inter[opsz,wght].ttf");
        let sizes = sizes_of(&[serif.clone(), inter.clone()]);
        let (_, per_file) = load(
            [serif, inter].into_iter(),
            &sizes,
            &FontOptions::default(),
            &FontLimits::DEFAULT,
        )
        .unwrap();
        assert_eq!(per_file, [1, 1]);
    }

    #[test]
    fn a_collection_s_faces_count_the_tables_they_read_once() {
        let serif = font("liberation/LiberationSerif-Regular.ttf");
        let tables = usize::from(u16::from_be_bytes([serif[4], serif[5]]));
        let one = collection(&serif, 1, 4096);
        let two = collection(&serif, 2, 0);
        let read = face_bytes(&one);
        assert_eq!(face_bytes(&two), read);
        assert!(read < one.len() as u64 - 4096);
        assert!(read > (serif.len() - 12 - 16 * tables) as u64);
        let mut overlapping = two.clone();
        overlapping[12 + 4..12 + 8].copy_from_slice(&12_u32.to_be_bytes());
        assert_eq!(face_bytes(&overlapping), read);
    }

    #[test]
    fn a_face_s_overlapping_tables_count_as_often_as_they_are_copied() {
        let serif = font("liberation/LiberationSerif-Regular.ttf");
        let one = collection(&serif, 1, 0);
        let read = face_bytes(&one);
        let at = usize::try_from(u32::from_be_bytes(one[12..16].try_into().unwrap())).unwrap();
        let (first, second) = (at + 12, at + 28);
        let mut doubled = one.clone();
        let copied = doubled[first + 8..first + 16].to_vec();
        doubled[second + 8..second + 16].copy_from_slice(&copied);
        let lengths = |record: usize| {
            u64::from(u32::from_be_bytes(
                one[record + 12..record + 16].try_into().unwrap(),
            ))
        };
        assert_eq!(
            face_bytes(&doubled),
            read - lengths(second) + lengths(first)
        );
    }

    #[test]
    fn a_face_too_short_to_measure_counts_as_the_whole_collection() {
        let mut broken = b"ttcf\0\x01\0\0\0\0\0\x01\x7f\0\0\0".to_vec();
        broken.resize(64, 0);
        assert_eq!(face_bytes(&broken), 64);
    }

    #[test]
    fn a_collection_over_the_file_budget_loads_when_its_face_is_under_it() {
        let serif = font("liberation/LiberationSerif-Regular.ttf");
        let large = collection(&serif, 2, 9 << 20);
        assert!(large.len() as u64 > FontLimits::SERVERLESS.file_bytes);
        let loaded = load_all(vec![large.clone()], Some("serverless")).unwrap();
        assert_eq!(loaded.set.faces().len(), 2);
        assert!(loaded.check(&FontLimits::SERVERLESS).is_ok());
        let tight = FontLimits {
            file_bytes: face_bytes(&large) - 1,
            ..FontLimits::SERVERLESS
        };
        assert_eq!(
            loaded.check(&tight).unwrap_err().reason(),
            "max_font_file_bytes"
        );
        let (err, file) = load(
            [large.clone()].into_iter(),
            &sizes_of(std::slice::from_ref(&large)),
            &FontOptions::default(),
            &tight,
        )
        .unwrap_err();
        assert_eq!((err.reason(), file), ("max_font_file_bytes", Some(0)));
        let small = FontLimits {
            collection_bytes: large.len() as u64 - 1,
            ..FontLimits::SERVERLESS
        };
        assert_eq!(
            loaded.check(&small).unwrap_err().reason(),
            "max_font_collection_bytes"
        );
        let (err, _) =
            load_all(vec![collection(&serif, 1, 12 << 20)], Some("serverless")).unwrap_err();
        assert_eq!(err.reason(), "max_font_collection_bytes");
    }

    #[test]
    fn the_registry_frees_by_id_and_never_reuses_one() {
        let first = register(LoadedFonts::default()).unwrap();
        let second = register(LoadedFonts::default()).unwrap();
        assert_ne!(first, second);
        assert!(free_fonts(first));
        assert!(!free_fonts(first));
        assert_eq!(registered(first).unwrap_err().reason(), "font_set_unknown");
        assert!(registered(second).is_ok());
        assert!(register(LoadedFonts::default()).unwrap() > second);
    }
}
