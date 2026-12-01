//! JSON objects printed as they are serialized, so that one large array
//! is never held whole.

use std::cell::Cell;
use std::io::Write;

use docrs::{Error, Result};
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::{Map, Value};

/// `head`'s fields with `key` added, whose array is built one item at a
/// time, in the key order and format a whole `Value` prints in.
struct Streamed<I> {
    head: Map<String, Value>,
    key: &'static str,
    items: Cell<Option<I>>,
}

impl<I: Iterator<Item: Serialize>> Serialize for Streamed<I> {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut items = self.items.take();
        let mut map = serializer.serialize_map(Some(self.head.len() + 1))?;
        for (key, value) in &self.head {
            if key.as_str() > self.key
                && let Some(items) = items.take()
            {
                map.serialize_entry(self.key, &Array(Cell::new(Some(items))))?;
            }
            map.serialize_entry(key, value)?;
        }
        if let Some(items) = items {
            map.serialize_entry(self.key, &Array(Cell::new(Some(items))))?;
        }
        map.end()
    }
}

struct Array<I>(Cell<Option<I>>);

impl<I: Iterator<Item: Serialize>> Serialize for Array<I> {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.take().into_iter().flatten())
    }
}

/// `head`'s fields with `key` holding `items`, serialized as a whole
/// `Value` of them would be, building one item at a time.
pub fn object<I: Iterator<Item: Serialize>>(
    head: Map<String, Value>,
    key: &'static str,
    items: I,
) -> impl Serialize {
    Streamed {
        head,
        key,
        items: Cell::new(Some(items)),
    }
}

/// Prints `text` and a newline on stdout; a closed stdout ends it quietly.
pub fn print_text(text: &str) -> Result<()> {
    let mut out = std::io::stdout().lock();
    quiet_on_closed(writeln!(out, "{text}").and_then(|()| out.flush()))
}

/// Prints `head` with `key` holding `items` on stdout, compact with
/// `schema_version` under `--json`, else pretty. A closed stdout ends the
/// output quietly, as `layout --lines` does.
pub fn print(
    json_mode: bool,
    head: Map<String, Value>,
    key: &'static str,
    items: impl Iterator<Item = Value>,
) -> Result<()> {
    let out = std::io::BufWriter::new(std::io::stdout().lock());
    quiet_on_closed(write(out, json_mode, head, key, items))
}

fn quiet_on_closed(written: std::io::Result<()>) -> Result<()> {
    match written {
        Err(err) if err.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        written => {
            written.map_err(|err| Error::io("write_failed", format!("writing stdout: {err}"), err))
        }
    }
}

fn write(
    mut out: impl Write,
    json_mode: bool,
    mut head: Map<String, Value>,
    key: &'static str,
    items: impl Iterator<Item = Value>,
) -> std::io::Result<()> {
    if json_mode {
        head.insert("schema_version".into(), Value::from(1));
    }
    let object = object(head, key, items);
    if json_mode {
        serde_json::to_writer(&mut out, &object)?;
    } else {
        serde_json::to_writer_pretty(&mut out, &object)?;
    }
    writeln!(out)?;
    out.flush()
}

#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;
