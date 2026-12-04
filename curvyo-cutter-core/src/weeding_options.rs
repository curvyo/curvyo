//! The weeding settings of a Cut or Wavy operation (`specs/0159-cutting-plotter` criteria 104,
//! 112, `adrs.md` PL36) as `op_options` keys with their ranges, defaults and damage rules.

use serde_json::{Map, Value};

use crate::option_range::{Hundredths, OptionRange};

/// The `op_options` key of the Box switch.
pub const KEY_WEEDING_BOX: &str = "weeding_box";
/// The `op_options` key of the Margin.
pub const KEY_WEEDING_MARGIN: &str = "weeding_margin_mm";
/// The `op_options` key of the Weed lines switch.
pub const KEY_WEEDING_LINES: &str = "weeding_lines";
/// The `op_options` key of the Direction.
pub const KEY_WEEDING_DIRECTION: &str = "weeding_direction";
/// The `op_options` key of the Spacing.
pub const KEY_WEEDING_SPACING: &str = "weeding_spacing_mm";
/// The `op_options` key of the Gap.
pub const KEY_WEEDING_GAP: &str = "weeding_gap_mm";

/// The Margin: 0 to 50 mm, default 3 mm (criterion 104).
pub const WEEDING_MARGIN: OptionRange = OptionRange {
    key: KEY_WEEDING_MARGIN,
    word: "Margin",
    min: Hundredths::new(0),
    max: Hundredths::new(5_000),
    default: Hundredths::new(300),
};
/// The Spacing: 5 to 200 mm, default 25 mm (criterion 104).
pub const WEEDING_SPACING: OptionRange = OptionRange {
    key: KEY_WEEDING_SPACING,
    word: "Spacing",
    min: Hundredths::new(500),
    max: Hundredths::new(20_000),
    default: Hundredths::new(2_500),
};
/// The Gap: 0.5 to 10 mm, default 1 mm (criterion 104).
pub const WEEDING_GAP: OptionRange = OptionRange {
    key: KEY_WEEDING_GAP,
    word: "Gap",
    min: Hundredths::new(50),
    max: Hundredths::new(1_000),
    default: Hundredths::new(100),
};

const RANGES: [OptionRange; 3] = [WEEDING_MARGIN, WEEDING_SPACING, WEEDING_GAP];

/// Which way the weed lines run (criterion 104).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WeedDirection {
    /// Lines along the page's X axis.
    Horizontal,
    /// Lines along the page's Y axis.
    Vertical,
    /// Both.
    #[default]
    Both,
}

impl WeedDirection {
    /// Every direction, in the strip's order.
    pub const ALL: [Self; 3] = [Self::Horizontal, Self::Vertical, Self::Both];

    /// The stored value.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
            Self::Both => "both",
        }
    }

    /// The direction a stored value names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.key() == key)
    }

    /// Its cell in the Direction strip.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Horizontal => "Horizontal",
            Self::Vertical => "Vertical",
            Self::Both => "Both",
        }
    }

    /// Whether horizontal lines run.
    #[must_use]
    pub const fn horizontal(self) -> bool {
        matches!(self, Self::Horizontal | Self::Both)
    }

    /// Whether vertical lines run.
    #[must_use]
    pub const fn vertical(self) -> bool {
        matches!(self, Self::Vertical | Self::Both)
    }
}

/// The weeding settings of one operation (criterion 104).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Weeding {
    /// Whether each design gets a box.
    pub boxed: bool,
    /// How far the box lies outside the design.
    pub margin: Hundredths,
    /// Whether weed lines run inside the boxes.
    pub lines: bool,
    /// Which way they run.
    pub direction: WeedDirection,
    /// Their distance.
    pub spacing: Hundredths,
    /// How far they stay from a part and the box edge.
    pub gap: Hundredths,
}

impl Default for Weeding {
    fn default() -> Self {
        Self {
            boxed: false,
            margin: WEEDING_MARGIN.default,
            lines: false,
            direction: WeedDirection::Both,
            spacing: WEEDING_SPACING.default,
            gap: WEEDING_GAP.default,
        }
    }
}

/// The field message with whole numbers where they are ("Margin is 0 to 50 mm.", UX 26.1).
fn message(range: OptionRange) -> String {
    let n = |h: Hundredths| {
        let mm = h.mm();
        if mm.fract() == 0.0 {
            format!("{mm:.0}")
        } else {
            format!("{mm}")
        }
    };
    format!("{} is {} to {} mm.", range.word, n(range.min), n(range.max))
}

impl Weeding {
    /// Whether the operation makes any weeding path.
    #[must_use]
    pub const fn is_on(self) -> bool {
        self.boxed || self.lines
    }

    fn slot(&mut self, key: &str) -> Option<&mut Hundredths> {
        match key {
            KEY_WEEDING_MARGIN => Some(&mut self.margin),
            KEY_WEEDING_SPACING => Some(&mut self.spacing),
            KEY_WEEDING_GAP => Some(&mut self.gap),
            _ => None,
        }
    }

