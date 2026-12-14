//! The heads of a laser machine as the Machines tab and the Machine group show them and edit them
//! (`specs/qg91-machine-heads` criteria 1 to 3, 6 to 8; `ux-notes.md` 1, 2): the rows of the Heads
//! section, the typed text of its fields, and the Head pick of a page.

use curvyo_laser_core::{Head, HeadError, add_head, grouped, is_record_id};
use serde::Serialize;
use serde_json::{Value, json};

use super::super::Session;

/// One head's row in the Heads section; every number as the field shows it, empty for none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeadView {
    /// The head's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The optical power in W ("40", "10.5"), empty for none.
    pub power: String,
    /// The max feed in mm/min, empty for the machine's.
    pub max_feed: String,
    /// The spot size in mm ("0.08"), empty for none (`specs/qg91-machine-heads` criterion 26).
    pub spot: String,
}

/// The Heads section of a maker's laser machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeadsView {
    /// The machine's max feed, what an empty head feed stands for (the field's placeholder).
    pub machine_feed: String,
    /// The heads in order, the first the default.
    pub rows: Vec<HeadView>,
    /// What a power test stored on the machine, a readout under the first head's Power field
    /// (`specs/3q0n` S12-C12, UX 16.8); left out when nothing is stored.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub results: Option<String>,
}

/// The Heads section of a laser machine with `heads` and the machine's `max_feed`.
pub(super) fn heads_view(heads: &[Head], max_feed: u32, results: Option<String>) -> HeadsView {
    HeadsView {
        machine_feed: max_feed.to_string(),
        results,
        rows: heads
            .iter()
            .map(|head| HeadView {
                id: head.id.clone(),
                name: head.name.clone(),
                power: head
                    .optical_power
                    .map_or_else(String::new, |p| super::number(p.watts())),
                max_feed: head
                    .max_feed
                    .map_or_else(String::new, |f| f.get().to_string()),
                spot: head
                    .spot
                    .map_or_else(String::new, |s| super::number(s.mm())),
            })
            .collect(),
    }
}

/// "40 W · 18,000 mm/min · 0.08 mm": what a head sets, an empty value left out (ux-notes 2.1,
/// 13.2).
fn pick_detail(head: &Head) -> String {
    let power = head
        .optical_power
        .map(|p| format!("{} W", super::number(p.watts())));
    let feed = head
        .max_feed
        .map(|f| format!("{} mm/min", grouped(u64::from(f.get()))));
    let spot = head.spot.map(|s| format!("{} mm", super::number(s.mm())));
    [power, feed, spot]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The typed text of a Power or Max feed field: `None` for an empty field, else the number.
fn typed_optional(text: &str, refusal: HeadError) -> Result<Option<f64>, HeadError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.replace(',', "")
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .map(Some)
        .ok_or(refusal)
}

/// The heads `heads` with the edit `key` applied: `head_add` appends a head whose id is `text`,
/// `head.<i>.delete` removes head `i`, and `head.<i>.name`, `.power`, `.feed`, `.spot` set it from
/// `text`.
/// `None` for a key of another field.
pub(super) fn edit_heads(
    heads: &mut Vec<Head>,
    key: &str,
    text: &str,
) -> Option<Result<(), String>> {
    if key == "head_add" {
        let id = text.to_owned();
        return Some(if is_record_id(&id) {
            add_head(heads, id).map_err(|e| e.to_string())
        } else {
            Err(String::new())
        });
    }
    let (index, field) = key.strip_prefix("head.")?.split_once('.')?;
    let index: usize = index.parse().ok()?;
    if index >= heads.len() {
        return Some(Err(String::new()));
    }
    let edit = match field {
        "name" => heads[index].set_name(text),
        "power" => typed_optional(text, HeadError::Power).and_then(|n| heads[index].set_power(n)),
        "feed" => typed_optional(text, HeadError::Feed).and_then(|n| heads[index].set_feed(n)),
        "spot" => typed_optional(text, HeadError::Spot).and_then(|n| heads[index].set_spot(n)),
        "delete" => {
            heads.remove(index);
            Ok(())
        }
        _ => return Some(Err(String::new())),
    };
    Some(edit.map_err(|e| e.to_string()))
}

/// The History name of the head edit `key`: "Add head", "Rename head", "Delete head", else
/// "Edit head" (ux-notes 1.4); `None` for a key that is no head edit.
pub(super) fn step_name(key: &str) -> Option<&'static str> {
    if key == "head_add" {
        return Some("Add head");
    }
    let field = key.strip_prefix("head.")?.split_once('.')?.1;
    Some(match field {
        "name" => "Rename head",
        "delete" => "Delete head",
        _ => "Edit head",
    })
}

impl Session {
    /// Add head (criterion 2): appends a head "Head n" to the maker's laser machine `id` with the
    /// id made from `random`, one step "Add head". Whether it was added.
    pub fn add_machine_head(&mut self, id: &str, random: [u8; 16], now_ms: i64) -> bool {
        let head_id = curvyo_laser_core::new_record_id(random);
        let before = self
            .manufacturing
            .machine
            .profiles
            .find(id)
            .map(|p| p.values.heads.len());
        let _ = self.set_machine_value(id, "head_add", &head_id, now_ms);
        let after = self
            .manufacturing
            .machine
            .profiles
            .find(id)
            .map(|p| p.values.heads.len());
        before.is_some() && after > before
    }

    /// The Head pick of the active laser page, `null` while its machine copy has no heads:
    /// `{ name, rows: [{ id, name, detail, chosen }] }` with the active head's name for the
    /// closed label (criterion 3).
    pub(super) fn head_pick_view(&self) -> Value {
        let Some(copy) = self.active_copy() else {
            return Value::Null;
        };
        let copy = copy.read.copy;
        let Some(active) = copy.active().map(|head| head.id.clone()) else {
            return Value::Null;
        };
        let rows: Vec<Value> = copy
            .values
            .heads
            .iter()
            .map(|head| {
                json!({
                    "id": head.id,
                    "name": head.name,
                    "detail": pick_detail(head),
                    "chosen": head.id == active,
                })
            })
            .collect();
        let name = copy
            .active()
            .map_or_else(String::new, |head| head.name.clone());
        json!({ "name": name, "rows": rows })
    }
}
