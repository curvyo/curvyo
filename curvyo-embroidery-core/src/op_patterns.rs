//! An operation's stored pattern state beside its numbers (`specs/0160-embroidery` criteria 147,
//! 149, 151, 156, `adrs.md` EM52, EM53): the motif reference, the Tartan sett and a fill's Pattern
//! group, read with damage as the default, edited one value at a time and written back.

use curvyo_document_core::NodeId;
use serde_json::{Map, Value, json};

use crate::operation::{OpKind, ThreadColour};

/// The `op_settings` key of a Pattern stitch's motif (criterion 156).
pub const KEY_MOTIF: &str = "motif";
/// The `op_settings` key of a Tartan's sett, one atomic value (`adrs.md` EM53).
pub const KEY_SETT: &str = "sett";
/// The `op_settings` key of a fill's Pattern group (criterion 156 names it `pattern`, which
/// Meander's tile pick already holds; Proposal, `plan.md` E13).
pub const KEY_FILL_PATTERN: &str = "fill_pattern";

/// The widest and narrowest stripe in mm (criterion 151).
const STRIPE_MM: (f64, f64) = (0.5, 100.0);
/// The range of a fill pattern's spacing in mm (criterion 149).
const SPACING_MM: (f64, f64) = (2.0, 200.0);

/// One stripe of a Tartan's sett.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettStripe {
    /// Its thread.
    pub thread: ThreadColour,
    /// Its width in mm, 0.5 to 100.
    pub width_mm: f64,
}

/// How a fill pattern meets the rows (criterion 149).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PatternMode {
    /// A needle point added at every crossing (Ink/Stitch's pattern).
    #[default]
    Add,
    /// The nearest needle point moved onto a crossing within half a Max stitch, else added.
    Shift,
}

impl PatternMode {
    const fn key(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Shift => "shift",
        }
    }
}

/// A fill's Pattern group as stored (criterion 149).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FillPattern {
    /// The motif item, `None` for none: the fill sews as built.
    pub motif: Option<NodeId>,
    /// Spacing X in mm, `None` until typed: the motif's width plus 2 mm.
    pub spacing_x: Option<f64>,
    /// Spacing Y in mm, `None` until typed: the motif's height plus 2 mm.
    pub spacing_y: Option<f64>,
    /// Add or Shift.
    pub mode: PatternMode,
}

/// What an operation stores beside its numbers for the pattern kinds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OpPatterns {
    /// A Pattern stitch's motif item.
    pub motif: Option<NodeId>,
    /// A Tartan's sett, never empty for a Tartan.
    pub sett: Vec<SettStripe>,
    /// A fill's Pattern group.
    pub fill: FillPattern,
}

/// A new Tartan's sett: red 10 mm and black 5 mm (`ux-notes.md` 26.7, E59).
#[must_use]
pub fn default_sett() -> Vec<SettStripe> {
    vec![
        SettStripe {
            thread: ThreadColour::rgb(0xC6, 0x28, 0x28),
            width_mm: 10.0,
        },
        SettStripe {
            thread: ThreadColour::rgb(0x1A, 0x1A, 0x1A),
            width_mm: 5.0,
        },
    ]
}

fn node_of(value: &Value) -> Option<NodeId> {
    serde_json::from_value(value.clone()).ok()
}

fn node_value(id: NodeId) -> Value {
    serde_json::to_value(id).unwrap_or(Value::Null)
}

fn in_range(v: f64, (lo, hi): (f64, f64)) -> bool {
    v.is_finite() && v >= lo - 1e-9 && v <= hi + 1e-9
}

fn stripe_of(value: &Value) -> Option<SettStripe> {
    let thread = ThreadColour::parse(value.get("colour")?.as_str()?)?;
    let width_mm = value.get("width_mm")?.as_f64()?;
    in_range(width_mm, STRIPE_MM).then_some(SettStripe { thread, width_mm })
}

impl OpPatterns {
    /// The pattern state of an operation of `kind` stored in `stored`, and how many values read
    /// as their default: a motif that is no node id, a sett that is empty or holds a damaged
    /// stripe (the default sett), a damaged spacing or mode (criterion 156).
    #[must_use]
    pub fn read(kind: OpKind, stored: &Map<String, Value>) -> (Self, usize) {
        let mut out = Self::default();
        let mut damaged = 0;
        if kind == OpKind::PatternStitch
            && let Some(value) = stored.get(KEY_MOTIF)
        {
            out.motif = node_of(value);
            damaged += usize::from(out.motif.is_none());
        }
        if kind == OpKind::Tartan {
            let sett: Option<Vec<SettStripe>> = stored
                .get(KEY_SETT)
                .and_then(Value::as_array)
                .map(|a| a.iter().map(stripe_of).collect())
                .and_then(|s: Option<Vec<SettStripe>>| s.filter(|s| !s.is_empty()));
            damaged += usize::from(stored.contains_key(KEY_SETT) && sett.is_none());
            out.sett = sett.unwrap_or_else(default_sett);
        }
        if kind.takes_fill_pattern()
            && let Some(group) = stored.get(KEY_FILL_PATTERN).and_then(Value::as_object)
        {
            let (fill, bad) = read_fill(group);
            out.fill = fill;
            damaged += bad;
        }
        (out, damaged)
    }

