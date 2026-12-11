//! The numbers of one CNC operation (`specs/0161-cnc-output` criteria 5, 36, 37, 41, 49, 52, 54,
//! `adrs.md` CN2, CN17): per kind its depth, tool, tabs and choices in `op_options`, the typed
//! feeds in `op_settings`, their ranges and how damage reads.

use serde_json::{Map, Value};

use crate::flat_options::FlatOptions;
use crate::operation::{Direction, OpKind, Side};
use crate::operation_options_read::{typed_rpm, typed_safe_range, typed_step_down};
use crate::pocket_options::PocketOptions;
use crate::pocket_passes::{PassKind, PocketPass, pass_name};
use crate::pocket_units::PassUnit;
use crate::tools::Tool;
use crate::units::{
    Depth, FeedMmMin, Peck, Rpm, SafeRange, StepDown, StepOverPct, TabCount, TabHeight, TabWidth,
};

/// A new Profile's depth below the top of the material, mm (the MVP's 10 mm plywood, kept).
pub const DEFAULT_DEPTH_MM: f64 = 10.0;
/// A new Pocket's or Drill's depth, mm (criteria 36, 37).
pub const KIND_DEPTH_MM: f64 = 3.0;
/// A new Face's depth, mm (`bn46` criterion 8, Proposal).
pub const FACE_DEPTH_MM: f64 = 1.0;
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
    /// A Pocket's own options (`crate::pocket_options`).
    pub pocket: PocketOptions,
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
    /// The choices of Face, Bore, Chamfer and Dogbone slot (`crate::flat_options`).
    pub flat: FlatOptions,
    /// A Pocket's pass 1 name (criterion 151).
    pub pass_name: String,
    /// A Pocket's pass 1 kind (criterion 153).
    pub pass_kind: PassKind,
    /// A Pocket's typed step-down of pass 1; `None` follows the tool (criterion 151).
    pub step_down: Option<StepDown>,
    /// A Pocket's passes 2 to n (criterion 156); empty on a one-pass Pocket.
    pub passes: Vec<PocketPass>,
    /// The part of a pass these numbers run in a job (`crate::pocket_units`); `None` for an
    /// operation as stored.
    pub unit: Option<PassUnit>,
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
pub(crate) fn height_at_most(mm: f64, depth: Depth) -> TabHeight {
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
        let wanted = match kind {
            OpKind::Profile => DEFAULT_DEPTH_MM,
            OpKind::Face => FACE_DEPTH_MM,
            _ => KIND_DEPTH_MM,
        };
        // A V-carve starts at the smaller of 3 mm and its bit's cutting length (criterion 133).
        let wanted = match (kind, tool.cutting_depth()) {
            (OpKind::VCarve, Some(cut)) => wanted.min(cut),
            _ => wanted,
        };
        let depth = depth_at_most(wanted, max_depth_mm);
        let mut pocket = PocketOptions::default();
        pocket.step_over = StepOverPct::new(kind.step_over_default()).unwrap_or(pocket.step_over);
        let mut out = Self::start(kind, tool, depth, pocket);
        out.sync_chamfer(std::slice::from_ref(tool), true);
        out
    }

    fn start(kind: OpKind, tool: &Tool, depth: Depth, pocket: PocketOptions) -> Self {
        Self {
            kind,
            side: Side::Outside,
            depth,
            tool: tool.id.clone(),
            direction: Direction::Conventional,
            pocket,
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
            flat: FlatOptions::new(kind),
            pass_name: pass_name(0),
            pass_kind: PassKind::Clear,
            step_down: None,
            passes: Vec::new(),
            unit: None,
        }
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
            .filter(|s| match kind {
                OpKind::Profile => true,
                OpKind::Chamfer => *s != Side::OnLine,
                _ => false,
            })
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
                .filter(|s| {
                    kind == OpKind::Profile || (kind == OpKind::Chamfer && *s != Side::OnLine)
                })
                .map(|s| out.side = s)
                .is_some()
        });
        take(options, "direction", &mut |v| {
            v.as_str()
                .and_then(Direction::parse)
                .map(|d| out.direction = d)
                .is_some()
        });
        // A Chamfer has no depth of its own: it follows from its Width.
        let depth_key = match kind {
            OpKind::VCarve => "max_depth_mm",
            OpKind::Chamfer => "",
            _ => "depth_mm",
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
        let pocket_damage = match kind {
            OpKind::Pocket => out.pocket.read(options),
            _ => out.pocket.read_only(options, kind.pocket_keys()),
        } + out.flat.read(kind, options);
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
        damaged += out.read_width(options, tools);
        if kind == OpKind::Drill {
            out.feed = None;
        }
        if kind == OpKind::Pocket {
            damaged += out.read_passes(options, tools);
        } else {
            out.step_down = None;
        }
        (out, damaged + tab_damage + pocket_damage)
    }

    /// The `op_options` map: Profile `{ side, depth_mm, tool, direction, tab_count,
    /// tab_width_mm, tab_height_mm, tab_skip_inner }`, Pocket `{ depth_mm, step_over_pct,
    /// direction, tool }`, Drill `{ depth_mm, peck_mm, tool }`, V-carve `{ max_depth_mm, tool }`
    /// (CN17).
    #[must_use]
    pub fn options(&self) -> Map<String, Value> {
        let mut map = Map::new();
        if matches!(self.kind, OpKind::Profile | OpKind::Chamfer) {
            map.insert("side".into(), Value::from(self.side.key()));
        }
        match self.kind {
            OpKind::VCarve => {
                map.insert("max_depth_mm".into(), Value::from(self.depth.get()));
            }
            OpKind::Chamfer => {
                map.insert("width_mm".into(), Value::from(self.flat.width_mm.get()));
            }
            _ => {
                map.insert("depth_mm".into(), Value::from(self.depth.get()));
            }
        }
        match self.kind {
            OpKind::Pocket => {
                self.pocket.write(&mut map);
                self.write_passes(&mut map);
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
            OpKind::Face | OpKind::Bore | OpKind::Dogbone | OpKind::Chamfer => {
                self.pocket.write_only(&mut map, self.kind.pocket_keys());
                self.flat.write(self.kind, &mut map);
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
        if let Some(s) = self.step_down.filter(|_| self.kind == OpKind::Pocket) {
            map.insert("step_down_mm".into(), Value::from(s.get()));
        }
        map
    }

    /// Whether the kind has the field `field`.
    fn has(&self, field: &str) -> bool {
        match field {
            "tool" | "plunge_mm_min" | "rpm" | "safe_range_pct" => true,
            "depth_mm" => !matches!(self.kind, OpKind::VCarve | OpKind::Chamfer),
            "max_depth_mm" | "go_deeper" => self.kind == OpKind::VCarve,
            "side" => matches!(self.kind, OpKind::Profile | OpKind::Chamfer),
            "tab_count" | "tab_width_mm" | "tab_height_mm" | "tab_skip_inner" => {
                self.kind == OpKind::Profile
            }
            "direction" => !matches!(self.kind, OpKind::Drill | OpKind::VCarve | OpKind::Face),
            f if FlatOptions::has(self.kind, f) => true,
            f if PocketOptions::has(f) => self.kind.pocket_keys().contains(&f),
            "feed_mm_min" => self.kind != OpKind::Drill,
            "peck_mm" => self.kind == OpKind::Drill,
            "step_down_mm" => self.kind == OpKind::Pocket,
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
                out.side = Side::parse(&text)
                    .filter(|s| self.kind == OpKind::Profile || *s != Side::OnLine)
                    .ok_or_else(String::new)?;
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
                // A later pass never cuts deeper than the operation (criterion 151).
                let depth = out.depth;
                for p in out.passes.iter_mut().filter(|p| p.depth > depth) {
                    p.depth = depth;
                }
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
            "width_mm" => return self.edit_width(&text, tools),
            f if FlatOptions::has(self.kind, f) => {
                out.flat = self.flat.edit(self.kind, f, &text)?;
            }
            f if PocketOptions::has(f) => out.pocket = self.pocket.edit(f, &text)?,
            "peck_mm" => {
                out.peck = number
                    .filter(|p| peck_fits(*p, self.depth))
                    .and_then(Peck::new)
                    .ok_or_else(|| format!("Peck is 0 or 0.1 to {:.1} mm.", self.depth.get()))?;
            }
            "tool" if tools.iter().any(|t| t.id == text && self.takes(t.kind)) => {
                out.tool.clone_from(&text);
                out.sync_chamfer(tools, true);
            }
            "feed_mm_min" => out.feed = feed("Feed")?,
            "plunge_mm_min" => out.plunge = feed("Plunge")?,
            "step_down_mm" => out.step_down = typed_step_down(&text)?,
            // An empty text follows the source behind again (Reset), as a feed does.
            "rpm" => out.rpm = typed_rpm(&text)?,
            "safe_range_pct" => out.safe_range = typed_safe_range(&text)?,
            _ => return Err(String::new()),
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "operation_options_tests.rs"]
mod tests;
