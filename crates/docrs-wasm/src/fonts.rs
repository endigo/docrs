use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use docrs::Error;
use docrs::layout::fonts::collection_face_bytes;
use docrs::layout::{FontInfo, FontSet};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use crate::{js_error, profile, set_fields, to_js};

#[derive(Debug, Clone, Copy)]
pub struct FontLimits {
    pub file_bytes: u64,
    pub collection_bytes: u64,
    pub set_bytes: u64,
    pub faces: u64,
    pub sets: u64,
    pub bitmap_bytes: u64,
}

impl FontLimits {
    pub const DEFAULT: FontLimits = FontLimits {
        file_bytes: 32 << 20,
        collection_bytes: 48 << 20,
        set_bytes: 64 << 20,
        faces: 64,
        sets: 64,
        bitmap_bytes: MAX_BITMAP_BYTES,
    };
    pub const SERVERLESS: FontLimits = FontLimits {
        file_bytes: 8 << 20,
        collection_bytes: 12 << 20,
        set_bytes: 16 << 20,
        faces: 24,
        sets: 8,
        bitmap_bytes: 0,
    };

    fn with_bitmaps(self, bitmap_bytes: Option<u64>) -> FontLimits {
        FontLimits {
            bitmap_bytes: bitmap_bytes.unwrap_or(self.bitmap_bytes),
            ..self
        }
    }

