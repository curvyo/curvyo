//! Names the rows of `ux-notes.md` 2.1 that the connector of a moved machine holds, for the edit
//! routing and the block of 2.3.

use machine_formats_core::gcode::MachineConfig;
use serde::Serialize;
use serde_json::Value;

use super::section::{Mode, Values};

/// Whether the edit `key` of a machine record sets a row the connector holds (the dialect pick,
/// the program lines, the tool-change description with its probe fields, the changer, the air
/// choice). Everything else stays the profile's.
pub(super) fn is_row_key(mode: Mode, key: &str) -> bool {
    match key {
        "program_header" | "program_footer" | "output" => true,
        "tool_change" | "changer" | "probe" | "probe_plate_mm" | "probe_feed_mm_min"
        | "probe_distance_mm" => mode == Mode::Spindle,
        "addon_add" => mode == Mode::Laser,
        _ => mode == Mode::Laser && key.starts_with("addon."),
    }
}

/// One row of the block: the row's name, the two values and the sentence a screen reader says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct DiffRow {
    pub(super) name: &'static str,
    pub(super) this: String,
    pub(super) connector: String,
    pub(super) spoken: String,
}

fn number(value: Option<&Value>) -> String {
    value.and_then(Value::as_f64).map_or_else(String::new, |n| {
        if n.fract() == 0.0 {
            format!("{n:.0}")
        } else {
            n.to_string()
        }
    })
}

