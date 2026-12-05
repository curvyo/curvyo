//! The Checks group of a QR code as the session serves it (`specs/0170-qr-studio` slice 4, ADR 0108
//! amendment A3, A5 and A7): the three statements for the Generator block's JSON, the scan request
//! the worker runs, and the last decoder report. Nothing here is stored: the conditions and the
//! report are session state of the one selected code, dropped when it is deselected, never in the
//! document, the history, a preset, a recovery copy or a room.

use curvyo_codes_core::scan::{Conditions, DecoderReport};
use curvyo_document_core::{BackgroundPaint, Color, GeneratedSnapshot, NodeId, ObjectSnapshot};
use curvyo_laser_core::operations::{ChainScope, OperationList};
use curvyo_ui_core::code_checks::{CodeFacts, Placement, ScanState, checks};
use curvyo_ui_core::code_scan_input::{GroundSource, ground_of, ink_of, request_of};
use curvyo_ui_core::instance::InstanceView;
use serde_json::{Value, json};

use super::super::Session;
use super::super::cnc::CncPage;

/// What the session keeps of the Checks group of the selected code.
#[derive(Debug, Default)]
pub(in crate::session) struct ScanSession {
    /// The code the state belongs to.
    id: Option<NodeId>,
    /// The conditions the next test runs under.
    conditions: Conditions,
    /// The last report and the key of the picture it described.
    result: Option<(String, DecoderReport)>,
    /// The statements last worked out, by the key of everything they depend on.
    cache: Option<(String, Value)>,
}

impl ScanSession {
    /// Drops everything when the state is of another code than `id`.
    fn follow(&mut self, id: Option<NodeId>) {
        if self.id != id {
            *self = Self {
                id,
                ..Self::default()
            };
        }
    }

    /// Drops everything (the code was deselected).
    pub(in crate::session) fn reset(&mut self) {
        self.follow(None);
    }
}

/// What the checks of one code are made from.
struct Inputs {
    snapshot: GeneratedSnapshot,
    ground: (Color, GroundSource),
    ink: curvyo_codes_core::scan::Ink,
    filled: bool,
    /// The picture's identity: everything the bitmap depends on.
    key: String,
}

impl Session {
    /// The one selected QR code, `None` for anything else (no code, several, a pending object).
    fn selected_qr(&self) -> Option<NodeId> {
        if self.pending_subject().is_some() {
            return None;
        }
        let [id] = self.selected_generated()[..] else {
            return None;
        };
        let snapshot = self.document.generated(id)?;
        snapshot.record.kind.ends_with("/qr").then_some(id)
    }

    /// The document background as a colour, `None` when it paints nothing.
    fn document_ground(&self) -> Option<Color> {
        let shown = self.shown_background();
        (shown.paint != BackgroundPaint::None).then_some(shown.color)
    }

    /// The inputs of the checks of `snapshot` (the record as the panel shows it, a preview in
    /// flight included) with the conditions in force.
    fn scan_inputs(
        &self,
        id: NodeId,
        snapshot: GeneratedSnapshot,
        conditions: Conditions,
    ) -> Option<Inputs> {
        let ObjectSnapshot::Path(path) = self.document.object(id)? else {
            return None;
        };
        let ground = ground_of(&snapshot.record, self.document_ground());
        let placed = curvyo_render_core::placed_gradient(&ObjectSnapshot::Path(path.clone()));
        let (ink, filled) = ink_of(
            &path.style.fill,
            &path.style.stroke,
            placed.as_ref(),
            snapshot.frame,
            ground.0,
        );
        let key = format!(
            "{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}",
            snapshot.record.kind,
            serde_json::Value::Object(snapshot.record.params.clone()),
            snapshot.record.part_paints,
            path.style.fill,
            ground,
            snapshot.frame,
            conditions
        );
        Some(Inputs {
            snapshot,
            ground,
            ink,
            filled,
            key,
        })
    }

    /// Where the code is, for the manufacturing statement: on a CNC page the largest diameter of the
    /// tools of the operations it runs with.
    fn code_placement(&self, id: NodeId) -> Placement {
        let Some(page) = self.active_cnc() else {
            return if self.active_page().kind.is_drawing() {
                Placement::Drawing
            } else {
                Placement::Machine
            };
        };
        let list = OperationList::new(&page.operations, false);
        let chain = self.document.key_chain(&[id]);
        let tool_mm = list
            .nearest(&chain, ChainScope::Whole)
            .into_iter()
            .flat_map(|assignment| assignment.operations)
            .filter_map(|at| page.operations.get(at))
            .filter(|op| CncPage::kind_of(op).is_some())
            .map(|op| page.tool(&page.settings_of(op).0.tool).diameter.get())
            .reduce(f64::max);
        Placement::Cnc { tool_mm }
    }

