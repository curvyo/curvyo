//! A Pocket's own options (`specs/0161-cnc-output` criteria 36, 136 to 139, 145, 147 and 150,
//! `adrs.md` CN49, CN56): their defaults, their keys in `op_options` and the ranges a field edit
//! checks.

use serde_json::{Map, Value};

use crate::clearing::{ClearPlan, Clearing, Pattern};
use crate::operation::OpKind;
use crate::units::{EngagementPct, LeaveMm, PocketOffset, SpacingPct, StepOverPct, ToolDiameter};

/// A new Pocket's step-over, % of the tool diameter (criterion 36, Proposal).
pub const DEFAULT_STEP_OVER_PCT: f64 = 40.0;
/// A new Pocket's Adaptive engagement, % of the tool diameter (criterion 137, Proposal).
pub const DEFAULT_ENGAGEMENT_PCT: f64 = 15.0;
/// A new Pocket's Plunge spacing, % of the tool diameter (criterion 138).
pub const DEFAULT_SPACING_PCT: f64 = 90.0;

/// The keys of a Pocket's own options, in the order the edits list them.
const KEYS: [&str; 8] = [
    "step_over_pct",
    "clearing",
    "engagement_percent",
    "spacing_percent",
    "pattern",
    "leave_mm",
    "finish",
    "offset_mm",
];

/// The options only a Pocket has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PocketOptions {
    /// The step-over between rings.
    pub step_over: StepOverPct,
    /// How it clears (criterion 136).
    pub clearing: Clearing,
    /// An Adaptive's engagement (criterion 137).
    pub engagement: EngagementPct,
    /// A Plunge's grid spacing (criterion 138).
    pub spacing: SpacingPct,
    /// A Plunge's layout.
    pub pattern: Pattern,
    /// What is left on the walls and floor, or a Plunge's holes' distance from the walls.
    pub leave: LeaveMm,
    /// Whether a Plunge finishes what its holes leave (criterion 139).
    pub finish: bool,
    /// The signed offset of the area (criterion 147).
    pub offset: PocketOffset,
}

impl Default for PocketOptions {
    fn default() -> Self {
        // invariant: each default lies within its range
        Self {
            step_over: StepOverPct::new(DEFAULT_STEP_OVER_PCT).unwrap_or_else(|| unreachable!()),
            clearing: Clearing::Rings,
            engagement: EngagementPct::new(DEFAULT_ENGAGEMENT_PCT)
                .unwrap_or_else(|| unreachable!()),
            spacing: SpacingPct::new(DEFAULT_SPACING_PCT).unwrap_or_else(|| unreachable!()),
            pattern: Pattern::Grid,
            leave: LeaveMm::new(0.0).unwrap_or_else(|| unreachable!()),
            finish: true,
            offset: PocketOffset::new(0.0).unwrap_or_else(|| unreachable!()),
        }
    }
}

/// `text` as a switch: `true` or `on`, `false` or `off`.
fn switch(text: &str) -> Option<bool> {
    match text {
        "true" | "on" => Some(true),
        "false" | "off" => Some(false),
        _ => None,
    }
}

impl OpKind {
    /// The keys of [`PocketOptions`] the kind has: all of a Pocket's, the step-over of Face and
    /// Dogbone slot, the step-over and Leave of Bore.
    #[must_use]
    pub(crate) fn pocket_keys(self) -> &'static [&'static str] {
        match self {
            OpKind::Pocket => &KEYS,
            OpKind::Face | OpKind::Dogbone => &KEYS[..1],
            OpKind::Bore => &["step_over_pct", "leave_mm"],
            _ => &[],
        }
    }
}

impl PocketOptions {
    /// Reads only `keys` from `options`; how many were damaged.
    pub(crate) fn read_only(&mut self, options: &Map<String, Value>, keys: &[&str]) -> usize {
        keys.iter()
            .filter(|key| options.get(**key).is_some_and(|v| !self.set(key, v)))
            .count()
    }

    /// Writes only `keys` into `map`.
    pub(crate) fn write_only(self, map: &mut Map<String, Value>, keys: &[&str]) {
        let mut all = Map::new();
        self.write(&mut all);
        for key in keys {
            if let Some(v) = all.remove(*key) {
                map.insert((*key).into(), v);
            }
        }
    }

    /// Whether `field` is a Pocket's own field.
    pub(crate) fn has(field: &str) -> bool {
        KEYS.contains(&field)
    }

