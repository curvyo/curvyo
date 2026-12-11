//! A Pocket's list of tool passes (`specs/0161-cnc-output` criteria 151, 153, 156 and 158,
//! `adrs.md` CN57): pass 1 is the operation's own numbers, passes 2 to n its stored `passes`
//! entries, each with every key of its kind.

use serde_json::{Map, Value};

use crate::operation::OpKind;
use crate::operation_options::OperationSettings;
use crate::operation_options_read::typed_step_down;
use crate::pocket_options::PocketOptions;
use crate::tools::{Tool, ToolKind};
use crate::units::{Depth, FeedMmMin, StepDown};

/// The longest pass name, in characters (UX 30.2).
pub const MAX_PASS_NAME_CHARS: usize = 40;

/// The most passes a Pocket holds, pass 1 included: its stored `passes` hold at most 15.
pub const MAX_PASSES: usize = 16;

/// The names new passes get, in order; then "Pass 4", "Pass 5" and so on (UX 30.2).
const PASS_NAMES: [&str; 3] = ["Rough", "Floor", "Edge"];

/// What a pass does (criterion 153).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PassKind {
    /// Clears the pocket's area with its Clearing (slices 13 and 14).
    #[default]
    Clear,
    /// A ball end mill rounds the wall-to-floor corner with its own radius.
    Edge,
}

impl PassKind {
    /// Its stored key.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Edge => "edge",
        }
    }

    /// The kind stored as `key`.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        [Self::Clear, Self::Edge]
            .into_iter()
            .find(|k| k.key() == key)
    }
}

/// One pass of a Pocket: its own tool and numbers (criterion 151).
#[derive(Debug, Clone, PartialEq)]
pub struct PocketPass {
    /// Its name, 1 to 40 characters.
    pub name: String,
    /// The id of its tool in the page's list.
    pub tool: String,
    /// What it does.
    pub kind: PassKind,
    /// How deep a Clear pass cuts, at most the operation's Depth; an Edge pass's depth is the
    /// ball's radius and is not stored (criterion 153): it holds the operation's Depth.
    pub depth: Depth,
    /// Its Offset, Clearing and the Clearing's numbers, Leave.
    pub pocket: PocketOptions,
    /// The typed step-down; `None` follows the tool.
    pub step_down: Option<StepDown>,
    /// The typed cutting feed; `None` follows the tool.
    pub feed: Option<FeedMmMin>,
    /// The typed plunge feed; `None` follows the tool.
    pub plunge: Option<FeedMmMin>,
}

/// The default name of the pass at `index` (0 is pass 1).
#[must_use]
pub fn pass_name(index: usize) -> String {
    PASS_NAMES
        .get(index)
        .map_or_else(|| format!("Pass {}", index + 1), |n| (*n).to_owned())
}

/// `text` trimmed as a pass name, `None` when empty or longer than 40 characters.
fn name_of(text: &str) -> Option<String> {
    let name = text.trim();
    (!name.is_empty() && name.chars().count() <= MAX_PASS_NAME_CHARS).then(|| name.to_owned())
}

/// A typed feed: `null` follows the tool.
fn feed_value(feed: Option<FeedMmMin>) -> Value {
    feed.map_or(Value::Null, |f| Value::from(f.get()))
}

impl PocketPass {
    /// The stored entry: every key of its kind (an Edge pass without `depth_mm`, CN57).
    #[must_use]
    pub fn entry(&self) -> Value {
        let mut map = Map::new();
        map.insert("name".into(), Value::from(self.name.as_str()));
        map.insert("tool".into(), Value::from(self.tool.as_str()));
        map.insert("kind".into(), Value::from(self.kind.key()));
        if self.kind == PassKind::Clear {
            map.insert("depth_mm".into(), Value::from(self.depth.get()));
        }
        self.pocket.write(&mut map);
        map.insert(
            "step_down_mm".into(),
            self.step_down.map_or(Value::Null, |s| Value::from(s.get())),
        );
        map.insert("feed_mm_min".into(), feed_value(self.feed));
        map.insert("plunge_mm_min".into(), feed_value(self.plunge));
        Value::Object(map)
    }

