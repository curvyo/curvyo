//! The numbers of one CNC operation (`specs/0161-cnc-output` criteria 5, 36, 37, 41, 49, 52, 54,
//! `adrs.md` CN2, CN17): per kind its depth, tool, tabs and choices in `op_options`, the typed
//! feeds in `op_settings`, their ranges and how damage reads.

use serde_json::{Map, Value};

use crate::operation::{Direction, OpKind, Side};
use crate::tools::Tool;
use crate::units::{
    Depth, FeedMmMin, Peck, Rpm, SafeRange, StepOverPct, TabCount, TabHeight, TabWidth,
};

/// A new Profile's depth below the top of the material, mm (the MVP's 10 mm plywood, kept).
pub const DEFAULT_DEPTH_MM: f64 = 10.0;
/// A new Pocket's or Drill's depth, mm (criteria 36, 37).
pub const KIND_DEPTH_MM: f64 = 3.0;
/// A new Pocket's step-over, % of the tool diameter (criterion 36, Proposal).
pub const DEFAULT_STEP_OVER_PCT: f64 = 40.0;
/// A new Drill's peck, mm (criterion 37, Proposal).
pub const DEFAULT_PECK_MM: f64 = 1.0;
/// A new Profile's tab width, mm (criterion 49, Proposal).
pub const DEFAULT_TAB_WIDTH_MM: f64 = 5.0;
/// A new Profile's tab height, mm (criterion 49, Proposal).
pub const DEFAULT_TAB_HEIGHT_MM: f64 = 1.5;

/// The numbers of one operation as read. Fields another kind has keep their defaults and are
/// not stored.
#[derive(Debug, Clone, PartialEq)]
pub struct OperationSettings {
    /// The kind.
    pub kind: OpKind,
    /// A Profile's side.
    pub side: Side,
    /// The depth below the top of the material (Z 0, set at the machine).
    pub depth: Depth,
    /// The id of its tool in the page's list.
    pub tool: String,
    /// A Profile's or Pocket's direction.
    pub direction: Direction,
    /// A Pocket's step-over.
    pub step_over: StepOverPct,
    /// A Drill's peck; 0 is one plunge.
    pub peck: Peck,
    /// The typed cutting feed (Profile, Pocket); `None` follows the tool.
    pub feed: Option<FeedMmMin>,
    /// The typed plunge feed; `None` follows the tool.
    pub plunge: Option<FeedMmMin>,
    /// The typed spindle speed (`specs/hhhm-cnc-materials` criterion 16); `None` follows the
    /// source behind it.
    pub rpm: Option<Rpm>,
    /// This operation's own safe-range position (criterion 12); `None` follows the page's.
    pub safe_range: Option<SafeRange>,
    /// A Profile's automatic tabs per path (criterion 49).
    pub tab_count: TabCount,
    /// A Profile's tab width along the outline.
    pub tab_width: TabWidth,
    /// A Profile's tab height above the bottom, at most the depth.
    pub tab_height: TabHeight,
    /// Whether a Profile places no automatic tabs on inner shapes (`0139` criterion 3).
    pub tab_skip_inner: bool,
    /// A V-carve's "Go deeper than the bit": its Max depth may pass the bit's cutting length, up
    /// to the Z travel (criterion 134).
    pub go_deeper: bool,
}

/// `mm`, at most `max_mm`, as a depth; else the smallest depth.
fn depth_at_most(mm: f64, max_mm: f64) -> Depth {
    Depth::new(mm.min(max_mm))
        .or_else(|| Depth::new(Depth::MIN))
        // invariant: Depth::MIN lies within the range of Depth
        .unwrap_or_else(|| unreachable!())
}

/// A peck of `mm`, at most `depth`.
fn peck_at_most(mm: f64, depth: Depth) -> Peck {
    // invariant: 0 lies within the range of Peck, and so does every depth
    Peck::new(mm.min(depth.get()))
        .or_else(|| Peck::new(0.0))
        .unwrap_or_else(|| unreachable!())
}

/// A tab height of `mm`, at most `depth`.
fn height_at_most(mm: f64, depth: Depth) -> TabHeight {
    // invariant: every depth lies within the range of TabHeight
    TabHeight::new(mm.min(depth.get()))
        .or_else(|| TabHeight::new(TabHeight::MIN))
        .unwrap_or_else(|| unreachable!())
}

