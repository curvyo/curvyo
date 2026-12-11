//! The operations of a CNC page (`specs/0161-cnc-output` criteria 5, 33, UX 6, 18.2): Profile
//! outside, inside and on the line take the selection into the last Profile of that side, Pocket
//! and Drill into the last of their kind, or a new one with the first tool the kind takes and
//! the kind's default depth; their numbers are edited one at a time, each one history step.

use curvyo_cnc_core::{Area, OpKind, OperationSettings, Side, first_tool_for};
use curvyo_document_core::{NewOperation, NodeId, OperationSnapshot, SettingsStep, SettingsWrite};
use serde_json::{Map, Value};

use super::super::Session;
use super::CncPage;

/// The notice of a selection with nothing to assign.
const NOTHING_TO_ASSIGN: &str = "Select items to assign.";

fn object(value: Option<&Value>) -> Map<String, Value> {
    value
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// What a Select-bar press asks for: a Profile of a side, or a Pocket or Drill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum CncPress {
    /// A Profile with this side.
    Profile(Side),
    /// A Pocket or a Drill.
    Kind(OpKind),
}

impl CncPress {
    /// The press a family kind key names: `outside`, `inside`, `on_line`, `pocket`, `drill`.
    pub(in crate::session) fn parse(key: &str) -> Option<Self> {
        Side::parse(key).map(Self::Profile).or_else(|| {
            OpKind::parse(key)
                .filter(|k| *k != OpKind::Profile)
                .map(Self::Kind)
        })
    }

    /// Its kind.
    pub(in crate::session) const fn kind(self) -> OpKind {
        match self {
            Self::Profile(_) => OpKind::Profile,
            Self::Kind(kind) => kind,
        }
    }
}

impl CncPage {
    /// The numbers of operation `op` as read, with how many were damaged.
    pub(in crate::session) fn settings_of(
        &self,
        op: &OperationSnapshot,
    ) -> (OperationSettings, usize) {
        let (mut settings, damaged) = OperationSettings::read(
            Self::kind_of(op).unwrap_or_default(),
            &object(op.options.as_ref()),
            &object(op.settings.as_ref()),
            &self.tools,
            self.max_depth_mm(),
        );
        // A Work area Face that has members after a merge reads as Shapes (`bn46` criterion 7).
        if settings.flat.area == Area::WorkArea && !op.members.is_empty() {
            settings.flat.area = Area::Shapes;
        }
        (settings, damaged)
    }

    /// The next free name "`<Kind>` N" of `kind`.
    pub(in crate::session) fn next_name(&self, kind: OpKind) -> String {
        let taken: Vec<&str> = self.operations.iter().map(|op| op.name.as_str()).collect();
        (1..=taken.len() + 1)
            .map(|n| format!("{} {n}", kind.label()))
            .find(|name| !taken.contains(&name.as_str()))
            .unwrap_or_default()
    }

    /// The last operation a press of `press` assigns to: the last Profile of its side, or the
    /// last of its kind.
    pub(in crate::session) fn last_of(&self, press: CncPress) -> Option<&OperationSnapshot> {
        self.operations.iter().rev().find(|op| match press {
            CncPress::Profile(side) => Self::is_profile(op) && self.settings_of(op).0.side == side,
            // A plain Face press never targets a Work area Face (`bn46` criterion 1).
            CncPress::Kind(OpKind::Face) => {
                Self::kind_of(op) == Some(OpKind::Face)
                    && self.settings_of(op).0.flat.area == Area::Shapes
            }
            CncPress::Kind(kind) => Self::kind_of(op) == Some(kind),
        })
    }
}

impl Session {
    /// A press on Profile outside, inside or on the line (`side`: `outside`, `inside`,
    /// `on_line`), Pocket or Drill (`pocket`, `drill`) (criteria 5, 33, UX 6.1, 18.2): the
    /// selection goes into the last Profile of that side or the last operation of that kind,
    /// or a new "`<Kind>` N" at the end of the list when there is none or `shift` is held, in
    /// one step "Assign to `<name>`". The operation written to.
    pub fn press_cnc_profile(&mut self, side: &str, shift: bool) -> Option<NodeId> {
        let press = CncPress::parse(side)?;
        let active = self.active_cnc()?;
        let selection = self.selection_targets();
        if selection.targets.is_empty() && press.kind() == OpKind::Face {
            return self.add_work_area_face(&active);
        }
        if selection.targets.is_empty() {
            self.operations.notice = Some(NOTHING_TO_ASSIGN.to_owned());
            return None;
        }
        let keys: Vec<Vec<NodeId>> = selection.targets.iter().map(|&id| vec![id]).collect();
        if let Some(op) = active.last_of(press).filter(|_| !shift) {
            let (id, name) = (op.id, op.name.clone());
            let changed =
                self.recording_named_counting(format!("Assign to {name}"), None, |this| {
                    this.document
                        .set_operation_members(id, &keys, true)
                        .unwrap_or(false)
                });
            return changed.then_some(id);
        }
        let kind = press.kind();
        let name = active.next_name(kind);
        let side = match press {
            CncPress::Profile(side) => side,
            CncPress::Kind(_) => Side::Outside,
        };
        let tool = first_tool_for(kind, side, &active.tools)?;
        let mut settings = OperationSettings::new(kind, tool, active.depth_limit_mm());
        if let CncPress::Profile(side) = press {
            settings.side = side;
        }
        let (options, feeds) = (settings.options(), settings.settings());
        let index = active.operations.len();
        self.recording_named_counting(format!("Assign to {name}"), None, |this| {
            this.document.batch("add_operation", |d| {
                let new = NewOperation {
                    kind: kind.key(),
                    name: &name,
                    settings: Some(&feeds),
                };
                let id = d.add_operation(active.id, &new, index, &keys).ok()?;
                d.write_operation_options(id, &options).ok()?;
                Some(id)
            })
        })
    }

