//! The Feeds table of a CNC tool (`specs/0161-cnc-output` criteria 63, 64, 66, `adrs.md` CN22,
//! CN24): material rows beside the tool's own numbers (Default), the lookup of a page's material
//! with Default as the fallback, and the warn check's text.

use serde_json::{Map, Value, json};

use crate::tools::{Tool, ToolKind};
use crate::units::{FeedMmMin, Rpm, StepDown};

/// The most material rows a tool holds.
pub const MAX_FEED_ROWS: usize = 100;
/// The longest tool or material row name, in characters (criteria 62, 63).
pub const MAX_TOOL_NAME_CHARS: usize = 40;
/// The material a page without a pick runs with: the tool's own numbers (criterion 64).
pub const DEFAULT_MATERIAL: &str = "Default";

/// One material row of a tool's Feeds table (criterion 63): a drill uses Plunge and Spindle
/// speed only, its Feed and Step-down stay the tool's.
#[derive(Debug, Clone, PartialEq)]
pub struct FeedRow {
    /// The material's name, 1 to 40 characters.
    pub material: String,
    /// The cutting feed.
    pub feed: FeedMmMin,
    /// The plunge feed.
    pub plunge: FeedMmMin,
    /// The spindle speed, 1 to 100,000 rpm (machine-free, CN22).
    pub rpm: Rpm,
    /// The depth of one pass.
    pub step_down: StepDown,
}

/// A tool or material row name from typed text: trimmed, 1 to 40 characters.
///
/// # Errors
/// "Name is 1 to 40 characters." for an empty or longer name.
pub fn tool_name(text: &str) -> Result<String, String> {
    let name = text.trim();
    if name.is_empty() || name.chars().count() > MAX_TOOL_NAME_CHARS {
        return Err("Name is 1 to 40 characters.".to_owned());
    }
    Ok(name.to_owned())
}

impl FeedRow {
    /// A row named `material` holding `tool`'s own numbers (the "+ Material" copy of Default).
    #[must_use]
    pub fn of_tool(tool: &Tool, material: &str) -> Self {
        Self {
            material: material.to_owned(),
            feed: tool.feed,
            plunge: tool.plunge,
            rpm: tool.rpm,
            step_down: tool.step_down,
        }
    }

    /// The row as stored: a drill's row holds Plunge and Spindle speed only.
    #[must_use]
    pub fn to_json(&self, kind: ToolKind) -> Value {
        if kind == ToolKind::Drill {
            return json!({
                "material": self.material,
                "plunge_mm_min": self.plunge.get(),
                "rpm": self.rpm.get(),
            });
        }
        json!({
            "material": self.material,
            "feed_mm_min": self.feed.get(),
            "plunge_mm_min": self.plunge.get(),
            "rpm": self.rpm.get(),
            "step_down_mm": self.step_down.get(),
        })
    }

    /// The row `value` holds for `tool` (a drill's Feed and Step-down are the tool's), `None`
    /// for a row with an unknown key, a missing or out-of-range number or a bad name.
    #[must_use]
    pub fn of_json(value: &Value, tool: &Tool) -> Option<Self> {
        let map: &Map<String, Value> = value.as_object()?;
        let drill = tool.kind == ToolKind::Drill;
        let allowed: &[&str] = if drill {
            &["material", "plunge_mm_min", "rpm"]
        } else {
            &[
                "material",
                "feed_mm_min",
                "plunge_mm_min",
                "rpm",
                "step_down_mm",
            ]
        };
        if map.keys().any(|k| !allowed.contains(&k.as_str())) {
            return None;
        }
        let f = |key: &str| map.get(key).and_then(Value::as_f64);
        let material = tool_name(map.get("material")?.as_str()?).ok()?;
        let rpm = map
            .get("rpm")
            .and_then(Value::as_u64)
            .and_then(Rpm::new)
            .filter(|r| r.get() >= 1)?;
        let plunge = f("plunge_mm_min").and_then(FeedMmMin::new)?;
        let (feed, step_down) = if drill {
            (tool.feed, tool.step_down)
        } else {
            (
                f("feed_mm_min").and_then(FeedMmMin::new)?,
                f("step_down_mm").and_then(StepDown::new)?,
            )
        };
        Some(Self {
            material,
            feed,
            plunge,
            rpm,
            step_down,
        })
    }
}