/// Whether `peck` is 0 or 0.1 mm up to `depth` (criterion 37).
fn peck_fits(peck: f64, depth: Depth) -> bool {
    peck.abs() < 1e-9 || (0.1 - 1e-9..=depth.get() + 1e-9).contains(&peck)
}

/// A depth limit as the field messages say it: "12.7", "60.0".
fn limit_text(mm: f64) -> String {
    format!("{mm:.1}")
}

/// The typed spindle speed `text`, `None` for an empty text (Reset).
fn typed_rpm(text: &str) -> Result<Option<Rpm>, &'static str> {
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

/// The typed safe-range position `text`, `None` for an empty text (Reset).
fn typed_safe_range(text: &str) -> Result<Option<SafeRange>, &'static str> {
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<u64>()
        .ok()
        .and_then(SafeRange::new)
        .map(Some)
        .ok_or("Safe range is 0 to 100 %.")
}

/// The first tool of `tools` that `kind` on `side` takes, else the first.
#[must_use]
pub fn first_tool_for(kind: OpKind, side: Side, tools: &[Tool]) -> Option<&Tool> {
    tools
        .iter()
        .find(|t| kind.takes_on(side, t.kind))
        .or_else(|| tools.first())
}

impl OperationSettings {
    /// A new operation of `kind` on a machine whose Z travel is `max_depth_mm`: Outside, 10 mm
    /// deep for a Profile, 3 mm for a Pocket or Drill and the Max depth of a V-carve (at most the
    /// Z travel), `tool`, Conventional, 40 %, a 1 mm peck, the tool's feeds, no tabs of 5 mm
    /// width and 1.5 mm height.
    #[must_use]
    pub fn new(kind: OpKind, tool: &Tool, max_depth_mm: f64) -> Self {
        let wanted = if kind == OpKind::Profile {
            DEFAULT_DEPTH_MM
        } else {
            KIND_DEPTH_MM
        };
        // A V-carve starts at the smaller of 3 mm and its bit's cutting length (criterion 133).
        let wanted = match (kind, tool.cutting_depth()) {
            (OpKind::VCarve, Some(cut)) => wanted.min(cut),
            _ => wanted,
        };
        let depth = depth_at_most(wanted, max_depth_mm);
        Self {
            kind,
            side: Side::Outside,
            depth,
            tool: tool.id.clone(),
            direction: Direction::Conventional,
            // invariant: the default lies within the range
            step_over: StepOverPct::new(DEFAULT_STEP_OVER_PCT).unwrap_or_else(|| unreachable!()),
            peck: peck_at_most(DEFAULT_PECK_MM, depth),
            feed: None,
            plunge: None,
            rpm: None,
            safe_range: None,
            tab_count: TabCount::default(),
            // invariant: the default lies within the range
            tab_width: TabWidth::new(DEFAULT_TAB_WIDTH_MM).unwrap_or_else(|| unreachable!()),
            tab_height: height_at_most(DEFAULT_TAB_HEIGHT_MM, depth),
            tab_skip_inner: false,
            go_deeper: false,
        }
    }

    /// The deepest value the depth field takes: the Z travel (`max_depth_mm`), and for a V-carve
    /// without "Go deeper than the bit" at most its V-bit's cutting length (criterion 133). The
    /// limit is a field range, never a read clamp: a stored value above it is kept.
    #[must_use]
    pub fn depth_limit(&self, tools: &[Tool], max_depth_mm: f64) -> f64 {
        if self.kind != OpKind::VCarve || self.go_deeper {
            return max_depth_mm;
        }
        tools
            .iter()
            .find(|t| t.id == self.tool)
            .and_then(Tool::cutting_depth)
            .map_or(max_depth_mm, |cut| cut.min(max_depth_mm))
    }

    /// Whether these numbers take a tool of `kind` (criteria 35, 48).
    #[must_use]
    pub const fn takes(&self, kind: crate::tools::ToolKind) -> bool {
        self.kind.takes_on(self.side, kind)
    }