    /// The pass the stored `entry` holds over `base` (the pass it would copy), with how many
    /// values were damaged: each reads as `base`'s. A tool not on the page, or one a Clear pass
    /// does not take, reads as `base`'s; an Edge pass keeps any tool of the page (criterion
    /// 158). A depth beyond `max_depth` reads as it; a stray `depth_mm` on an Edge pass is
    /// ignored.
    #[must_use]
    pub fn read(entry: &Value, base: &Self, tools: &[Tool], max_depth: Depth) -> (Self, usize) {
        let mut out = base.clone();
        let Some(map) = entry.as_object() else {
            return (out, 1);
        };
        let mut damaged = 0;
        let mut take = |key: &str, ok: &mut dyn FnMut(&Value) -> bool| {
            if let Some(v) = map.get(key)
                && !ok(v)
            {
                damaged += 1;
            }
        };
        take("name", &mut |v| {
            v.as_str().and_then(name_of).map(|n| out.name = n).is_some()
        });
        take("kind", &mut |v| {
            v.as_str()
                .and_then(PassKind::parse)
                .map(|k| out.kind = k)
                .is_some()
        });
        let kind = out.kind;
        take("tool", &mut |v| {
            v.as_str()
                .filter(|id| {
                    tools.iter().any(|t| {
                        t.id == *id && (kind == PassKind::Edge || OpKind::Pocket.takes(t.kind))
                    })
                })
                .map(|id| id.clone_into(&mut out.tool))
                .is_some()
        });
        if kind == PassKind::Edge {
            out.depth = max_depth;
        } else {
            take("depth_mm", &mut |v| {
                v.as_f64()
                    .and_then(Depth::new)
                    .map(|d| out.depth = if d > max_depth { max_depth } else { d })
                    .is_some()
            });
        }
        let typed_damage = out.read_typed(map);
        let pocket_damage = out.pocket.read(map);
        (out, damaged + typed_damage + pocket_damage)
    }

    /// Reads the typed step-down and feeds of the stored entry `map` (`null` follows the tool);
    /// how many were damaged (each keeps its value).
    fn read_typed(&mut self, map: &Map<String, Value>) -> usize {
        let mut damaged = 0;
        let mut take = |key: &str, ok: &dyn Fn(f64) -> bool| -> Option<Option<f64>> {
            let v = map.get(key)?;
            if v.is_null() {
                return Some(None);
            }
            let n = v.as_f64().filter(|n| ok(*n));
            damaged += usize::from(n.is_none());
            n.map(Some)
        };
        if let Some(v) = take("step_down_mm", &|n| StepDown::new(n).is_some()) {
            self.step_down = v.and_then(StepDown::new);
        }
        if let Some(v) = take("feed_mm_min", &|n| FeedMmMin::new(n).is_some()) {
            self.feed = v.and_then(FeedMmMin::new);
        }
        if let Some(v) = take("plunge_mm_min", &|n| FeedMmMin::new(n).is_some()) {
            self.plunge = v.and_then(FeedMmMin::new);
        }
        damaged
    }

    /// The pass with `field` (`name`, `tool`, `kind`, `depth_mm`, `step_down_mm`,
    /// `feed_mm_min`, `plunge_mm_min`, `reset_to_tool` or a Pocket option) set to `text` (trimmed, thousands
    /// commas dropped) on a page of `tools`, its Depth at most `max_depth`; an empty step-down
    /// or feed follows the tool again. An Edge pass takes only ball end mills, a Clear pass the
    /// tools a Pocket takes; switched to Edge, a pass whose tool is no ball end mill takes the
    /// page's first one, if there is one (permit over refuse, Proposal).
    ///
    /// # Errors
    /// The field message for a value out of its range; an empty message for an unknown field or
    /// a tool the kind does not take.
    pub fn edit(
        &self,
        field: &str,
        text: &str,
        tools: &[Tool],
        max_depth: Depth,
    ) -> Result<Self, String> {
        let mut out = self.clone();
        let text = text.trim().replace(',', "");
        let number = text.parse::<f64>().ok();
        let typed = |name: &str| -> Result<Option<FeedMmMin>, String> {
            if text.is_empty() {
                return Ok(None);
            }
            number
                .and_then(FeedMmMin::new)
                .map(Some)
                .ok_or_else(|| format!("{name} is 1 to 50,000 mm/min."))
        };
        match field {
            "name" => out.name = name_of(&text).ok_or("Name is 1 to 40 characters.")?,
            "kind" => out.set_kind(&text, tools)?,
            "tool" => {
                let takes = |t: &&Tool| match self.kind {
                    PassKind::Edge => t.kind == ToolKind::Ball,
                    PassKind::Clear => OpKind::Pocket.takes(t.kind),
                };
                let tool = tools.iter().filter(takes).find(|t| t.id == text);
                out.tool.clone_from(&tool.ok_or_else(String::new)?.id);
            }
            "depth_mm" => {
                out.depth = number
                    .and_then(Depth::new)
                    .filter(|d| *d <= max_depth)
                    .ok_or_else(|| format!("Depth is 0.1 to {:.1} mm.", max_depth.get()))?;
            }
            "step_down_mm" => out.step_down = typed_step_down(&text)?,
            // Reset to tool (N5): the step-down and both feeds follow the tool again.
            "reset_to_tool" => {
                out.step_down = None;
                out.feed = None;
                out.plunge = None;
            }
            "feed_mm_min" => out.feed = typed("Feed")?,
            "plunge_mm_min" => out.plunge = typed("Plunge")?,
            f if PocketOptions::has(f) => out.pocket = self.pocket.edit(f, &text)?,
            _ => return Err(String::new()),
        }
        Ok(out)
    }

