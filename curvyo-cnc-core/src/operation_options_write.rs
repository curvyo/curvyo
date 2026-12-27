//! Writing an operation's numbers into its stored `op_options` and `op_settings` maps
//! (`specs/0161-cnc-output` criteria 37, 38, `adrs.md` CN17).

use curvyo_library_core::OPERATION_OUTPUT_KEY;
use serde_json::{Map, Value};

use crate::operation::OpKind;
use crate::operation_options::OperationSettings;

impl OperationSettings {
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
        if let Some(output) = self.output {
            map.insert(OPERATION_OUTPUT_KEY.to_owned(), output.to_value());
        }
        if let Some(s) = self.step_down.filter(|_| self.kind == OpKind::Pocket) {
            map.insert("step_down_mm".into(), Value::from(s.get()));
        }
        map
    }
}