    /// The Checks group of the selected QR code, for the block's JSON; `None` for anything else.
    /// Worked out again only when something it depends on changed.
    pub(super) fn checks_json(
        &self,
        id: NodeId,
        snapshot: &GeneratedSnapshot,
        view: &InstanceView,
    ) -> Option<Value> {
        if !snapshot.record.kind.ends_with("/qr") {
            return None;
        }
        let mut state = self.generators.scan.borrow_mut();
        state.follow(Some(id));
        let inputs = self.scan_inputs(id, snapshot.clone(), state.conditions)?;
        let placement = self.code_placement(id);
        let current = state
            .result
            .as_ref()
            .filter(|(key, _)| *key == inputs.key)
            .map(|(_, report)| report.clone());
        let key = format!(
            "{}|{placement:?}|{}",
            inputs.key,
            current
                .as_ref()
                .map_or_else(String::new, |report| format!("{report:?}"))
        ) + if state.result.is_some() && current.is_none() {
            "|stale"
        } else {
            ""
        };
        if let Some((cached, value)) = state.cache.as_ref().filter(|(cached, _)| *cached == key) {
            let _ = cached;
            return Some(value.clone());
        }
        let scan = match (&current, state.result.is_some()) {
            (Some(report), _) => ScanState::Current(report),
            (None, true) => ScanState::Stale,
            (None, false) => ScanState::NeverRun,
        };
        let found = checks(
            &CodeFacts {
                view,
                record: &snapshot.record,
                ink: &inputs.ink,
                filled: inputs.filled,
                ground: inputs.ground,
                placement,
                scan,
            },
            state.conditions,
        );
        let value = serde_json::to_value(&found).ok()?;
        state.cache = Some((key, value.clone()));
        Some(value)
    }

    /// Sets the conditions the next decoder test runs under, as JSON (a missing one is off); the
    /// values are clamped to their limits. Writes no history step. `false` when no QR code is
    /// selected or the text is no conditions.
    pub fn set_code_scan_conditions(&mut self, text: &str) -> bool {
        let Some(id) = self.selected_qr() else {
            return false;
        };
        let Ok(conditions) = serde_json::from_str::<Conditions>(text) else {
            return false;
        };
        let mut state = self.generators.scan.borrow_mut();
        state.follow(Some(id));
        state.conditions = conditions.clamped();
        true
    }

    /// The decoder test of the selected QR code as JSON `{"key": ..., "request": ...}` for the scan
    /// worker; empty when no QR code is selected or its content cannot be drawn. The page hands the
    /// whole text to `code_scan_job` and the answer to [`Session::set_code_scan_report`].
    #[must_use]
    pub fn code_scan_request_json(&self) -> String {
        let Some(id) = self.selected_qr() else {
            return String::new();
        };
        let Some(snapshot) = self.document.generated(id) else {
            return String::new();
        };
        let conditions = {
            let mut state = self.generators.scan.borrow_mut();
            state.follow(Some(id));
            state.conditions
        };
        let Some(inputs) = self.scan_inputs(id, snapshot, conditions) else {
            return String::new();
        };
        let Some(request) = request_of(
            &inputs.snapshot.record,
            &inputs.ink,
            inputs.ground.0,
            conditions,
        ) else {
            return String::new();
        };
        json!({"key": inputs.key, "request": request}).to_string()
    }

    /// Takes the answer of the scan worker, `{"key": ..., "report": ...}`: kept when it still
    /// describes the selected code, else dropped. `false` when it was dropped.
    pub fn set_code_scan_report(&mut self, text: &str) -> bool {
        #[derive(serde::Deserialize)]
        struct Answer {
            key: String,
            report: DecoderReport,
        }
        let Some(id) = self.selected_qr() else {
            return false;
        };
        let Ok(answer) = serde_json::from_str::<Answer>(text) else {
            return false;
        };
        let Some(snapshot) = self.document.generated(id) else {
            return false;
        };
        let conditions = self.generators.scan.borrow().conditions;
        let Some(inputs) = self.scan_inputs(id, snapshot, conditions) else {
            return false;
        };
        if inputs.key != answer.key {
            return false;
        }
        let mut state = self.generators.scan.borrow_mut();
        state.follow(Some(id));
        state.result = Some((answer.key, answer.report));
        true
    }
}