    /// Sets the kind stored as `key`; switched to Edge, a tool that is no ball end mill becomes
    /// the page's first ball end mill, if there is one (permit over refuse, Proposal).
    fn set_kind(&mut self, key: &str, tools: &[Tool]) -> Result<(), String> {
        self.kind = PassKind::parse(key).ok_or_else(String::new)?;
        let ball = tools
            .iter()
            .any(|t| t.id == self.tool && t.kind == ToolKind::Ball);
        if self.kind == PassKind::Edge
            && !ball
            && let Some(first) = tools.iter().find(|t| t.kind == ToolKind::Ball)
        {
            self.tool.clone_from(&first.id);
        }
        Ok(())
    }

    /// The radius an Edge pass rounds with: its tool's, when that is a ball end mill on the
    /// page (criterion 153).
    #[must_use]
    pub fn edge_radius(&self, tools: &[Tool]) -> Option<f64> {
        tools
            .iter()
            .find(|t| t.id == self.tool && t.kind == ToolKind::Ball)
            .map(Tool::radius_mm)
    }
}

impl OperationSettings {
    /// Pass 1: the operation's own numbers, its name and kind.
    #[must_use]
    pub fn first_pass(&self) -> PocketPass {
        PocketPass {
            name: self.pass_name.clone(),
            tool: self.tool.clone(),
            kind: self.pass_kind,
            depth: self.depth,
            pocket: self.pocket,
            step_down: self.step_down,
            feed: self.feed,
            plunge: self.plunge,
        }
    }

    /// Every pass in run order, pass 1 first (criterion 151).
    #[must_use]
    pub fn pass_list(&self) -> Vec<PocketPass> {
        let mut out = Vec::with_capacity(self.passes.len() + 1);
        out.push(self.first_pass());
        out.extend(self.passes.iter().cloned());
        out
    }

    /// The numbers with the pass list `list` (pass 1 into the operation's own numbers, which
    /// keep the operation's Depth); every later Clear pass at most that Depth.
    #[must_use]
    pub fn with_pass_list(&self, list: Vec<PocketPass>) -> Self {
        let mut out = self.clone();
        let mut list = list.into_iter();
        if let Some(first) = list.next() {
            out.pass_name = first.name;
            out.tool = first.tool;
            out.pass_kind = first.kind;
            out.pocket = first.pocket;
            out.step_down = first.step_down;
            out.feed = first.feed;
            out.plunge = first.plunge;
        }
        let depth = out.depth;
        out.passes = list
            .map(|mut p| {
                // An Edge radius pass's depth is no number of its own (criterion 153).
                if p.depth > depth || p.kind == PassKind::Edge {
                    p.depth = depth;
                }
                p
            })
            .collect();
        out
    }

    /// The `passes` value: passes 2 to n, `[]` on a one-pass Pocket (CN57).
    #[must_use]
    pub fn passes_value(&self) -> Value {
        Value::Array(self.passes.iter().map(PocketPass::entry).collect())
    }