    fn check_files(&self, sizes: &[FileSize]) -> Result<(), Error> {
        let count = sizes.len() as u64;
        if count > self.faces {
            return Err(Error::limit("max_font_faces", self.faces, count));
        }
        self.check(&Tally::of(sizes, self.bitmap_bytes))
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

pub const MAX_BITMAP_BYTES: u64 = 256 << 20;

const MAX_COLLECTION_FACES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileSize {
    pub bytes: u64,
    pub collection: bool,
    bitmap: u64,
    face_bitmap: u64,
    face: u64,
}

impl FileSize {
    pub fn read(bytes: u64, at: impl Fn(usize, usize) -> Option<Vec<u8>>) -> FileSize {
        let collection = at(0, 4).is_some_and(|head| head == b"ttcf");
        let (bitmap, face_bitmap) = bitmap_tables(at).unwrap_or_default();
        FileSize {
            bytes,
            collection,
            bitmap,
            face_bitmap,
            face: if collection { 0 } else { bytes },
        }
    }
}

#[cfg(test)]
impl FileSize {
    pub fn of(file: &[u8]) -> FileSize {
        FileSize::read(file.len() as u64, |offset, length| {
            Some(file.get(offset..offset.checked_add(length)?)?.to_vec())
        })
    }
}

fn bitmap_tables(at: impl Fn(usize, usize) -> Option<Vec<u8>>) -> Option<(u64, u64)> {
    let be = |bytes: &[u8], from: usize, width: usize| {
        bytes[from..from + width]
            .iter()
            .fold(0_usize, |value, byte| value << 8 | usize::from(*byte))
    };
    let head = at(0, 12)?;
    let faces = if head.starts_with(b"ttcf") {
        let count = be(&head, 8, 4).min(MAX_COLLECTION_FACES);
        let offsets = at(12, 4 * count)?;
        (0..count).map(|face| be(&offsets, 4 * face, 4)).collect()
    } else {
        vec![0]
    };
    let mut tables = BTreeSet::new();
    let mut fewest = u64::MAX;
    for face in faces {
        let count = be(&at(face, 12)?, 4, 2);
        let records = at(face.checked_add(12)?, 16 * count)?;
        let records = records.as_chunks::<16>().0;
        let lists = |tag: &[u8]| records.iter().any(|record| &record[..4] == tag);
        let colour = |tag: &[u8]| tag == b"sbix" || tag == b"CBDT" && lists(b"CBLC");
        let own: BTreeSet<_> = records
            .iter()
            .filter(|record| colour(&record[..4]))
            .map(|record| (be(record, 8, 4), be(record, 12, 4) as u64))
            .collect();
        fewest = fewest.min(own.iter().map(|(_, length)| length).sum());
        tables.extend(own);
    }
    let total = tables.iter().map(|(_, length)| length).sum();
    Some((total, fewest.min(total)))
}

#[derive(Debug, Clone, Copy, Default)]
struct Tally {
    largest_face: u64,
    largest_collection: u64,
    bytes: u64,
    faces: u64,
}

impl Tally {
    fn of(sizes: &[FileSize], bitmap_bytes: u64) -> Tally {
        let mut tally = Tally::default();
        let mut left = bitmap_bytes;
        for size in sizes {
            let (exempt, face_exempt) = if size.bitmap <= left {
                (size.bitmap, size.face_bitmap)
            } else {
                (0, 0)
            };
            left -= exempt;
            let held = size.bytes.saturating_sub(exempt);
            tally.bytes = tally.bytes.saturating_add(held);
            tally.largest_face = tally
                .largest_face
                .max(size.face.saturating_sub(face_exempt));
            if size.collection {
                tally.largest_collection = tally.largest_collection.max(held);
            }
        }
        tally
    }
}

#[derive(Debug, Clone, Default)]
pub struct LoadedFonts {
    pub set: FontSet,
    sizes: Vec<FileSize>,
    bitmap_bytes: Option<u64>,
}

impl LoadedFonts {
    pub fn check(&self, limits: &FontLimits) -> Result<(), Error> {
        let limits = limits.with_bitmaps(self.bitmap_bytes);
        limits.check(&Tally {
            faces: self.set.faces().len() as u64,
            ..Tally::of(&self.sizes, limits.bitmap_bytes)
        })
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct FontOptions {
    pub limits: Option<String>,
    pub aliases: BTreeMap<String, String>,
    pub bitmap_bytes: Option<u64>,
}

pub fn load(
    files: impl Iterator<Item = Arc<[u8]>>,
    sizes: &[FileSize],
    options: &FontOptions,
    limits: &FontLimits,
) -> Result<(LoadedFonts, Vec<usize>), (Error, Option<usize>)> {
    let limits = limits.with_bitmaps(options.bitmap_bytes);
    limits.check_files(sizes).map_err(|err| (err, None))?;
    let mut sizes = sizes.to_vec();
    let mut builder = FontSet::builder();
    let mut per_file = Vec::with_capacity(sizes.len());
    for (at, file) in files.enumerate() {
        if sizes[at].collection {
            sizes[at].face = collection_face_bytes(&file);
        }
        let face = Tally::of(&sizes[..=at], limits.bitmap_bytes).largest_face;
        if face > limits.file_bytes {
            let err = Error::limit("max_font_file_bytes", limits.file_bytes, face);
            return Err((err.context(format!("fonts[{at}]")), Some(at)));
        }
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
        sizes,
        bitmap_bytes: options.bitmap_bytes,
    };
    loaded.check(&limits).map_err(|err| (err, None))?;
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

fn font_options(options: Option<js_sys::Object>) -> Result<FontOptions, Error> {
    let Some(options) = options else {
        return Ok(FontOptions::default());
    };
    let given = set_fields(&options);
    for key in js_sys::Object::keys(&given).iter() {
        let name = key.as_string().unwrap_or_default();
        if !matches!(name.as_str(), "limits" | "aliases" | "bitmapBytes") {
            return Err(Error::invalid_argument(
                "invalid_options",
                format!("unknown font option {name:?}"),
            ));
        }
    }
    let options: FontOptions = serde_wasm_bindgen::from_value(given.into()).map_err(|err| {
        Error::invalid_argument("invalid_options", format!("font options: {err}"))
    })?;
    if options
        .bitmap_bytes
        .is_some_and(|bytes| !(1..=MAX_BITMAP_BYTES).contains(&bytes))
    {
        return Err(Error::invalid_argument(
            "invalid_options",
            format!("bitmapBytes must be a whole number of bytes from 1 to {MAX_BITMAP_BYTES}"),
        ));
    }
    Ok(options)
}

fn reader(file: &js_sys::Uint8Array) -> impl Fn(usize, usize) -> Option<Vec<u8>> + '_ {
    |offset, length| {
        let end = u32::try_from(offset.checked_add(length)?).ok()?;
        (end <= file.length()).then(|| file.subarray(offset as u32, end).to_vec())
    }
}

fn shared(file: &js_sys::Uint8Array) -> Arc<[u8]> {
    let mut bytes: Arc<[u8]> = std::iter::repeat_n(0, file.length() as usize).collect();
    if let Some(unique) = Arc::get_mut(&mut bytes) {
        file.copy_to(unique);
    }
    bytes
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
        .map(|file| FileSize::read(u64::from(file.length()), reader(file)))
        .collect();
    let limits = profile(options.limits.as_deref())
        .map_err(|err| js_error(&err))?
        .1
        .fonts;
    let (loaded, per_file) =
        load(files.iter().map(shared), &sizes, &options, &limits).map_err(|(err, file)| {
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
        "bitmapBytes": limits.bitmap_bytes,
        "maxBitmapBytes": MAX_BITMAP_BYTES,
    })))
}

/// The bytes of `file`'s colour bitmap tables, or `undefined` while a table
/// directory lies past its end, as in the start of a download.
#[wasm_bindgen(js_name = fontBitmapBytes, skip_typescript)]
pub fn font_bitmap_bytes(file: &js_sys::Uint8Array) -> Option<f64> {
    bitmap_tables(reader(file)).map(|(bytes, _)| bytes as f64)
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
        files.iter().map(|file| FileSize::of(file)).collect()
    }

    fn sized(bytes: u64, collection: bool) -> FileSize {
        FileSize {
            bytes,
            collection,
            bitmap: 0,
            face_bitmap: 0,
            face: if collection { 0 } else { bytes },
        }
    }

    fn plain(bytes: u64) -> FileSize {
        sized(bytes, false)
    }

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
        load(
            files.into_iter().map(Arc::from),
            &sizes,
            &FontOptions::default(),
            &limits,
        )
        .map(|(loaded, _)| loaded)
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
        let big = sized((12 << 20) + 1, true);
        let (err, _) = load(std::iter::empty(), &[big], &options, &limits).unwrap_err();
        assert_eq!(err.reason(), "max_font_collection_bytes");
        let fits = sized(10 << 20, true);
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
            [serif, inter].into_iter().map(Arc::from),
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
        let read = collection_face_bytes(&one);
        assert_eq!(collection_face_bytes(&two), read);
        assert!(read < one.len() as u64 - 4096);
        assert!(read > (serif.len() - 12 - 16 * tables) as u64);
        let mut overlapping = two.clone();
        overlapping[12 + 4..12 + 8].copy_from_slice(&12_u32.to_be_bytes());
        assert_eq!(collection_face_bytes(&overlapping), read);
    }