/// Whether two material names are one material: compared without case (criterion 64).
fn same_material(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl Tool {
    /// The tool's row of `material`, compared without case.
    #[must_use]
    pub fn feed_row(&self, material: &str) -> Option<&FeedRow> {
        self.feeds
            .iter()
            .find(|row| same_material(&row.material, material))
    }

    /// The tool as it runs on a page of `material` (criterion 64): its row of that material,
    /// else its own numbers (Default); `true` when the material is not Default and the tool has
    /// no row of it (the warn check).
    #[must_use]
    pub fn for_material(&self, material: Option<&str>) -> (Self, bool) {
        let Some(material) = material.filter(|m| !same_material(m, DEFAULT_MATERIAL)) else {
            return (self.clone(), false);
        };
        let Some(row) = self.feed_row(material) else {
            return (self.clone(), true);
        };
        let mut tool = self.clone();
        tool.plunge = row.plunge;
        tool.rpm = row.rpm;
        if self.kind != ToolKind::Drill {
            tool.feed = row.feed;
            tool.step_down = row.step_down;
        }
        (tool, false)
    }

    /// The tool with material row `index`'s `field` (`material`, `feed_mm_min`,
    /// `plunge_mm_min`, `rpm`, `step_down_mm`; a drill has no `feed_mm_min` or `step_down_mm`)
    /// set to the typed `text` (criterion 63).
    ///
    /// # Errors
    /// The field message; an empty message for an unknown row or field.
    pub fn edit_feed_row(&self, index: usize, field: &str, text: &str) -> Result<Self, String> {
        let mut out = self.clone();
        let row = out.feeds.get_mut(index).ok_or_else(String::new)?;
        let number = text.trim().replace(',', "").parse::<f64>().ok();
        let feed = |name: &str| format!("{name} is 1 to 50,000 mm/min.");
        let drill = self.kind == ToolKind::Drill;
        match field {
            "material" => row.material = tool_name(text)?,
            "feed_mm_min" if !drill => {
                row.feed = number.and_then(FeedMmMin::new).ok_or(feed("Feed"))?;
            }
            "plunge_mm_min" => {
                row.plunge = number.and_then(FeedMmMin::new).ok_or(feed("Plunge"))?;
            }
            "rpm" => {
                row.rpm = text
                    .trim()
                    .replace(',', "")
                    .parse::<u64>()
                    .ok()
                    .and_then(Rpm::new)
                    .filter(|r| r.get() >= 1)
                    .ok_or("Spindle is 1 to 100,000 rpm.")?;
            }
            "step_down_mm" if !drill => {
                row.step_down = number
                    .and_then(StepDown::new)
                    .ok_or("Step-down is 0.1 to 25.0 mm.")?;
            }
            _ => return Err(String::new()),
        }
        Ok(out)
    }

    /// The name "+ Material" gives a new row (UX N31): `page_material` when it is not Default
    /// and the tool has no row of it, else "Material `<N>`" with the first free N.
    #[must_use]
    pub fn new_row_name(&self, page_material: Option<&str>) -> String {
        if let Some(m) = page_material
            && !same_material(m, DEFAULT_MATERIAL)
            && self.feed_row(m).is_none()
        {
            return m.to_owned();
        }
        (1..=MAX_FEED_ROWS + 1)
            .map(|n| format!("Material {n}"))
            .find(|name| self.feed_row(name).is_none())
            .unwrap_or_default()
    }
}

/// The material names of `tools`' Feeds tables for the page's Material pick (criterion 64):
/// sorted without case, names that differ only in case merged (the first kept).
#[must_use]
pub fn material_names<'a>(tools: impl IntoIterator<Item = &'a Tool>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for row in tools.into_iter().flat_map(|t| &t.feeds) {
        if !names.iter().any(|n| same_material(n, &row.material)) {
            names.push(row.material.clone());
        }
    }
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// The warn check of a tool without a row of the page's material (criterion 64, UX 20.3):
/// "Flat 3.175 mm has no feeds for MDF; Default is used.", kept to 70 characters by cutting the
/// tool name first (down to 12 characters) with an ellipsis, then the material name.
#[must_use]
pub fn no_feeds_text(tool: &str, material: &str) -> String {
    const LIMIT: usize = 70;
    const FIXED: usize = " has no feeds for ".len() + "; Default is used.".len();
    let cut = |text: &str, keep: usize| -> String {
        if text.chars().count() <= keep {
            return text.to_owned();
        }
        let mut out: String = text.chars().take(keep.saturating_sub(1)).collect();
        out.push('…');
        out
    };
    let (t, m) = (tool.chars().count(), material.chars().count());
    let room = LIMIT - FIXED;
    let tool_keep = if t + m <= room {
        t
    } else {
        room.saturating_sub(m).max(12).min(t)
    };
    let material_keep = room.saturating_sub(tool_keep);
    format!(
        "{} has no feeds for {}; Default is used.",
        cut(tool, tool_keep),
        cut(material, material_keep)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> Tool {
        Tool::new_of(ToolKind::Flat, "t")
    }

    #[test]
    fn c64_a_tool_runs_with_its_row_of_the_page_material_else_default() {
        let mut tool = flat();
        let mut row = FeedRow::of_tool(&tool, "MDF");
        row.feed = FeedMmMin::new(1_200.0).unwrap();
        tool.feeds.push(row);
        assert_eq!(tool.for_material(Some("mdf")).0.feed.get(), 1_200.0);
        assert_eq!(tool.for_material(Some("Default")), (tool.clone(), false));
        assert_eq!(tool.for_material(None), (tool.clone(), false));
        let (plywood, missing) = tool.for_material(Some("Plywood"));
        assert!(missing);
        assert_eq!(plywood.feed.get(), 800.0);
        assert_eq!(
            no_feeds_text(&tool.name(), "MDF"),
            "Flat 3.175 mm has no feeds for MDF; Default is used."
        );
        let long = no_feeds_text(&"T".repeat(60), &"M".repeat(40));
        assert_eq!(long.chars().count(), 70);
        assert!(long.starts_with("TTTTTTTTTTT… has no feeds for MMMM"));
    }

    #[test]
    fn c63_rows_edit_in_their_ranges_and_a_drill_row_holds_plunge_and_spindle() {
        let mut tool = flat();
        tool.feeds.push(FeedRow::of_tool(&tool, "MDF"));
        assert_eq!(
            tool.edit_feed_row(0, "rpm", "0"),
            Err("Spindle is 1 to 100,000 rpm.".to_owned())
        );
        assert_eq!(
            tool.edit_feed_row(0, "material", " "),
            Err("Name is 1 to 40 characters.".to_owned())
        );
        let edited = tool.edit_feed_row(0, "feed_mm_min", "1200").unwrap();
        assert_eq!(edited.feeds[0].feed.get(), 1_200.0);
        let mut drill = Tool::new_of(ToolKind::Drill, "d");
        drill.feeds.push(FeedRow::of_tool(&drill, "Aluminium"));
        assert_eq!(
            drill.edit_feed_row(0, "feed_mm_min", "1"),
            Err(String::new())
        );
        let stored = drill.feeds[0].to_json(ToolKind::Drill);
        assert!(stored.get("feed_mm_min").is_none());
        assert_eq!(
            FeedRow::of_json(&stored, &drill).as_ref(),
            Some(&drill.feeds[0])
        );
        assert_eq!(
            material_names([&tool, &drill]),
            vec!["Aluminium".to_owned(), "MDF".to_owned()]
        );
        assert_eq!(tool.new_row_name(Some("Plywood")), "Plywood");
        assert_eq!(tool.new_row_name(Some("mdf")), "Material 1");
    }
}
