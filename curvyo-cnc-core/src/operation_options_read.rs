//! Reading an operation's typed feeds, spindle speed, safe range, tabs from its stored settings
//! (`specs/0161-cnc-output` criteria 37, 38, 49).

use curvyo_library_core::{OPERATION_OUTPUT_KEY, OperationOutput};
use serde_json::{Map, Value};

use crate::operation_options::{DEFAULT_TAB_HEIGHT_MM, OperationSettings, height_at_most};
use crate::units::{FeedMmMin, Rpm, SafeRange, StepDown, TabCount, TabHeight, TabWidth};

/// The typed spindle speed `text`, `None` for an empty text (Reset).
pub(crate) fn typed_rpm(text: &str) -> Result<Option<Rpm>, &'static str> {
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<u64>()
        .ok()
        .and_then(Rpm::new)
        .filter(|r| r.get() >= 1)
        .map(Some)
        .ok_or("Spindle speed is 1 to 100,000 rpm.")
}

/// The typed step-down `text`, `None` for an empty text (Reset to tool, criterion 151).
pub(crate) fn typed_step_down(text: &str) -> Result<Option<StepDown>, &'static str> {
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<f64>()
        .ok()
        .and_then(StepDown::new)
        .map(Some)
        .ok_or("Step-down is 0.1 to 25 mm.")
}

/// The typed safe-range position `text`, `None` for an empty text (Reset).
pub(crate) fn typed_safe_range(text: &str) -> Result<Option<SafeRange>, &'static str> {
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<u64>()
        .ok()
        .and_then(SafeRange::new)
        .map(Some)
        .ok_or("Safe range is 0 to 100 %.")
}

impl OperationSettings {
    /// Reads the typed feeds, spindle speed and safe-range position from `op_settings`; how many
    /// were damaged (each reads as not typed).
    pub(crate) fn read_typed(&mut self, settings: &Map<String, Value>) -> usize {
        let mut damaged = 0;
        let mut take = |key: &str, ok: &mut dyn FnMut(&Value) -> bool| {
            if let Some(v) = settings.get(key)
                && !ok(v)
            {
                damaged += 1;
            }
        };
        take("feed_mm_min", &mut |v| {
            v.as_f64()
                .and_then(FeedMmMin::new)
                .map(|f| self.feed = Some(f))
                .is_some()
        });
        take("plunge_mm_min", &mut |v| {
            v.as_f64()
                .and_then(FeedMmMin::new)
                .map(|f| self.plunge = Some(f))
                .is_some()
        });
        take("rpm", &mut |v| {
            v.as_u64()
                .and_then(Rpm::new)
                .filter(|r| r.get() >= 1)
                .map(|r| self.rpm = Some(r))
                .is_some()
        });
        take("step_down_mm", &mut |v| {
            v.as_f64()
                .and_then(StepDown::new)
                .map(|s| self.step_down = Some(s))
                .is_some()
        });
        take("safe_range_pct", &mut |v| {
            v.as_u64()
                .and_then(SafeRange::new)
                .map(|p| self.safe_range = Some(p))
                .is_some()
        });
        take(OPERATION_OUTPUT_KEY, &mut |v| {
            OperationOutput::read(v)
                .map(|o| self.output = Some(o))
                .is_some()
        });
        damaged
    }

    /// Reads a Profile's tabs from `options` after its depth; how many values were damaged (each
    /// reads as the default, a height above the depth too).
    pub(crate) fn read_tabs(&mut self, options: &Map<String, Value>) -> usize {
        self.tab_height = height_at_most(DEFAULT_TAB_HEIGHT_MM, self.depth);
        let mut damaged = 0;
        let mut count = |key: &str, ok: bool| {
            damaged += usize::from(options.contains_key(key) && !ok);
        };
        let get = |key: &str| options.get(key);
        let n = get("tab_count")
            .and_then(Value::as_u64)
            .and_then(TabCount::new);
        count("tab_count", n.map(|n| self.tab_count = n).is_some());
        let w = get("tab_width_mm")
            .and_then(Value::as_f64)
            .and_then(TabWidth::new);
        count("tab_width_mm", w.map(|w| self.tab_width = w).is_some());
        let depth = self.depth.get();
        let h = get("tab_height_mm")
            .and_then(Value::as_f64)
            .filter(|h| *h <= depth + 1e-9)
            .and_then(TabHeight::new);
        count("tab_height_mm", h.map(|h| self.tab_height = h).is_some());
        let skip = get("tab_skip_inner").and_then(Value::as_bool);
        count(
            "tab_skip_inner",
            skip.map(|b| self.tab_skip_inner = b).is_some(),
        );
        damaged
    }
}