    /// The numbers of an operation of `kind` that `options` and `settings` hold on a page of
    /// `tools` on a machine whose Z travel is `max_depth_mm`, with how many values were damaged:
    /// each reads as the default (an unknown tool or one the kind does not take as the first it
    /// takes, a depth beyond the Z travel as the default depth, a step-over out of range as 40 %,
    /// a peck beyond the depth as the default peck).
    #[must_use]
    pub fn read(
        kind: OpKind,
        options: &Map<String, Value>,
        settings: &Map<String, Value>,
        tools: &[Tool],
        max_depth_mm: f64,
    ) -> (Self, usize) {
        let side = options
            .get("side")
            .and_then(Value::as_str)
            .and_then(Side::parse)
            .filter(|_| kind == OpKind::Profile)
            .unwrap_or_default();
        let first = first_tool_for(kind, side, tools)
            .map_or_else(|| Tool::default_with_id(""), Clone::clone);
        let mut out = Self::new(kind, &first, max_depth_mm);
        let mut damaged = 0;
        let mut take = |map: &Map<String, Value>, key: &str, ok: &mut dyn FnMut(&Value) -> bool| {
            if let Some(v) = map.get(key)
                && !ok(v)
            {
                damaged += 1;
            }
        };
        take(options, "side", &mut |v| {
            v.as_str()
                .and_then(Side::parse)
                .map(|s| out.side = s)
                .is_some()
        });
        take(options, "direction", &mut |v| {
            v.as_str()
                .and_then(Direction::parse)
                .map(|d| out.direction = d)
                .is_some()
        });
        let depth_key = if kind == OpKind::VCarve {
            "max_depth_mm"
        } else {
            "depth_mm"
        };
        take(options, depth_key, &mut |v| {
            v.as_f64()
                .filter(|d| *d <= max_depth_mm + 1e-9)
                .and_then(Depth::new)
                .map(|d| out.depth = d)
                .is_some()
        });
        out.peck = peck_at_most(DEFAULT_PECK_MM, out.depth);
        let tab_damage = out.read_tabs(options);
        if kind == OpKind::VCarve {
            take(options, "go_deeper", &mut |v| {
                v.as_bool().map(|b| out.go_deeper = b).is_some()
            });
        }
        take(options, "step_over_pct", &mut |v| {
            v.as_f64()
                .and_then(StepOverPct::new)
                .map(|s| out.step_over = s)
                .is_some()
        });
        let depth = out.depth;
        take(options, "peck_mm", &mut |v| {
            v.as_f64()
                .filter(|p| peck_fits(*p, depth))
                .and_then(Peck::new)
                .map(|p| out.peck = p)
                .is_some()
        });
        // With no tool the kind takes (a V-carve on a page without a V-bit) the stored tool
        // reads as it is, undamaged: the page's check names what is missing.
        let any = tools.iter().any(|t| kind.takes_on(side, t.kind));
        take(options, "tool", &mut |v| {
            v.as_str()
                .filter(|id| {
                    tools
                        .iter()
                        .any(|t| t.id == *id && (kind.takes_on(side, t.kind) || !any))
                })
                .map(|id| id.clone_into(&mut out.tool))
                .is_some()
        });
        damaged += out.read_typed(settings);
        if kind == OpKind::Drill {
            out.feed = None;
        }
        (out, damaged + tab_damage)
    }

    /// Reads the typed feeds, spindle speed and safe-range position from `op_settings`; how many
    /// were damaged (each reads as not typed).
    fn read_typed(&mut self, settings: &Map<String, Value>) -> usize {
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
        take("safe_range_pct", &mut |v| {
            v.as_u64()
                .and_then(SafeRange::new)
                .map(|p| self.safe_range = Some(p))
                .is_some()
        });
        damaged
    }

