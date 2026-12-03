use std::cell::Cell;
use std::io::Write;

use docrs::{Error, Result};
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::{Map, Value};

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
                map.serialize_entry(self.key, &array(items))?;
            }
            map.serialize_entry(key, value)?;
        }
        if let Some(items) = items {
            map.serialize_entry(self.key, &array(items))?;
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

pub(crate) fn array<I: Iterator<Item: Serialize>>(items: I) -> impl Serialize {
    Array(Cell::new(Some(items)))
}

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

pub fn print_text(text: &str) -> Result<()> {
    let mut out = std::io::stdout().lock();
    quiet_on_closed(
        writeln!(out, "{text}").and_then(|()| out.flush()),
        "writing stdout",
    )
}

pub fn print(
    json_mode: bool,
    head: Map<String, Value>,
    key: &'static str,
    items: impl Iterator<Item = Value>,
) -> Result<()> {
    let out = std::io::BufWriter::new(std::io::stdout().lock());
    quiet_on_closed(write(out, json_mode, head, key, items), "writing stdout")
}

pub(crate) fn quiet_on_closed(written: std::io::Result<()>, writing: &str) -> Result<()> {
    match written {
        Err(err) if err.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        written => {
            written.map_err(|err| Error::io("write_failed", format!("{writing}: {err}"), err))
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