    /// The settings stored in `stored`: an absent key reads as its default; a damaged one too,
    /// counted (criterion 112).
    #[must_use]
    pub fn read(stored: &Map<String, Value>) -> (Self, usize) {
        let mut out = Self::default();
        let mut damaged = 0;
        for (key, flag) in [
            (KEY_WEEDING_BOX, &mut out.boxed),
            (KEY_WEEDING_LINES, &mut out.lines),
        ] {
            match stored.get(key).map(Value::as_bool) {
                None => {}
                Some(Some(on)) => *flag = on,
                Some(None) => damaged += 1,
            }
        }
        if let Some(value) = stored.get(KEY_WEEDING_DIRECTION) {
            match value.as_str().and_then(WeedDirection::parse) {
                Some(direction) => out.direction = direction,
                None => damaged += 1,
            }
        }
        for range in RANGES {
            let Some(value) = stored.get(range.key) else {
                continue;
            };
            match value
                .as_f64()
                .and_then(Hundredths::of_mm)
                .and_then(|n| range.check(n))
            {
                Some(n) => {
                    if let Some(slot) = out.slot(range.key) {
                        *slot = n;
                    }
                }
                None => damaged += 1,
            }
        }
        (out, damaged)
    }

    /// Writes every key into `map` (`adrs.md` S1).
    pub fn write_into(self, map: &mut Map<String, Value>) {
        map.insert(KEY_WEEDING_BOX.to_owned(), Value::from(self.boxed));
        map.insert(KEY_WEEDING_LINES.to_owned(), Value::from(self.lines));
        map.insert(
            KEY_WEEDING_DIRECTION.to_owned(),
            Value::from(self.direction.key()),
        );
        for range in RANGES {
            let mut copy = self;
            let n = copy.slot(range.key).map_or(range.default, |n| *n);
            map.insert(range.key.to_owned(), Value::from(n.mm()));
        }
    }

    /// The settings with `key` set to the typed `text`; `Ok(None)` when `key` is no weeding key.
    ///
    /// # Errors
    /// The field message of a value that does not read or is out of its range (UX 26.1); an
    /// empty message for an unknown switch or direction value.
    pub fn edit(self, key: &str, text: &str) -> Result<Option<Self>, String> {
        let text = text.trim();
        let switch = || match text {
            "true" | "on" => Ok(true),
            "false" | "off" => Ok(false),
            _ => Err(String::new()),
        };
        let mut out = self;
        match key {
            KEY_WEEDING_BOX => out.boxed = switch()?,
            KEY_WEEDING_LINES => out.lines = switch()?,
            KEY_WEEDING_DIRECTION => {
                out.direction = WeedDirection::parse(text).ok_or_else(String::new)?;
            }
            _ => {
                let Some(range) = RANGES.into_iter().find(|r| r.key == key) else {
                    return Ok(None);
                };
                let n = text
                    .parse::<f64>()
                    .ok()
                    .and_then(Hundredths::of_mm)
                    .and_then(|n| range.check(n))
                    .ok_or_else(|| message(range))?;
                if let Some(slot) = out.slot(key) {
                    *slot = n;
                }
            }
        }
        Ok(Some(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c112_the_settings_write_every_key_and_read_back() {
        let edited = Weeding::default()
            .edit(KEY_WEEDING_BOX, "true")
            .unwrap()
            .unwrap()
            .edit(KEY_WEEDING_DIRECTION, "vertical")
            .unwrap()
            .unwrap()
            .edit(KEY_WEEDING_SPACING, "10")
            .unwrap()
            .unwrap();
        let mut map = Map::new();
        edited.write_into(&mut map);
        assert_eq!(
            serde_json::to_string(&map).unwrap(),
            r#"{"weeding_box":true,"weeding_direction":"vertical","weeding_gap_mm":1.0,"weeding_lines":false,"weeding_margin_mm":3.0,"weeding_spacing_mm":10.0}"#
        );
        assert_eq!(Weeding::read(&map), (edited, 0));
        assert_eq!(Weeding::read(&Map::new()), (Weeding::default(), 0));
    }

    #[test]
    fn c112_damage_reads_as_the_default_with_a_count() {
        let stored: Map<String, Value> = serde_json::from_str(
            r#"{"weeding_spacing_mm":0,"weeding_direction":"diagonal","weeding_box":"yes"}"#,
        )
        .unwrap();
        assert_eq!(Weeding::read(&stored), (Weeding::default(), 3));
    }

    #[test]
    fn a_typed_value_outside_its_range_is_refused_with_the_range() {
        let w = Weeding::default();
        assert_eq!(
            w.edit(KEY_WEEDING_MARGIN, "51"),
            Err("Margin is 0 to 50 mm.".to_owned())
        );
        assert_eq!(
            w.edit(KEY_WEEDING_SPACING, "4"),
            Err("Spacing is 5 to 200 mm.".to_owned())
        );
        assert_eq!(
            w.edit(KEY_WEEDING_GAP, "0.4"),
            Err("Gap is 0.5 to 10 mm.".to_owned())
        );
        assert_eq!(w.edit("overcut_mm", "1"), Ok(None));
    }
}