    #[test]
    fn a_face_s_overlapping_tables_count_as_often_as_they_are_copied() {
        let serif = font("liberation/LiberationSerif-Regular.ttf");
        let one = collection(&serif, 1, 0);
        let read = collection_face_bytes(&one);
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
            collection_face_bytes(&doubled),
            read - lengths(second) + lengths(first)
        );
    }

    #[test]
    fn a_face_too_short_to_measure_counts_as_the_whole_collection() {
        let mut broken = b"ttcf\0\x01\0\0\0\0\0\x01\x7f\0\0\0".to_vec();
        broken.resize(64, 0);
        assert_eq!(collection_face_bytes(&broken), 64);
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
            file_bytes: collection_face_bytes(&large) - 1,
            ..FontLimits::SERVERLESS
        };
        assert_eq!(
            loaded.check(&tight).unwrap_err().reason(),
            "max_font_file_bytes"
        );
        let (err, file) = load(
            [large.clone()].into_iter().map(Arc::from),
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

    fn with_tables(ttf: &[u8], added: &[(&[u8; 4], usize)]) -> Vec<u8> {
        let tables = usize::from(u16::from_be_bytes([ttf[4], ttf[5]]));
        let count = tables + added.len();
        let shift = 12 + 16 * count;
        let mut records: Vec<[u8; 16]> = (0..tables)
            .map(|at| {
                let mut record: [u8; 16] = ttf[12 + 16 * at..28 + 16 * at].try_into().unwrap();
                let offset = u32::from_be_bytes(record[8..12].try_into().unwrap());
                record[8..12].copy_from_slice(&(offset + shift as u32).to_be_bytes());
                record
            })
            .collect();
        let mut end = shift + ttf.len();
        for (tag, length) in added {
            let mut record = [0; 16];
            record[..4].copy_from_slice(*tag);
            record[8..12].copy_from_slice(&(end as u32).to_be_bytes());
            record[12..].copy_from_slice(&(*length as u32).to_be_bytes());
            records.push(record);
            end += length;
        }
        records.sort();
        let mut out = ttf[..12].to_vec();
        out[4..6].copy_from_slice(&(count as u16).to_be_bytes());
        out.extend(records.concat());
        out.extend_from_slice(ttf);
        out.resize(end, 0);
        out
    }

    fn sbix(length: usize) -> Vec<u8> {
        with_tables(
            &font("liberation/LiberationSerif-Regular.ttf"),
            &[(b"sbix", length)],
        )
    }

    fn padded(file: &[u8], length: usize) -> Vec<u8> {
        let mut out = file.to_vec();
        out.resize(length, 0);
        out
    }

    #[test]
    fn a_colour_bitmap_collection_over_the_collection_budget_loads_under_default() {
        let colour = collection(&sbix(49 << 20), 2, 0);
        assert!(colour.len() as u64 > FontLimits::DEFAULT.collection_bytes);
        let loaded = load_all(vec![colour.clone()], None).unwrap();
        assert_eq!(loaded.set.faces().len(), 2);
        assert!(loaded.check(&FontLimits::DEFAULT).is_ok());
        let serif = font("liberation/LiberationSerif-Regular.ttf");
        let plain = padded(&collection(&serif, 2, 0), colour.len());
        let (err, file) = load_all(vec![plain.clone()], None).unwrap_err();
        assert_eq!((err.reason(), file), ("max_font_collection_bytes", None));
        assert_eq!(
            err.to_string(),
            Error::limit("max_font_collection_bytes", 48 << 20, plain.len() as u64).to_string()
        );
    }

    #[test]
    fn a_single_colour_bitmap_face_over_the_file_budget_loads_under_default() {
        let colour = sbix(33 << 20);
        assert!(colour.len() as u64 > FontLimits::DEFAULT.file_bytes);
        assert!(load_all(vec![colour.clone()], None).is_ok());
        let plain = padded(
            &font("liberation/LiberationSerif-Regular.ttf"),
            colour.len(),
        );
        let (err, _) = load_all(vec![plain], None).unwrap_err();
        assert_eq!(err.reason(), "max_font_file_bytes");
        let cbdt = with_tables(
            &font("liberation/LiberationSerif-Regular.ttf"),
            &[(b"CBDT", 33 << 20), (b"CBLC", 16)],
        );
        assert!(load_all(vec![cbdt], None).is_ok());
        let lone = with_tables(
            &font("liberation/LiberationSerif-Regular.ttf"),
            &[(b"CBDT", 33 << 20)],
        );
        let (err, _) = load_all(vec![lone], None).unwrap_err();
        assert_eq!(err.reason(), "max_font_file_bytes");
    }

    #[test]
    fn serverless_holds_colour_bitmaps_to_the_bitmap_bytes_a_set_is_loaded_with() {
        let colour = sbix(9 << 20);
        let (err, _) = load_all(vec![colour.clone()], Some("serverless")).unwrap_err();
        assert_eq!(err.reason(), "max_font_file_bytes");
        let options = FontOptions {
            bitmap_bytes: Some(10 << 20),
            ..FontOptions::default()
        };
        let (loaded, _) = load(
            [Arc::from(colour.clone())].into_iter(),
            &[FileSize::of(&colour)],
            &options,
            &FontLimits::SERVERLESS,
        )
        .unwrap();
        assert!(loaded.check(&FontLimits::SERVERLESS).is_ok());
        let unraised = load_all(vec![colour], None).unwrap();
        assert_eq!(
            unraised
                .check(&FontLimits::SERVERLESS)
                .unwrap_err()
                .reason(),
            "max_font_file_bytes"
        );
    }

    #[test]
    fn colour_bitmaps_past_the_bitmap_bytes_count_as_ordinary_bytes() {
        let colour = sbix(9 << 20);
        let limits = FontLimits {
            bitmap_bytes: 10 << 20,
            ..FontLimits::SERVERLESS
        };
        let sizes = [FileSize::of(&colour); 2];
        let tally = Tally::of(&sizes, limits.bitmap_bytes);
        assert_eq!(tally.largest_face, sizes[1].bytes);
        assert_eq!(tally.bytes, 2 * sizes[0].bytes - (9 << 20));
        assert!(limits.check_files(&sizes[..1]).is_ok());
        let (err, _) = load(
            [colour.clone(), colour].into_iter().map(Arc::from),
            &sizes,
            &FontOptions::default(),
            &limits,
        )
        .unwrap_err();
        assert_eq!(err.reason(), "max_font_file_bytes");
    }

    #[test]
    fn bitmap_tables_are_unknown_until_every_directory_is_read() {
        let colour = collection(&sbix(1 << 10), 2, 0);
        let directories = 12 + 8 + 2 * (12 + 16 * usize::from(colour[12 + 8 + 5]));
        let prefix = |length: usize| {
            let start = &colour[..length];
            bitmap_tables(|offset, wanted| {
                Some(start.get(offset..offset.checked_add(wanted)?)?.to_vec())
            })
        };
        assert_eq!(prefix(directories - 1), None);
        assert_eq!(prefix(directories), Some((1 << 10, 1 << 10)));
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