    /// Writes the state of `kind` into `map`: nothing for a kind without patterns, no fill
    /// pattern while it is the default.
    pub fn write_into(&self, kind: OpKind, map: &mut Map<String, Value>) {
        if kind == OpKind::PatternStitch
            && let Some(id) = self.motif
        {
            map.insert(KEY_MOTIF.to_owned(), node_value(id));
        }
        if kind == OpKind::Tartan {
            let sett: Vec<Value> = self
                .sett
                .iter()
                .map(|s| json!({ "colour": s.thread.hex(), "width_mm": s.width_mm }))
                .collect();
            map.insert(KEY_SETT.to_owned(), Value::Array(sett));
        }
        if kind.takes_fill_pattern() && self.fill != FillPattern::default() {
            let mut group = Map::new();
            if let Some(id) = self.fill.motif {
                group.insert("motif".to_owned(), node_value(id));
            }
            if let Some(x) = self.fill.spacing_x {
                group.insert("spacing_x_mm".to_owned(), json!(x));
            }
            if let Some(y) = self.fill.spacing_y {
                group.insert("spacing_y_mm".to_owned(), json!(y));
            }
            group.insert("mode".to_owned(), json!(self.fill.mode.key()));
            map.insert(KEY_FILL_PATTERN.to_owned(), Value::Object(group));
        }
    }

    /// The new state of an operation of `kind`: a Tartan's default sett.
    #[must_use]
    pub fn new_of(kind: OpKind) -> Self {
        Self {
            sett: if kind == OpKind::Tartan {
                default_sett()
            } else {
                Vec::new()
            },
            ..Self::default()
        }
    }

    /// The motif `kind` reads: a Pattern stitch's own, a fill's Pattern group's.
    #[must_use]
    pub const fn motif_of(&self, kind: OpKind) -> Option<NodeId> {
        match kind {
            OpKind::PatternStitch => self.motif,
            _ if kind.takes_fill_pattern() => self.fill.motif,
            _ => None,
        }
    }

    /// Sets (or with `None` clears) the motif `kind` reads.
    pub const fn set_motif(&mut self, kind: OpKind, motif: Option<NodeId>) {
        if matches!(kind, OpKind::PatternStitch) {
            self.motif = motif;
        } else {
            self.fill.motif = motif;
        }
    }
}

fn read_fill(group: &Map<String, Value>) -> (FillPattern, usize) {
    let mut damaged = 0;
    let mut fill = FillPattern::default();
    if let Some(v) = group.get("motif") {
        fill.motif = node_of(v);
        damaged += usize::from(fill.motif.is_none());
    }
    let mut spacing = |key: &str| -> Option<f64> {
        let v = group.get(key)?;
        let mm = v.as_f64().filter(|&mm| in_range(mm, SPACING_MM));
        damaged += usize::from(mm.is_none());
        mm
    };
    fill.spacing_x = spacing("spacing_x_mm");
    fill.spacing_y = spacing("spacing_y_mm");
    match group.get("mode").and_then(Value::as_str) {
        None => damaged += usize::from(group.contains_key("mode")),
        Some("add") => fill.mode = PatternMode::Add,
        Some("shift") => fill.mode = PatternMode::Shift,
        Some(_) => damaged += 1,
    }
    (fill, damaged)
}