    /// Reads a Profile's tabs from `options` after its depth; how many values were damaged (each
    /// reads as the default, a height above the depth too).
    fn read_tabs(&mut self, options: &Map<String, Value>) -> usize {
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

    /// The `op_options` map: Profile `{ side, depth_mm, tool, direction, tab_count,
    /// tab_width_mm, tab_height_mm, tab_skip_inner }`, Pocket `{ depth_mm, step_over_pct,
    /// direction, tool }`, Drill `{ depth_mm, peck_mm, tool }`, V-carve `{ max_depth_mm, tool }`
    /// (CN17).
    #[must_use]
    pub fn options(&self) -> Map<String, Value> {
        let mut map = Map::new();
        if self.kind == OpKind::Profile {
            map.insert("side".into(), Value::from(self.side.key()));
        }
        if self.kind == OpKind::VCarve {
            map.insert("max_depth_mm".into(), Value::from(self.depth.get()));
        } else {
            map.insert("depth_mm".into(), Value::from(self.depth.get()));
        }
        match self.kind {
            OpKind::Pocket => {
                map.insert("step_over_pct".into(), Value::from(self.step_over.get()));
            }
            OpKind::Drill => {
                map.insert("peck_mm".into(), Value::from(self.peck.get()));
            }
            OpKind::Profile => {
                map.insert("tab_count".into(), Value::from(self.tab_count.get()));
                map.insert("tab_width_mm".into(), Value::from(self.tab_width.get()));
                map.insert("tab_height_mm".into(), Value::from(self.tab_height.get()));
                map.insert("tab_skip_inner".into(), Value::from(self.tab_skip_inner));
            }
            OpKind::VCarve => {
                map.insert("go_deeper".into(), Value::from(self.go_deeper));
            }
        }
        map.insert("tool".into(), Value::from(self.tool.as_str()));
        if self.has("direction") {
            map.insert("direction".into(), Value::from(self.direction.key()));
        }
        map
    }

    /// The `op_settings` map: the typed feeds, the typed spindle speed and the operation's own
    /// safe-range position (a Drill has the plunge only of the feeds).
    #[must_use]
    pub fn settings(&self) -> Map<String, Value> {
        let mut map = Map::new();
        if let Some(f) = self.feed.filter(|_| self.kind != OpKind::Drill) {
            map.insert("feed_mm_min".into(), Value::from(f.get()));
        }
        if let Some(f) = self.plunge {
            map.insert("plunge_mm_min".into(), Value::from(f.get()));
        }
        if let Some(r) = self.rpm {
            map.insert("rpm".into(), Value::from(r.get()));
        }
        if let Some(p) = self.safe_range {
            map.insert("safe_range_pct".into(), Value::from(p.get()));
        }
        map
    }

    /// Whether the kind has the field `field`.
    fn has(&self, field: &str) -> bool {
        match field {
            "tool" | "plunge_mm_min" | "rpm" | "safe_range_pct" => true,
            "depth_mm" => self.kind != OpKind::VCarve,
            "max_depth_mm" | "go_deeper" => self.kind == OpKind::VCarve,
            "side" | "tab_count" | "tab_width_mm" | "tab_height_mm" | "tab_skip_inner" => {
                self.kind == OpKind::Profile
            }
            "direction" => !matches!(self.kind, OpKind::Drill | OpKind::VCarve),
            "feed_mm_min" => self.kind != OpKind::Drill,
            "step_over_pct" => self.kind == OpKind::Pocket,
            "peck_mm" => self.kind == OpKind::Drill,
            _ => false,
        }
    }

    /// The numbers with `field` (`side`, `direction`, `depth_mm`, `max_depth_mm`, `tool`,
    /// `step_over_pct`, `peck_mm`, `feed_mm_min`, `plunge_mm_min`, the tabs' `tab_count`,
    /// `tab_width_mm`, `tab_height_mm` and `tab_skip_inner`, those of the kind) set to `text` on
    /// a page of `tools` and a Z travel of `max_depth_mm`; an empty feed follows the tool again
    /// (Reset to tool); a Depth below the peck or the tab height takes them down with it; a Side
    /// that does not take the tool moves to the first tool it takes.
    ///
    /// # Errors
    /// The field message for a value that does not read or is out of its range; an empty
    /// message for an unknown field, a field of another kind, or a tool the kind does not take.
    pub fn edit(
        &self,
        field: &str,
        text: &str,
        tools: &[Tool],
        max_depth_mm: f64,
    ) -> Result<Self, String> {
        if !self.has(field) {
            return Err(String::new());
        }
        let text = text.trim().replace(',', "");
        let mut out = self.clone();
        let number = text.parse::<f64>().ok();
        let feed = |name: &str| -> Result<Option<FeedMmMin>, String> {
            if text.is_empty() {
                return Ok(None);
            }
            number
                .and_then(FeedMmMin::new)
                .map(Some)
                .ok_or_else(|| format!("{name} is 1 to 50,000 mm/min."))
        };
        match field {
            "side" => {
                out.side = Side::parse(&text).ok_or_else(String::new)?;
                let taken = tools.iter().any(|t| t.id == out.tool && out.takes(t.kind));
                if !taken && let Some(first) = tools.iter().find(|t| out.takes(t.kind)) {
                    out.tool.clone_from(&first.id);
                }
            }
            "direction" => out.direction = Direction::parse(&text).ok_or_else(String::new)?,
            "depth_mm" | "max_depth_mm" => {
                let name = if field == "depth_mm" {
                    "Depth"
                } else {
                    "Max depth"
                };
                // A V-carve stops at its bit's cutting length unless it may go deeper (criterion 133).
                let limit = self.depth_limit(tools, max_depth_mm);
                out.depth = number
                    .filter(|d| *d <= limit + 1e-9)
                    .and_then(Depth::new)
                    .ok_or_else(|| format!("{name} is 0.1 to {} mm.", limit_text(limit)))?;
                out.peck = peck_at_most(out.peck.get(), out.depth);
                out.tab_height = height_at_most(out.tab_height.get(), out.depth);
            }
            "tab_count" => {
                out.tab_count = text
                    .parse::<u64>()
                    .ok()
                    .and_then(TabCount::new)
                    .ok_or("Count is 0 to 20.")?;
            }
            "tab_width_mm" => {
                out.tab_width = number
                    .and_then(TabWidth::new)
                    .ok_or("Width is 1 to 50 mm.")?;
            }
            "tab_height_mm" => {
                out.tab_height = number
                    .filter(|h| *h <= self.depth.get() + 1e-9)
                    .and_then(TabHeight::new)
                    .ok_or_else(|| format!("Height is 0.1 to {:.1} mm.", self.depth.get()))?;
            }
            "go_deeper" => {
                out.go_deeper = match text.as_str() {
                    "true" | "on" => true,
                    "false" | "off" => false,
                    _ => return Err(String::new()),
                };
            }
            "tab_skip_inner" => {
                out.tab_skip_inner = match text.as_str() {
                    "true" | "on" => true,
                    "false" | "off" => false,
                    _ => return Err(String::new()),
                };
            }
            "step_over_pct" => {
                out.step_over = number
                    .and_then(StepOverPct::new)
                    .ok_or("Step-over is 10 to 90 %.")?;
            }
            "peck_mm" => {
                out.peck = number
                    .filter(|p| peck_fits(*p, self.depth))
                    .and_then(Peck::new)
                    .ok_or_else(|| format!("Peck is 0 or 0.1 to {:.1} mm.", self.depth.get()))?;
            }
            "tool" if tools.iter().any(|t| t.id == text && self.takes(t.kind)) => {
                out.tool.clone_from(&text);
            }
            "feed_mm_min" => out.feed = feed("Feed")?,
            "plunge_mm_min" => out.plunge = feed("Plunge")?,
            // An empty text follows the source behind again (Reset), as a feed does.
            "rpm" => out.rpm = typed_rpm(&text)?,
            "safe_range_pct" => out.safe_range = typed_safe_range(&text)?,
            _ => return Err(String::new()),
        }
        Ok(out)
    }

    /// The number of passes (Profile, Pocket: ceil(depth / step-down) of `tool`; V-carve at
    /// most ceil(Max depth / step-down)) or pecks (Drill: ceil(depth / peck), 1 for no peck),
    /// counted in whole micrometres so 1.1 / 0.1 is 11 (criteria 8, 38, 52).
    #[must_use]
    pub fn passes(&self, tool: &Tool) -> u32 {
        let d = self.depth.um();
        let s = match self.kind {
            OpKind::Drill if self.peck.um() == 0 => d,
            OpKind::Drill => self.peck.um(),
            _ => tool.step_down.um(),
        }
        .max(1);
        u32::try_from((d + s - 1) / s).unwrap_or(u32::MAX).max(1)
    }

    /// A Drill's peck depths in mm, each a whole number of micrometres: the peck, twice the
    /// peck, and so on, the last exactly at the depth (Depth 5, Peck 2: 2, 4, 5).
    #[must_use]
    pub fn peck_depths(&self) -> Vec<f64> {
        let d = self.depth.um();
        let p = self.peck.um();
        if p == 0 || p >= d {
            return vec![self.depth.get()];
        }
        #[allow(clippy::cast_precision_loss)] // invariant: a depth in µm is far below 2^52
        let mut out: Vec<f64> = (1..=d / p)
            .map(|k| k * p)
            .filter(|&z| z < d)
            .map(|z| z as f64 / 1_000.0)
            .collect();
        out.push(self.depth.get());
        out
    }
}

#[cfg(test)]
#[path = "operation_options_tests.rs"]
mod tests;
