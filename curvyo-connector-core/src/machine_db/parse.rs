//! Parses the text of one machine database entry into an [`Entry`], or into an error that names the
//! broken place (ADR qhxy decision 2, ADR 5wxg decision 8, `specs/cac8` MS13).

use std::collections::BTreeSet;

use toml::{Table, Value};

use super::entry::{
    CncTable, Entry, EntryError, Kind, LaserTable, MAX_EXTENT_MM, Source, Sourced, Status, Values,
    Variant,
};
use crate::millimetres::Millimetres;

const TOP_KEYS: &[&str] = &[
    "schema",
    "id",
    "name",
    "vendor",
    "status",
    "note",
    "sources",
    "machine",
    "laser",
    "cnc",
    "connection",
    "tool_change",
    "settings",
    "variants",
];
const VARIANT_KEYS: &[&str] = &[
    "axis",
    "id",
    "name",
    "machine",
    "laser",
    "cnc",
    "connection",
    "tool_change",
    "settings",
];

/// Reads the entry in `text`, the content of the file `file` (`acme-3018.toml`).
///
/// # Errors
/// [`EntryError`] naming the file, the field and the reason, for an unknown key, a value that is
/// not `{ v, src, at }`, a `src` that names no source, a value out of range or a missing part.
pub fn parse(file: &str, text: &str) -> Result<Entry, EntryError> {
    let table: Table = text.parse().map_err(|e: toml::de::Error| EntryError {
        file: file.to_owned(),
        field: "(file)".to_owned(),
        why: e.message().to_owned(),
    })?;
    Reader {
        file,
        sources: BTreeSet::new(),
    }
    .entry(&table)
}

/// A `{ v, src, at }` value before `v` is read.
struct Stated<'t> {
    v: &'t Value,
    src: String,
    at: String,
}

impl Stated<'_> {
    fn wrap<T>(&self, v: T) -> Sourced<T> {
        Sourced {
            v,
            src: self.src.clone(),
            at: self.at.clone(),
        }
    }
}

struct Reader<'a> {
    file: &'a str,
    sources: BTreeSet<String>,
}

type Res<T> = Result<T, EntryError>;

mod tables;