fn plural(n: usize, one: &str, many: &str) -> String {
    match n {
        0 => format!("no {many}"),
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// How a value reads in a row: a number without a trailing `.0`, a position as "x, y", a list by
/// its items.
fn value_text(value: &Value) -> String {
    match value {
        Value::Null => "none".to_owned(),
        Value::Number(_) => number(Some(value)),
        Value::String(text) => text.clone(),
        Value::Bool(flag) => if *flag { "on" } else { "off" }.to_owned(),
        Value::Array(items) if items.len() == 2 && items.iter().all(Value::is_number) => {
            format!("{}, {}", number(items.first()), number(items.get(1)))
        }
        Value::Array(items) => items.iter().map(value_text).collect::<Vec<_>>().join("; "),
        Value::Object(map) => map
            .iter()
            .map(|(k, v)| format!("{k} {}", value_text(v)))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// The first leaf (by its dotted name) where `a` and `b` differ, with both values.
fn first_difference(a: &Value, b: &Value) -> Option<(String, String, String)> {
    if let (Value::Object(x), Value::Object(y)) = (a, b) {
        let mut keys: Vec<&String> = x.keys().chain(y.keys()).collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            let (p, q) = (
                x.get(key).unwrap_or(&Value::Null),
                y.get(key).unwrap_or(&Value::Null),
            );
            if let Some((name, va, vb)) = first_difference(p, q) {
                return Some((
                    format!("{key}.{name}").trim_end_matches('.').to_owned(),
                    va,
                    vb,
                ));
            }
        }
        return None;
    }
    (a != b).then(|| (String::new(), value_text(a), value_text(b)))
}

/// Two header or footer lists as row texts: the counts when they differ, else the first line that
/// differs (equal counts of different lines must not read as equal).
fn lines_pair(a: &Value, b: &Value) -> (String, String) {
    let (x, y) = (
        a.as_array().cloned().unwrap_or_default(),
        b.as_array().cloned().unwrap_or_default(),
    );
    if x.len() != y.len() {
        return (
            plural(x.len(), "line", "lines"),
            plural(y.len(), "line", "lines"),
        );
    }
    let at = x.iter().zip(&y).position(|(p, q)| p != q).unwrap_or(0);
    let line = |list: &[Value]| {
        format!(
            "line {}: {}",
            at + 1,
            list.get(at).map_or(String::new(), value_text)
        )
    };
    (line(&x), line(&y))
}

fn probe(value: &Value) -> String {
    if value.get("on").and_then(Value::as_bool) != Some(true) {
        return "off".to_owned();
    }
    format!(
        "on, plate {} mm, feed {}, distance {} mm",
        number(value.get("plate_mm")),
        number(value.get("feed_mm_min")),
        number(value.get("distance_mm"))
    )
}

fn air(value: &Value) -> String {
    if let Some(analog) = value.get("analog") {
        return format!("Output {}", number(analog.get("output")));
    }
    if let Some(marker) = value.get("marker") {
        let hook = marker.get("hook").and_then(Value::as_str).unwrap_or("");
        return format!("Hook {hook}");
    }
    "none".to_owned()
}

/// The scenario word of a `change` description.
fn scenario(change: &Value) -> &'static str {
    match change.get("measure") {
        Some(Value::String(_)) | None => "no measuring",
        Some(m) if m.get("plate").is_some() => "plate",
        Some(m) if m.get("sensor").is_some() => "sensor",
        Some(_) => "plate on the workpiece",
    }
}

/// The `at_mm` of a plate or sensor, with the row name that names it.
fn measure_at(change: &Value) -> (&'static str, Value) {
    let measure = change.get("measure").unwrap_or(&Value::Null);
    let (name, inner) = match (measure.get("plate"), measure.get("sensor")) {
        (Some(p), _) => ("Plate position", p),
        (_, Some(s)) => ("Sensor position", s),
        _ => ("Plate position", &Value::Null),
    };
    (name, inner.get("at_mm").cloned().unwrap_or(Value::Null))
}

/// `change` without what has a row of its own, for the Tool change row's first detail.
fn change_rest(change: &Value) -> Value {
    let mut rest = change.clone();
    if let Some(map) = rest.as_object_mut() {
        map.remove("safe_z_mm");
        map.remove("change_at_mm");
        if let Some(Value::Object(m)) = map
            .get_mut("measure")
            .and_then(|m| m.as_object_mut().and_then(|o| o.values_mut().next()))
        {
            m.remove("at_mm");
        }
    }
    rest
}

type Leaf = (&'static str, String, String);

/// The rows of the tool-change description: scenario, safe Z, change and plate or sensor position.
fn change_leaves(ca: &Value, cb: &Value, out: &mut Vec<Leaf>) {
    if ca != cb {
        let (ka, kb) = (
            if ca.is_null() { "none" } else { scenario(ca) },
            if cb.is_null() { "none" } else { scenario(cb) },
        );
        if let (false, false, Some((field, va, vb))) = (
            ca.is_null(),
            cb.is_null(),
            first_difference(&change_rest(ca), &change_rest(cb)),
        ) {
            let named = |v: String| {
                if field.is_empty() {
                    v
                } else {
                    format!("{field} {v}")
                }
            };
            if ka == kb {
                out.push((
                    "Tool change",
                    format!("{ka}, {}", named(va)),
                    format!("{kb}, {}", named(vb)),
                ));
            } else {
                out.push(("Tool change", ka.to_owned(), kb.to_owned()));
            }
        } else if ka != kb {
            out.push(("Tool change", ka.to_owned(), kb.to_owned()));
        }
        let at = |c: &Value, key: &str| c.get(key).map_or_else(|| "none".to_owned(), value_text);
        if ca.is_object() && cb.is_object() {
            if ca.get("safe_z_mm") != cb.get("safe_z_mm") {
                out.push(("Safe Z", at(ca, "safe_z_mm"), at(cb, "safe_z_mm")));
            }
            if ca.get("change_at_mm") != cb.get("change_at_mm") {
                let place = |c: &Value| {
                    c.get("change_at_mm")
                        .map_or_else(|| "where Z retracts".to_owned(), value_text)
                };
                out.push(("Change position", place(ca), place(cb)));
            }
            let ((name, pa), (_, pb)) = (measure_at(ca), measure_at(cb));
            if ka == kb && pa != pb {
                out.push((name, value_text(&pa), value_text(&pb)));
            }
        }
    }
}

/// The rows of the tool changer: its settings and its magazine.
fn changer_leaves(ga: &Value, gb: &Value, out: &mut Vec<Leaf>) {
    if ga != gb {
        let rest = |g: &Value| {
            let mut g = g.clone();
            if let Some(map) = g.as_object_mut() {
                map.remove("pockets");
            }
            g
        };
        let word = |g: &Value| {
            g.get("path")
                .and_then(Value::as_str)
                .map_or_else(|| "none".to_owned(), str::to_owned)
        };
        if rest(ga) != rest(gb) {
            let detail = first_difference(&rest(ga), &rest(gb));
            let texts = |g: &Value, pick: usize| match (&detail, g.is_null()) {
                (Some((field, va, vb)), false) if word(ga) == word(gb) => {
                    format!("{}, {field} {}", word(g), if pick == 0 { va } else { vb })
                }
                _ => word(g),
            };
            out.push(("Tool changer", texts(ga, 0), texts(gb, 1)));
        }
        let pockets = |g: &Value| {
            g.get("pockets")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        let (x, y) = (pockets(ga), pockets(gb));
        if x != y {
            let (a, b) = if x.len() == y.len() {
                let at = x.iter().zip(&y).position(|(p, q)| p != q).unwrap_or(0);
                let one = |l: &[Value]| {
                    format!(
                        "pocket {}: {}",
                        at + 1,
                        l.get(at).map_or(String::new(), value_text)
                    )
                };
                (one(&x), one(&y))
            } else {
                (
                    plural(x.len(), "pocket", "pockets"),
                    plural(y.len(), "pocket", "pockets"),
                )
            };
            out.push(("Magazine", a, b));
        }
    }
}

fn spindle_leaves(this: &Value, theirs: &Value, out: &mut Vec<Leaf>) {
    let null = Value::Null;
    let row = |name: &str| {
        (
            this.get(name).unwrap_or(&null),
            theirs.get(name).unwrap_or(&null),
        )
    };
    let (ca, cb) = row("change");
    if ca != cb {
        change_leaves(ca, cb, out);
    }
    let (pa, pb) = row("probe");
    if pa != pb {
        out.push(("Probe", probe(pa), probe(pb)));
    }
    let (ga, gb) = row("changer");
    if ga != gb {
        changer_leaves(ga, gb, out);
    }
}

/// The rows where `values` (the copy) differ from `config` (the connector's section), in the
/// order of 2.1; a row never shows the same text on both sides.
pub(super) fn differences(
    values: &Values,
    config: &MachineConfig,
    connector: &str,
) -> Vec<DiffRow> {
    let mode = values.mode();
    let theirs_values = values.with(config);
    let this = values.section();
    let theirs = serde_json::to_value(config)
        .ok()
        .and_then(|v| v.get(mode.key()).cloned())
        .unwrap_or(Value::Null);
    let null = Value::Null;
    let mut leaves: Vec<Leaf> = Vec::new();
    let get = |v: &'static str| (this.get(v).unwrap_or(&null), theirs.get(v).unwrap_or(&null));
    let (da, db) = get("dialect");
    if da != db {
        leaves.push((
            "Output format",
            values.format_label(),
            theirs_values.format_label(),
        ));
    }
    for (field, name) in [("header", "Header lines"), ("footer", "Footer lines")] {
        let (a, b) = get(field);
        if a != b {
            let (x, y) = lines_pair(a, b);
            leaves.push((name, x, y));
        }
    }
    match mode {
        Mode::Spindle => spindle_leaves(&this, &theirs, &mut leaves),
        Mode::Laser => {
            let (a, b) = get("air");
            if a != b {
                leaves.push(("Air pump", air(a), air(b)));
            }
        }
    }
    leaves
        .into_iter()
        .map(|(name, this, theirs)| DiffRow {
            name,
            spoken: format!("{name}, this Curvyo {this}, {connector} {theirs}"),
            this,
            connector: theirs,
        })
        .collect()
}