    /// Sets `key` from the stored `value`; `false` when it does not read.
    fn set(&mut self, key: &str, value: &Value) -> bool {
        let number = value.as_f64();
        match key {
            "step_over_pct" => number
                .and_then(StepOverPct::new)
                .map(|v| self.step_over = v),
            "clearing" => value
                .as_str()
                .and_then(Clearing::parse)
                .map(|v| self.clearing = v),
            "engagement_percent" => number
                .and_then(EngagementPct::new)
                .map(|v| self.engagement = v),
            "spacing_percent" => number.and_then(SpacingPct::new).map(|v| self.spacing = v),
            "pattern" => value
                .as_str()
                .and_then(Pattern::parse)
                .map(|v| self.pattern = v),
            "leave_mm" => number.and_then(LeaveMm::new).map(|v| self.leave = v),
            "finish" => value.as_bool().map(|v| self.finish = v),
            "offset_mm" => number.and_then(PocketOffset::new).map(|v| self.offset = v),
            _ => None,
        }
        .is_some()
    }

    /// Reads the options `options` holds over the defaults; how many were damaged (each reads
    /// as its default, CN56). A missing key reads as its default and is no damage.
    pub(crate) fn read(&mut self, options: &Map<String, Value>) -> usize {
        KEYS.iter()
            .filter(|key| options.get(**key).is_some_and(|v| !self.set(key, v)))
            .count()
    }

    /// Writes every option into `map`, each with its value or default (CN56); the Operations
    /// view's numbers of a Pocket are the same keys.
    pub fn write(self, map: &mut Map<String, Value>) {
        let mut put = |key: &str, value: Value| {
            map.insert(key.into(), value);
        };
        put("step_over_pct", Value::from(self.step_over.get()));
        put("clearing", Value::from(self.clearing.key()));
        put("engagement_percent", Value::from(self.engagement.get()));
        put("spacing_percent", Value::from(self.spacing.get()));
        put("pattern", Value::from(self.pattern.key()));
        put("leave_mm", Value::from(self.leave.get()));
        put("finish", Value::from(self.finish));
        put("offset_mm", Value::from(self.offset.get()));
    }

    /// The options with `field` set to `text` (already trimmed, thousands commas dropped).
    ///
    /// # Errors
    /// The field message for a value out of its range; an empty message for another field or
    /// a pick that does not read.
    pub(crate) fn edit(self, field: &str, text: &str) -> Result<Self, String> {
        let mut out = self;
        // A true minus reads as a hyphen (UX 29.1).
        let number = text.replace('\u{2212}', "-").parse::<f64>().ok();
        let message = match field {
            "step_over_pct" => "Step-over is 10 to 90 %.",
            "engagement_percent" => "Engagement is 5 to 50 %.",
            "spacing_percent" => "Spacing is 50 to 100 %.",
            "leave_mm" => "Leave is 0 to 1.0 mm.",
            "offset_mm" => "Offset is \u{2212}50 to 50 mm.",
            _ => "",
        };
        let value = match field {
            "clearing" | "pattern" => Value::from(text),
            "finish" => switch(text).map_or(Value::Null, Value::from),
            _ => number.map_or(Value::Null, Value::from),
        };
        if Self::has(field) && out.set(field, &value) {
            Ok(out)
        } else {
            Err(message.to_owned())
        }
    }

    /// The numbers a clearing of these options runs with a tool of `diameter`, in `climb` or
    /// conventional direction.
    #[must_use]
    pub fn plan(&self, diameter: ToolDiameter, climb: bool) -> ClearPlan {
        ClearPlan {
            clearing: self.clearing,
            radius: diameter.get() / 2.0,
            step: self.step_over.of(diameter),
            offset: self.offset.get(),
            leave: self.leave.get(),
            engagement: self.engagement.get() / 100.0,
            spacing: self.spacing.of(diameter),
            pattern: self.pattern,
            finish: self.finish,
            climb,
        }
    }

    /// The depth a Pocket of `depth` mm clears to: Rings and Adaptive leave Leave on the floor
    /// (criterion 137), a Plunge goes to the depth (criterion 138); never above 0.1 mm.
    #[must_use]
    pub fn floor_mm(&self, depth: f64) -> f64 {
        if self.clearing == Clearing::Plunge {
            depth
        } else {
            (depth - self.leave.get()).max(depth.min(0.1))
        }
    }
}