impl Reader<'_> {
    fn err(&self, field: &str, why: &str) -> EntryError {
        EntryError {
            file: self.file.to_owned(),
            field: field.to_owned(),
            why: why.to_owned(),
        }
    }

    fn keys(&self, path: &str, table: &Table, allowed: &[&str]) -> Res<()> {
        for key in table.keys() {
            if !allowed.contains(&key.as_str()) {
                return Err(self.err(&join(path, key), "unknown key"));
            }
        }
        Ok(())
    }

    fn need<'t>(&self, path: &str, table: &'t Table, key: &str) -> Res<&'t Value> {
        table
            .get(key)
            .ok_or_else(|| self.err(&join(path, key), "is missing"))
    }

    fn string(&self, path: &str, value: &Value) -> Res<String> {
        match value {
            Value::String(s) if !s.trim().is_empty() => Ok(s.clone()),
            _ => Err(self.err(path, "must be a text")),
        }
    }

    fn id_text(&self, path: &str, value: &Value, min: usize, max: usize) -> Res<String> {
        let id = self.string(path, value)?;
        let fits = (min..=max).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if fits {
            Ok(id)
        } else {
            Err(self.err(path, "must be lower case a-z, 0-9 and - only"))
        }
    }

    fn table<'t>(&self, path: &str, value: &'t Value) -> Res<&'t Table> {
        value
            .as_table()
            .ok_or_else(|| self.err(path, "must be a table"))
    }

    /// `{ v, src, at }` as its three parts.
    fn sourced<'t>(&self, path: &str, raw: &'t Value) -> Res<Stated<'t>> {
        let table = raw
            .as_table()
            .ok_or_else(|| self.err(path, "must be { v, src, at }"))?;
        self.keys(path, table, &["v", "src", "at"])?;
        let part = |key: &str| {
            table
                .get(key)
                .ok_or_else(|| self.err(path, &format!("`{key}` is missing")))
        };
        let v = part("v")?;
        let src = self.string(&join(path, "src"), part("src")?)?;
        let at = self.string(&join(path, "at"), part("at")?)?;
        if !self.sources.contains(&src) {
            return Err(self.err(&join(path, "src"), "names no source of the entry"));
        }
        Ok(Stated { v, src, at })
    }

    fn number(&self, path: &str, value: &Value) -> Res<f64> {
        let n = match value {
            Value::Integer(i) => i32::try_from(*i).ok().map(f64::from),
            Value::Float(f) => Some(*f),
            _ => None,
        };
        n.filter(|n| n.is_finite())
            .ok_or_else(|| self.err(path, "must be a number"))
    }

    fn not_negative(&self, path: &str, value: &Value) -> Res<f64> {
        let n = self.number(path, value)?;
        if n < 0.0 {
            return Err(self.err(path, "must not be negative"));
        }
        Ok(n)
    }

    fn extent(&self, path: &str, value: &Value) -> Res<Millimetres> {
        let n = self.number(path, value)?;
        if n > 0.0 && n <= MAX_EXTENT_MM {
            Ok(Millimetres(n))
        } else {
            Err(self.err(path, "must be more than 0 and at most 10,000 mm"))
        }
    }

    fn pair<T>(&self, path: &str, value: &Value, one: impl Fn(&Value) -> Res<T>) -> Res<[T; 2]> {
        match value.as_array().map(Vec::as_slice) {
            Some([a, b]) => Ok([one(a)?, one(b)?]),
            _ => Err(self.err(path, "must be a list of two numbers")),
        }
    }

    fn boolean(&self, path: &str, value: &Value) -> Res<bool> {
        value
            .as_bool()
            .ok_or_else(|| self.err(path, "must be true or false"))
    }

    fn entry(mut self, top: &Table) -> Res<Entry> {
        self.keys("", top, TOP_KEYS)?;
        match top.get("schema") {
            Some(Value::Integer(1)) => {}
            _ => return Err(self.err("schema", "must be 1")),
        }
        let id = self.id_text("id", self.need("", top, "id")?, 3, 48)?;
        if self.file.strip_suffix(".toml") != Some(id.as_str()) {
            return Err(self.err("id", "must equal the file name without .toml"));
        }
        let name = self.string("name", self.need("", top, "name")?)?;
        let vendor = self.string("vendor", self.need("", top, "vendor")?)?;
        let sources = self.sources(top.get("sources"))?;
        let status = self.status(top)?;
        let values = self.values("", top)?;
        let variants = self.variants(top.get("variants"))?;
        let entry = Entry {
            id,
            name,
            vendor,
            status,
            sources,
            values,
            variants,
        };
        self.shape(&entry)?;
        Ok(entry)
    }

    fn sources(&mut self, raw: Option<&Value>) -> Res<Vec<Source>> {
        let list = raw
            .and_then(Value::as_array)
            .filter(|l| !l.is_empty())
            .ok_or_else(|| self.err("sources", "needs at least one [[sources]]"))?;
        let mut out = Vec::new();
        for (i, item) in list.iter().enumerate() {
            let path = format!("sources[{i}]");
            let table = self.table(&path, item)?;
            self.keys(&path, table, &["id", "title", "url"])?;
            let id = self.id_text(&join(&path, "id"), self.need(&path, table, "id")?, 1, 48)?;
            let title = self.string(&join(&path, "title"), self.need(&path, table, "title")?)?;
            // `url` is allowed (the vendored files have it) and dropped: the embedded copy has no
            // addresses and nothing reads them.
            if let Some(value) = table.get("url") {
                self.string(&join(&path, "url"), value)?;
            }
            if !self.sources.insert(id.clone()) {
                return Err(self.err(&join(&path, "id"), "is used twice"));
            }
            out.push(Source { id, title });
        }
        Ok(out)
    }

    fn status(&self, top: &Table) -> Res<Status> {
        let note = top.get("note");
        match top.get("status") {
            None => match note {
                None => Ok(Status::Described),
                Some(_) => Err(self.err("note", "only a placeholder has a note")),
            },
            Some(Value::String(s)) if s == "placeholder" => {
                let note = self.string(
                    "note",
                    note.ok_or_else(|| self.err("note", "a placeholder needs a note"))?,
                )?;
                Ok(Status::Placeholder { note })
            }
            Some(_) => Err(self.err("status", "must be \"placeholder\" when present")),
        }
    }

    /// The value tables of `table`, the entry or one variant at `path`.
    fn values(&self, path: &str, table: &Table) -> Res<Values> {
        let mut out = Values::default();
        let sub = |key: &str| -> Res<Option<&Table>> {
            table
                .get(key)
                .map(|v| self.table(&join(path, key), v))
                .transpose()
        };
        if let Some(t) = sub("machine")? {
            out.machine = self.machine(&join(path, "machine"), t)?;
        }
        if let Some(t) = sub("laser")? {
            out.laser = self.laser(&join(path, "laser"), t)?;
        }
        if let Some(t) = sub("cnc")? {
            out.cnc = self.cnc(&join(path, "cnc"), t)?;
        }
        if let Some(t) = sub("connection")? {
            out.connection = self.connection(&join(path, "connection"), t)?;
        }
        if let Some(t) = sub("tool_change")? {
            out.tool_change = self.tool_change(&join(path, "tool_change"), t)?;
        }
        if let Some(t) = sub("settings")? {
            out.settings = self.settings(&join(path, "settings"), t)?;
        }
        Ok(out)
    }

    fn variants(&self, raw: Option<&Value>) -> Res<Vec<Variant>> {
        let Some(raw) = raw else {
            return Ok(Vec::new());
        };
        let list = raw
            .as_array()
            .ok_or_else(|| self.err("variants", "must be a list of [[variants]]"))?;
        let mut out: Vec<Variant> = Vec::new();
        for (i, item) in list.iter().enumerate() {
            let path = format!("variants[{i}]");
            let table = self.table(&path, item)?;
            self.keys(&path, table, VARIANT_KEYS)?;
            let axis = self.id_text(
                &join(&path, "axis"),
                self.need(&path, table, "axis")?,
                1,
                48,
            )?;
            let id = self.id_text(&join(&path, "id"), self.need(&path, table, "id")?, 1, 48)?;
            let name = self.string(&join(&path, "name"), self.need(&path, table, "name")?)?;
            if out.iter().any(|v| v.id == id) {
                return Err(self.err(&join(&path, "id"), "is used twice"));
            }
            let values = self.values(&path, table)?;
            if values.machine.kind.is_some() {
                return Err(self.err(
                    &join(&path, "machine.kind"),
                    "a variant cannot state the kind",
                ));
            }
            out.push(Variant {
                axis,
                id,
                name,
                values,
            });
        }
        Ok(out)
    }

    /// The rules that look at the entry as a whole.
    fn shape(&self, entry: &Entry) -> Res<()> {
        let kind = entry.values.machine.kind.as_ref().map(|k| k.v);
        let machine = &entry.values.machine;
        if kind.is_none() {
            return Err(self.err("machine.kind", "is missing"));
        }
        let mut all = vec![(String::new(), &entry.values)];
        for (i, variant) in entry.variants.iter().enumerate() {
            all.push((format!("variants[{i}]."), &variant.values));
        }
        for (prefix, values) in all {
            let laser = values.laser != LaserTable::default();
            let cnc = values.cnc != CncTable::default();
            if laser && kind != Some(Kind::Laser) {
                return Err(self.err(&format!("{prefix}laser"), "only a laser has this table"));
            }
            if cnc && kind != Some(Kind::Cnc) {
                return Err(self.err(&format!("{prefix}cnc"), "only a mill has this table"));
            }
        }
        let mut axes: Vec<(&str, usize)> = Vec::new();
        for variant in &entry.variants {
            match axes.iter_mut().find(|(axis, _)| *axis == variant.axis) {
                Some((_, count)) => *count += 1,
                None => axes.push((&variant.axis, 1)),
            }
        }
        if let Some((axis, _)) = axes.iter().find(|(_, count)| *count < 2) {
            return Err(self.err(
                "variants",
                &format!("the axis `{axis}` needs at least two variants"),
            ));
        }
        if entry.is_placeholder() {
            return Ok(());
        }
        if machine.controller.is_none() {
            return Err(self.err("machine.controller", "is missing"));
        }
        let area_somewhere = machine.work_area.is_some()
            || entry
                .variants
                .iter()
                .any(|v| v.values.machine.work_area.is_some());
        if !area_somewhere {
            return Err(self.err("machine.work_area", "is missing"));
        }
        Ok(())
    }
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}
