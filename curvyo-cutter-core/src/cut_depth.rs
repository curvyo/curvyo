//! A Cut's Depth (`specs/0159-cutting-plotter` criterion 108, `adrs.md` PL35): Kiss cut at the
//! operation's Pressure or Cut through at its own Through pressure, stored in `op_options`.

use serde_json::{Map, Value};

use crate::numbers::PressurePct;

/// The `op_options` key of the Depth.
pub const KEY_DEPTH: &str = "depth";
/// The `op_options` key of the Through pressure.
pub const KEY_THROUGH_PRESSURE: &str = "through_pressure_pct";
/// How far Cut through lowers `CutcutGo`'s Tool down Z, in µm (criterion 108, Proposal).
pub const THROUGH_Z_UM: i64 = 500;

/// How deep a Cut goes (criterion 108).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Depth {
    /// Through the top layer only, at the operation's Pressure.
    #[default]
    Kiss,
    /// Through the backing too, at the Through pressure.
    Through,
}

impl Depth {
    /// Both, in the strip's order.
    pub const ALL: [Self; 2] = [Self::Kiss, Self::Through];

    /// The stored value.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Kiss => "kiss",
            Self::Through => "through",
        }
    }

    /// The depth a stored value names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.key() == key)
    }

    /// Its cell in the Depth strip.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Kiss => "Kiss cut",
            Self::Through => "Cut through",
        }
    }
}

/// A Cut's Depth with its Through pressure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CutDepth {
    /// The depth.
    pub depth: Depth,
    /// The pressure Cut through writes in place of Pressure.
    pub through: PressurePct,
}

impl Default for CutDepth {
    fn default() -> Self {
        Self {
            depth: Depth::Kiss,
            through: PressurePct::FULL,
        }
    }
}

impl CutDepth {
    /// The pressure written for an operation whose own Pressure is `pressure`.
    #[must_use]
    pub const fn pressure(self, pressure: PressurePct) -> PressurePct {
        match self.depth {
            Depth::Kiss => pressure,
            Depth::Through => self.through,
        }
    }

    /// The depth stored in `stored`: an absent key reads as its default, a damaged one too,
    /// counted (criterion 112).
    #[must_use]
    pub fn read(stored: &Map<String, Value>) -> (Self, usize) {
        let mut out = Self::default();
        let mut damaged = 0;
        if let Some(value) = stored.get(KEY_DEPTH) {
            match value.as_str().and_then(Depth::parse) {
                Some(depth) => out.depth = depth,
                None => damaged += 1,
            }
        }
        if let Some(value) = stored.get(KEY_THROUGH_PRESSURE) {
            match value.as_u64().and_then(PressurePct::new) {
                Some(through) => out.through = through,
                None => damaged += 1,
            }
        }
        (out, damaged)
    }

    /// Writes both keys into `map` (`adrs.md` S1).
    pub fn write_into(self, map: &mut Map<String, Value>) {
        map.insert(KEY_DEPTH.to_owned(), Value::from(self.depth.key()));
        map.insert(
            KEY_THROUGH_PRESSURE.to_owned(),
            Value::from(self.through.get()),
        );
    }

    /// The depth with `key` set to the typed `text`; `Ok(None)` when `key` is neither.
    ///
    /// # Errors
    /// "Through pressure is 1 to 100 %." for a pressure that does not read or is out of range;
    /// an empty message for an unknown depth.
    pub fn edit(self, key: &str, text: &str) -> Result<Option<Self>, String> {
        let text = text.trim();
        match key {
            KEY_DEPTH => Depth::parse(text)
                .map(|depth| Some(Self { depth, ..self }))
                .ok_or_else(String::new),
            KEY_THROUGH_PRESSURE => text
                .parse::<u64>()
                .ok()
                .and_then(PressurePct::new)
                .map(|through| Some(Self { through, ..self }))
                .ok_or_else(|| "Through pressure is 1 to 100 %.".to_owned()),
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c108_cut_through_writes_its_own_pressure() {
        let forty = PressurePct::new(40).unwrap();
        let depth = CutDepth::default();
        assert_eq!(depth.pressure(forty), forty, "Kiss cut");
        let through = depth
            .edit(KEY_DEPTH, "through")
            .unwrap()
            .unwrap()
            .edit(KEY_THROUGH_PRESSURE, "90")
            .unwrap()
            .unwrap();
        assert_eq!(through.pressure(forty).get(), 90);
        let mut map = Map::new();
        through.write_into(&mut map);
        assert_eq!(
            serde_json::to_string(&map).unwrap(),
            r#"{"depth":"through","through_pressure_pct":90}"#
        );
        assert_eq!(CutDepth::read(&map), (through, 0));
        assert_eq!(
            depth.edit(KEY_THROUGH_PRESSURE, "0"),
            Err("Through pressure is 1 to 100 %.".to_owned())
        );
        let stored: Map<String, Value> = serde_json::from_str(r#"{"depth":"deep"}"#).unwrap();
        assert_eq!(CutDepth::read(&stored), (depth, 1));
    }
}