/// `patterns` with the pattern value `key` set to the typed `text` (criteria 149, 151): a fill
/// pattern's `fill_pattern.spacing_x_mm`, `fill_pattern.spacing_y_mm` or `fill_pattern.mode`
/// (`add` or `shift`); a sett's `sett.add` (a copy of the last stripe), `sett.remove`,
/// `sett.up` or `sett.down` (`text` the stripe's index), `sett.colour.<i>` ("#RRGGBB") or
/// `sett.width.<i>` (mm). `None` when `key` is no pattern value.
///
/// # Errors
/// The field message for a value that does not read or is out of its range.
#[must_use]
pub fn edit_pattern(
    patterns: &OpPatterns,
    key: &str,
    text: &str,
) -> Option<Result<OpPatterns, String>> {
    let mut out = patterns.clone();
    let number = || {
        text.trim()
            .parse::<f64>()
            .map_err(|_| "Enter a number.".to_owned())
    };
    let index = || {
        text.trim()
            .parse::<usize>()
            .ok()
            .filter(|&i| i < out.sett.len())
    };
    let result = match key {
        "fill_pattern.spacing_x_mm" | "fill_pattern.spacing_y_mm" => number().and_then(|mm| {
            let mm = (mm * 10.0).round() / 10.0;
            if !in_range(mm, SPACING_MM) {
                return Err(if key.ends_with("x_mm") {
                    "Spacing X is 2 to 200 mm.".to_owned()
                } else {
                    "Spacing Y is 2 to 200 mm.".to_owned()
                });
            }
            if key.ends_with("x_mm") {
                out.fill.spacing_x = Some(mm);
            } else {
                out.fill.spacing_y = Some(mm);
            }
            Ok(())
        }),
        "fill_pattern.mode" => match text.trim() {
            "add" => {
                out.fill.mode = PatternMode::Add;
                Ok(())
            }
            "shift" => {
                out.fill.mode = PatternMode::Shift;
                Ok(())
            }
            _ => Err("Mode is Add or Shift.".to_owned()),
        },
        "sett.add" => {
            let last = out.sett.last().copied().unwrap_or(default_sett()[1]);
            out.sett.push(last);
            Ok(())
        }
        "sett.remove" => match index() {
            Some(i) if out.sett.len() > 1 => {
                out.sett.remove(i);
                Ok(())
            }
            _ => Err("The sett keeps one stripe.".to_owned()),
        },
        "sett.up" | "sett.down" => match index() {
            Some(i) => {
                let j = if key == "sett.up" {
                    i.checked_sub(1)
                } else {
                    Some(i + 1).filter(|&j| j < out.sett.len())
                };
                if let Some(j) = j {
                    out.sett.swap(i, j);
                }
                Ok(())
            }
            None => Err(String::new()),
        },
        _ => return edit_stripe(&mut out, key, text).map(|r| r.map(|()| out)),
    };
    Some(result.map(|()| out))
}

/// A stripe's colour or width edit (`sett.colour.<i>`, `sett.width.<i>`).
fn edit_stripe(out: &mut OpPatterns, key: &str, text: &str) -> Option<Result<(), String>> {
    let (what, index) = key.strip_prefix("sett.")?.split_once('.')?;
    let i: usize = index.parse().ok()?;
    let stripe = out.sett.get_mut(i)?;
    Some(match what {
        "colour" => ThreadColour::parse(text.trim())
            .map(|t| stripe.thread = t)
            .ok_or_else(|| "Pick a colour.".to_owned()),
        "width" => text
            .trim()
            .parse::<f64>()
            .map_err(|_| "Enter a number.".to_owned())
            .and_then(|mm| {
                let mm = (mm * 10.0).round() / 10.0;
                if in_range(mm, STRIPE_MM) {
                    stripe.width_mm = mm;
                    Ok(())
                } else {
                    Err("Width is 0.5 to 100 mm.".to_owned())
                }
            }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tartan_without_a_sett_reads_the_default_and_an_empty_one_is_damage() {
        let (p, bad) = OpPatterns::read(OpKind::Tartan, &Map::new());
        assert_eq!((p.sett.len(), bad), (2, 0));
        let mut stored = Map::new();
        stored.insert(KEY_SETT.to_owned(), json!([]));
        let (p, bad) = OpPatterns::read(OpKind::Tartan, &stored);
        assert_eq!((p.sett, bad), (default_sett(), 1));
    }

    #[test]
    fn a_sett_and_a_fill_pattern_write_and_read_back() {
        let mut p = OpPatterns::new_of(OpKind::Tartan);
        p = edit_pattern(&p, "sett.add", "").unwrap().unwrap();
        p = edit_pattern(&p, "sett.colour.2", "#00FF00")
            .unwrap()
            .unwrap();
        p = edit_pattern(&p, "sett.width.2", "2.5").unwrap().unwrap();
        p = edit_pattern(&p, "sett.up", "2").unwrap().unwrap();
        let mut map = Map::new();
        p.write_into(OpKind::Tartan, &mut map);
        assert_eq!(OpPatterns::read(OpKind::Tartan, &map), (p.clone(), 0));
        assert_eq!(p.sett[1].width_mm, 2.5);
        let mut f = OpPatterns::default();
        f = edit_pattern(&f, "fill_pattern.spacing_x_mm", "12")
            .unwrap()
            .unwrap();
        f = edit_pattern(&f, "fill_pattern.mode", "shift")
            .unwrap()
            .unwrap();
        let mut map = Map::new();
        f.write_into(OpKind::Tatami, &mut map);
        assert_eq!(OpPatterns::read(OpKind::Tatami, &map), (f, 0));
        assert_eq!(
            edit_pattern(&OpPatterns::default(), "fill_pattern.spacing_y_mm", "1"),
            Some(Err("Spacing Y is 2 to 200 mm.".to_owned()))
        );
    }
}
