//! What `Session` shows for the Select tool's marquee and lasso
//! (`specs/0014-advanced-selection/`, `specs/s4h2-select-lasso-area/`): the box or lasso area
//! overlay, the legend text near the pointer, the cursor and the sentence after a lasso. A pure read of the tool's live gesture
//! and the cached modifiers, so a key change reaches all three in the same
//! frame with the pointer at rest (criterion 14).

use curvyo_document_core::NodeId;
use curvyo_render_core::MarqueeOverlay;
use curvyo_ui_core::{
    GestureKind, GestureShape, LiveGesture, MarqueeMode, PressTarget, SelectionCombine,
    objects_lasso_legend_text,
};

use super::shapes::LiveReadout;
use super::{Session, Tool};

impl Session {
    /// The gesture in flight with the live pointer and the cached modifiers.
    fn live_gesture(&self) -> Option<LiveGesture> {
        if self.tool != Tool::Select {
            return None;
        }
        self.select.live_gesture(self.pointer_position?, self.held)
    }

    /// The marquee box or lasso line to draw this frame, once the drag has
    /// left its 3 px dead zone; in the Node tool the node marquee's box
    /// (`specs/0053-node-marquee-selection/` criterion 2).
    pub(super) fn marquee_overlay(&self) -> Option<MarqueeOverlay> {
        if self.tool == Tool::Node {
            return self.node_marquee_overlay();
        }
        Some(match self.live_gesture()?.shape {
            GestureShape::Box { from, to, mode } => MarqueeOverlay::Box {
                from,
                to,
                contain: mode == MarqueeMode::Contain,
            },
            GestureShape::Area(line) => MarqueeOverlay::AreaLasso {
                line,
                envelope: self
                    .select
                    .lasso_envelope()
                    .map(|envelope| envelope.rings().to_vec())
                    .unwrap_or_default(),
                contain: false,
            },
        })
    }

    /// The modifier-state legend of a marquee or lasso past its dead zone: mode and combine,
    /// "Touch · Replace", "Contain · −Remove"; for the lasso the count and combine,
    /// "5 objects · +Add", at the pointer.
    pub(super) fn gesture_readout(&self) -> Option<LiveReadout> {
        let live = self.live_gesture()?;
        let text = match live.shape {
            GestureShape::Box { mode, .. } => {
                let mode = match mode {
                    MarqueeMode::Touch => "Touch",
                    MarqueeMode::Contain => "Contain",
                };
                let combine = match live.combine {
                    SelectionCombine::Replace => "Replace",
                    SelectionCombine::Add => "+Add",
                    SelectionCombine::Remove => "\u{2212}Remove",
                };
                format!("{mode} \u{b7} {combine}")
            }
            GestureShape::Area(_) => {
                objects_lasso_legend_text(self.select.lasso_inside().len(), live.combine)
            }
        };
        Some(LiveReadout {
            text,
            anchor: self.pointer_position?,
        })
    }

    /// The objects of the context the selection holds, as the lasso counts them: a group is one.
    pub(super) fn selected_unit_ids(&self) -> Vec<NodeId> {
        self.units()
            .selected(self.selection.ids())
            .into_iter()
            .map(|unit| unit.id)
            .collect()
    }

    /// The sentence a lasso release says (`specs/s4h2-select-lasso-area/` criterion 6), once,
    /// empty when there is none: `before` and `after` are the selected units around the release.
    pub fn take_lasso_announcement(&mut self) -> String {
        self.lasso_announcement.take().unwrap_or_default()
    }
    /// The cursor of a selection gesture, or `None` when the ordinary cursor
    /// rules apply: the crosshair from the press of a marquee, the lasso
    /// glyph from the press of a lasso and, with no button down, while Alt is
    /// held (the next press arms one). The kind is locked at the press, so
    /// pressing or releasing Alt mid-drag changes nothing here.
    pub(super) fn gesture_cursor(&self) -> Option<&'static str> {
        match self.select.gesture_kind() {
            Some(GestureKind::Marquee) => Some("crosshair"),
            Some(GestureKind::Lasso) => Some("lasso"),
            None if !self.select.drag_in_flight() && PressTarget::arms_lasso(self.held) => {
                Some("lasso")
            }
            None => None,
        }
    }
}

/// The sentence after a lasso release that combined with `combine`, or `None` when it says
/// nothing (Shift or Ctrl with no change).
pub(super) fn lasso_sentence(
    combine: SelectionCombine,
    before: &[NodeId],
    after: &[NodeId],
) -> Option<String> {
    let objects = |count: usize| {
        if count == 1 {
            "1 object".to_string()
        } else {
            format!("{count} objects")
        }
    };
    match combine {
        SelectionCombine::Replace if after.is_empty() => Some("Selection cleared.".to_string()),
        SelectionCombine::Replace => Some(format!("Selected {}.", objects(after.len()))),
        SelectionCombine::Add => {
            (after.len() > before.len()).then(|| format!("Selected {}.", objects(after.len())))
        }
        SelectionCombine::Remove => {
            let left = before.iter().filter(|id| !after.contains(id)).count();
            (left > 0).then(|| format!("Removed {} from the selection.", objects(left)))
        }
    }
}