    /// A new Face for the work area with nothing assigned, in one step "Add Face 2" (`bn46`
    /// criterion 6, `ux-notes.md` 1.3). The operation written.
    fn add_work_area_face(&mut self, active: &CncPage) -> Option<NodeId> {
        let kind = OpKind::Face;
        let name = active.next_name(kind);
        let tool = first_tool_for(kind, Side::Outside, &active.tools)?;
        let mut settings = OperationSettings::new(kind, tool, active.depth_limit_mm());
        settings.flat.area = Area::WorkArea;
        let (options, feeds) = (settings.options(), settings.settings());
        let index = active.operations.len();
        self.recording_named_counting(format!("Add {name}"), None, |this| {
            this.document.batch("add_operation", |d| {
                let new = NewOperation {
                    kind: kind.key(),
                    name: &name,
                    settings: Some(&feeds),
                };
                let id = d.add_operation(active.id, &new, index, &[]).ok()?;
                d.write_operation_options(id, &options).ok()?;
                Some(id)
            })
        })
    }

    /// The options of Work area Face `id` turned to Shapes, for the step that assigns an item to
    /// it (`bn46` criterion 7); `None` for another operation.
    pub(in crate::session) fn shapes_options_of(&self, id: NodeId) -> Option<Map<String, Value>> {
        let active = self.active_cnc()?;
        let op = active.operations.iter().find(|op| op.id == id)?;
        let mut options = object(op.options.as_ref());
        let work_area = CncPage::kind_of(op) == Some(OpKind::Face)
            && options.get("area").and_then(Value::as_str) == Some(Area::WorkArea.key());
        work_area.then(|| {
            options.insert("area".into(), Value::from(Area::Shapes.key()));
            options
        })
    }

    /// Sets the field `field` (`side`, `direction`, `depth_mm`, `tool`, `step_over_pct`,
    /// `peck_mm`, `feed_mm_min`, `plunge_mm_min`, those of its kind) of CNC operation `id` to the
    /// typed `text` (criteria 5, 41, UX 6.3, 18.6), one step "Edit settings"; an empty feed
    /// follows the tool again, and `reset_to_tool` makes both feeds follow it in that one step.
    ///
    /// # Errors
    /// The field message for a value that does not read or is out of its range.
    pub fn edit_cnc_setting(
        &mut self,
        id: NodeId,
        field: &str,
        text: &str,
    ) -> Result<bool, String> {
        let active = self.active_cnc().ok_or_else(String::new)?;
        let op = active
            .operations
            .iter()
            .find(|op| op.id == id && CncPage::kind_of(op).is_some())
            .ok_or_else(String::new)?;
        let (settings, _) = active.settings_of(op);
        // With Stock on a typed Depth stops at Thickness plus Into the bed (criterion 126).
        let max_depth = active.depth_limit_mm();
        // A Pocket's passes (criterion 151): each edit its own named step (UX 30).
        let mut step: Option<&str> = None;
        // Reset to tool (`0161` N5): both typed feeds follow the tool again in one step.
        let edited = if let Some(rest) = field
            .strip_prefix("pass")
            .filter(|_| settings.kind == OpKind::Pocket)
        {
            let (out, name) =
                super::pass_commands::pass_edit(&settings, rest, text, &active.tools, max_depth)?;
            step = Some(name);
            out
        } else if field == "reset_to_tool" {
            let mut both = settings.clone();
            both.feed = None;
            both.plunge = None;
            both.rpm = None;
            both
        } else {
            settings.edit(field, text, &active.tools, max_depth)?
        };
        let (options, feeds) = (edited.options(), edited.settings());
        // A Face switched to Work area releases its items in the same step (`bn46` BN6).
        let release = field == "area"
            && edited.flat.area == Area::WorkArea
            && settings.flat.area == Area::Shapes
            && !op.members.is_empty();
        let released = op.members.clone();
        // An operation is no node of the drawing: the drawing read is kept (criterion 32 (c)).
        let write = |this: &mut Self| {
            this.keeping_read(|this| {
                this.document.batch("edit_operation_settings", |d| {
                    if release {
                        let _ = d.set_operation_members(id, &released, false);
                    }
                    let a = d.write_operation_options(id, &options).unwrap_or(false);
                    let write = SettingsWrite {
                        operation: id,
                        value: Some(feeds),
                    };
                    let b = d
                        .write_operation_settings(SettingsStep::EditSettings, &[write])
                        .unwrap_or(false);
                    a || b
                })
            })
        };
        // The operation's own Safe range, and its Reset, are the step "Safe range" like the page's
        // (`specs/hhhm-cnc-materials` criterion 12).
        Ok(if let Some(name) = step {
            self.recording_named(name.to_owned(), write)
        } else if field == "safe_range_pct" {
            self.recording_named("Safe range".to_owned(), write)
        } else {
            self.recording_unguarded(write)
        })
    }
}