    /// Reads a Pocket's pass 1 name and kind and its `passes` from `options` on a page of
    /// `tools`; how many values were damaged (a missing key reads as one pass, CN57; entries past
    /// [`MAX_PASSES`] are dropped and count as one).
    pub(crate) fn read_passes(&mut self, options: &Map<String, Value>, tools: &[Tool]) -> usize {
        let mut damaged = 0;
        if let Some(v) = options.get("pass_name") {
            match v.as_str().and_then(name_of) {
                Some(n) => self.pass_name = n,
                None => damaged += 1,
            }
        }
        if let Some(v) = options.get("pass_kind") {
            match v.as_str().and_then(PassKind::parse) {
                Some(k) => self.pass_kind = k,
                None => damaged += 1,
            }
        }
        let Some(stored) = options.get("passes") else {
            return damaged;
        };
        let Some(entries) = stored.as_array() else {
            return damaged + 1;
        };
        let mut base = self.first_pass();
        let mut passes = Vec::with_capacity(entries.len().min(MAX_PASSES - 1));
        for (i, entry) in entries.iter().take(MAX_PASSES - 1).enumerate() {
            base.name = pass_name(i + 1);
            let (pass, bad) = PocketPass::read(entry, &base, tools, self.depth);
            damaged += bad;
            base.clone_from(&pass);
            passes.push(pass);
        }
        self.passes = passes;
        damaged + usize::from(entries.len() >= MAX_PASSES)
    }

    /// Writes a Pocket's pass 1 name and kind and its `passes` into `map` (always, CN56).
    pub(crate) fn write_passes(&self, map: &mut Map<String, Value>) {
        map.insert("pass_name".into(), Value::from(self.pass_name.as_str()));
        map.insert("pass_kind".into(), Value::from(self.pass_kind.key()));
        map.insert("passes".into(), self.passes_value());
    }

    /// The numbers with a copy of the last pass added, named by its place (criterion 151,
    /// "Add pass"); unchanged at [`MAX_PASSES`] passes.
    #[must_use]
    pub fn add_pass(&self) -> Self {
        let mut list = self.pass_list();
        if list.len() >= MAX_PASSES {
            return self.clone();
        }
        // invariant: the list holds pass 1
        let mut copy = list[list.len() - 1].clone();
        copy.name = pass_name(list.len());
        list.push(copy);
        self.with_pass_list(list)
    }

    /// The numbers without pass `index`; `None` for the last pass left or an index past the
    /// end ("Delete pass").
    #[must_use]
    pub fn delete_pass(&self, index: usize) -> Option<Self> {
        let mut list = self.pass_list();
        if list.len() < 2 || index >= list.len() {
            return None;
        }
        list.remove(index);
        Some(self.with_pass_list(list))
    }

    /// The numbers with pass `index` moved to `to`; `None` for an index past the end or no move
    /// ("Move pass", UX N64). A pass that moves to the top runs at the operation's Depth.
    #[must_use]
    pub fn move_pass(&self, index: usize, to: usize) -> Option<Self> {
        let mut list = self.pass_list();
        if index >= list.len() || to >= list.len() || index == to {
            return None;
        }
        let pass = list.remove(index);
        list.insert(to, pass);
        Some(self.with_pass_list(list))
    }

    /// The numbers with `field` of pass `index` set to `text` on a page of `tools` (pass 1's
    /// Depth is the operation's, at most `max_depth_mm`; a later pass's at most the
    /// operation's Depth).
    ///
    /// # Errors
    /// The field message for a value out of its range; an empty message for an unknown field,
    /// a pass past the end or a tool the pass does not take.
    pub fn edit_pass(
        &self,
        index: usize,
        field: &str,
        text: &str,
        tools: &[Tool],
        max_depth_mm: f64,
    ) -> Result<Self, String> {
        if index == 0 && field == "depth_mm" {
            return self.edit(field, text, tools, max_depth_mm);
        }
        let mut list = self.pass_list();
        let pass = list.get(index).ok_or_else(String::new)?;
        list[index] = pass.edit(field, text, tools, self.depth)?;
        Ok(self.with_pass_list(list))
    }

    /// How many different tools the passes use.
    #[must_use]
    pub fn pass_tools(&self) -> usize {
        let mut ids: Vec<&str> = Vec::new();
        for p in
            std::iter::once(self.tool.as_str()).chain(self.passes.iter().map(|p| p.tool.as_str()))
        {
            if !ids.contains(&p) {
                ids.push(p);
            }
        }
        ids.len()
    }
}

#[cfg(test)]
#[path = "pocket_passes_tests.rs"]
mod tests;
