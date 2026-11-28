//! The work area a plotter or embroidery page uses among its machine's named work areas (lead
//! decision 2026-11-28): the choice stored by name and size, matched against the machine's list.

use curvyo_document_core::{
    DocumentSize, ManufacturingSnapshot, NodeId, PageAnchor, ProfileChange,
};
use curvyo_library_core::NamedArea;
use serde_json::{Map, Value, json};

use super::Session;
use super::output_page::FamilyPage;

/// The process register of the choice, `x.<process>.work_area`: `{name, width_mm, height_mm}`
/// of the work area the page uses; absent on a page that never stored one (the first).
pub(in crate::session) const WORK_AREA_FIELD: &str = "work_area";
/// The step of a pick.
pub(in crate::session) const PICK_WORK_AREA_LABEL: &str = "pick_work_area";
/// The notice of a page whose stored work area its machine no longer lists (`0159` criterion 22,
/// `0160` criterion 23).
pub(in crate::session) const AREA_MISSING_NOTICE: &str = "Work area no longer in the machine";
/// Two sides closer than this (mm) are the same size.
const SIZE_TOLERANCE_MM: f64 = 0.001;

/// The stored form of the choice `area`.
pub(in crate::session) fn area_value(area: &NamedArea) -> Value {
    json!({
        "name": area.name,
        "width_mm": area.area.width_mm(),
        "height_mm": area.area.height_mm(),
    })
}

/// The index in `areas` of the stored choice `stored`: the area of its name, else the first of
/// its size (within [`SIZE_TOLERANCE_MM`]); `None` when neither is in the list.
fn match_area(areas: &[NamedArea], stored: &Map<String, Value>) -> Option<usize> {
    let name = stored.get("name").and_then(Value::as_str);
    if let Some(index) = areas.iter().position(|a| Some(a.name.as_str()) == name) {
        return Some(index);
    }
    let side = |key: &str| stored.get(key).and_then(Value::as_f64);
    let (width, height) = (side("width_mm")?, side("height_mm")?);
    areas.iter().position(|a| {
        (a.area.width_mm() - width).abs() < SIZE_TOLERANCE_MM
            && (a.area.height_mm() - height).abs() < SIZE_TOLERANCE_MM
    })
}

/// The index in `areas` of the work area the page `manufacturing` stores (`None` when its
/// machine no longer lists it); the first when nothing or something damaged is stored.
pub(in crate::session) fn chosen_area(
    manufacturing: &ManufacturingSnapshot,
    areas: &[NamedArea],
) -> Option<usize> {
    match manufacturing
        .process_values
        .get(&format!("x.{}.{WORK_AREA_FIELD}", manufacturing.process))
    {
        Some(Value::Object(stored)) => match_area(areas, stored),
        _ => (!areas.is_empty()).then_some(0),
    }
}

/// "292.1 × 292.1 mm".
fn detail(area: &NamedArea) -> String {
    size_text(area.area.width_mm(), area.area.height_mm())
}

/// "`width` × `height` mm".
fn size_text(width_mm: f64, height_mm: f64) -> String {
    format!(
        "{} × {} mm",
        super::machines::number(width_mm),
        super::machines::number(height_mm)
    )
}

/// The picker's name of a stored choice its machine no longer lists: its name, else its size;
/// `None` when neither is stored.
fn stored_name(stored: &Map<String, Value>) -> Option<String> {
    if let Some(name) = stored.get("name").and_then(Value::as_str)
        && !name.trim().is_empty()
    {
        return Some(name.to_owned());
    }
    let side = |key: &str| stored.get(key).and_then(Value::as_f64);
    Some(size_text(side("width_mm")?, side("height_mm")?))
}

/// The picker rows of `areas` with the one at `chosen` chosen (none while it is missing).
fn rows(areas: &[NamedArea], chosen: Option<usize>) -> Vec<Value> {
    areas
        .iter()
        .enumerate()
        .map(|(index, a)| {
            json!({ "index": index, "name": a.name, "detail": detail(a), "chosen": Some(index) == chosen })
        })
        .collect()
}

/// What a pick writes: the page, its copy, its anchor and the copy's work areas.
struct Target {
    id: NodeId,
    copy: Map<String, Value>,
    anchor: PageAnchor,
    areas: Vec<NamedArea>,
    current: Option<usize>,
}

/// One work-area write: the manufacturing, its copy, the work area it stores (`None` keeps the
/// stored choice), the page size and the resize anchor.
pub(in crate::session) type AreaWrite<'a> = (
    NodeId,
    &'a Map<String, Value>,
    Option<&'a NamedArea>,
    DocumentSize,
    PageAnchor,
);

impl Session {
    fn work_area_target(&self) -> Option<Target> {
        match self.active_family()? {
            FamilyPage::Plotter(p) => Some(Target {
                id: p.id,
                copy: curvyo_cutter_core::write_copy(&p.copy),
                anchor: curvyo_cutter_core::resize_anchor(&p.copy),
                areas: p.copy.values.work_areas,
                current: p.area,
            }),
            FamilyPage::Embroidery(p) => Some(Target {
                id: p.id,
                copy: curvyo_embroidery_core::write_copy(&p.copy),
                anchor: curvyo_embroidery_core::resize_anchor(&p.copy),
                areas: p.copy.values.work_areas,
                current: p.area,
            }),
            FamilyPage::Cnc(_) => None,
        }
    }

    /// The Document tab's Work area picker of the active plotter or embroidery page: one row
    /// per work area of its machine; `None` on any other page.
    pub(in crate::session) fn work_area_rows(&self) -> Option<Vec<Value>> {
        let target = self.work_area_target()?;
        Some(rows(&target.areas, target.current))
    }

    /// The notice of the active plotter or embroidery page whose stored work area its machine
    /// no longer lists; `None` otherwise.
    pub(in crate::session) fn work_area_notice(&self) -> Option<&'static str> {
        let target = self.work_area_target()?;
        target.current.is_none().then_some(AREA_MISSING_NOTICE)
    }

    /// The picker's label name on the active plotter or embroidery page: the chosen area's name,
    /// or while its machine no longer lists it the stored name (its size when unnamed); `None`
    /// on any other page or when nothing is known.
    pub(in crate::session) fn work_area_name(&self) -> Option<String> {
        let target = self.work_area_target()?;
        if let Some(index) = target.current {
            return target.areas.get(index).map(|a| a.name.clone());
        }
        let manufacturing = self.document.manufacturing(target.id)?;
        match manufacturing
            .process_values
            .get(&format!("x.{}.{WORK_AREA_FIELD}", manufacturing.process))
        {
            Some(Value::Object(stored)) => stored_name(stored),
            _ => None,
        }
    }

    /// The work area (as stored) and page size the page `id` takes from `areas`, the list of a
    /// profile it switches to: its stored choice matched in `areas` when `keep` (the same
    /// machine), else the first. A stored choice `areas` does not list keeps the page's size
    /// `current` and the stored choice (`None`).
    pub(in crate::session) fn area_after(
        &self,
        id: NodeId,
        areas: &[NamedArea],
        keep: bool,
        current: DocumentSize,
    ) -> (Option<NamedArea>, DocumentSize) {
        let index = if keep {
            self.document
                .manufacturing(id)
                .map_or(Some(0), |m| chosen_area(&m, areas))
        } else {
            Some(0)
        };
        match index.and_then(|i| areas.get(i)) {
            Some(area) => (
                Some(area.clone()),
                DocumentSize::from_mm(area.area.width_mm(), area.area.height_mm()),
            ),
            None => (None, current),
        }
    }

    /// Pick work area: the page uses its machine's work area `index` and takes its size,
    /// anchored as the family's resize anchor says, in one step "Pick work area". `false` on
    /// another page, for an index past the list or no change.
    pub fn pick_work_area(&mut self, index: usize) -> bool {
        let Some(target) = self.work_area_target() else {
            return false;
        };
        let Some(area) = target.areas.get(index) else {
            return false;
        };
        let size = DocumentSize::from_mm(area.area.width_mm(), area.area.height_mm());
        if target.current == Some(index) && size == self.active_page().size {
            return false;
        }
        self.write_area_step(
            PICK_WORK_AREA_LABEL,
            ProfileChange::Pick,
            (target.id, &target.copy, Some(area), size, target.anchor),
        )
    }

    /// One step `label`: the stored work-area choice (unless `None`) and the copy with the page
    /// size.
    pub(in crate::session) fn write_area_step(
        &mut self,
        label: &str,
        change: ProfileChange,
        (id, copy, area, size, anchor): AreaWrite<'_>,
    ) -> bool {
        let contents = self.page_contents().unwrap_or_default();
        self.recording_unguarded(|this| {
            this.document
                .batch(label, |d| {
                    if let Some(area) = area {
                        d.set_process_register(id, WORK_AREA_FIELD, Some(&area_value(area)), label)
                            .ok()?;
                    }
                    d.set_manufacturing_profile(id, copy, size, anchor, change, &contents)
                        .ok()
                })
                .is_some()
        })
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::Direction;

    use super::super::Session;

    fn page_of(process: &str) -> Session {
        let mut s = Session::new(98_001);
        s.resize_viewport(1200.0, 800.0);
        s.add_page_of_kind(process, None).unwrap();
        s
    }

    /// Lead decision 2026-11-28: the page picker resizes the page in one step, undone in one.
    #[test]
    fn pick_work_area_resizes_the_page_in_one_step_and_undo_takes_it_back() {
        let mut s = page_of(curvyo_cutter_core::PROCESS_ID);
        let before = s.active_page();
        let rows = s.work_area_rows().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["name"], "12 x 12 in mat");
        assert_eq!(rows[0]["chosen"], true);
        let steps = s.undo_len();
        assert!(s.pick_work_area(1));
        assert_eq!(s.undo_len(), steps + 1, "one step");
        assert_eq!(
            s.history_target_name(Direction::Undo).as_deref(),
            Some("Pick work area")
        );
        let after = s.active_page();
        assert_eq!(after.size.height.as_mm(), 596.9);
        assert_eq!(after.origin, before.origin, "top-left anchor");
        assert_eq!(s.work_area_rows().unwrap()[1]["chosen"], true);
        assert!(!s.pick_work_area(1), "no change");
        assert!(!s.pick_work_area(2), "past the list");
        s.undo();
        assert_eq!(s.active_page().size, before.size);
        assert_eq!(s.work_area_rows().unwrap()[0]["chosen"], true);
    }

    /// `0159` criterion 22: the choice is stored by name and size, so deleting another area,
    /// renaming or resizing the chosen one keeps the page on it, and deleting the chosen one
    /// keeps the page's size with the notice.
    #[test]
    fn the_choice_follows_its_name_then_its_size_and_a_deleted_area_keeps_the_page() {
        let mut s = page_of(curvyo_cutter_core::PROCESS_ID);
        let id = s
            .duplicate_machine(curvyo_cutter_core::CRICUT_MAKER_3.id, [7; 16], 1)
            .unwrap();
        assert!(s.pick_plotter_profile(&id));
        assert!(s.pick_work_area(1));
        let chosen = |s: &Session| {
            let rows = s.work_area_rows().unwrap();
            rows.iter()
                .find(|r| r["chosen"] == true)
                .map(|r| r["name"].as_str().unwrap().to_owned())
        };
        let height = |s: &Session| s.active_page().size.height.as_mm();
        // Deleting the area before it moves its index: the page stays on its own.
        assert_eq!(s.set_machine_value(&id, "area.0.delete", "", 2), Ok(None));
        let _ = s.follow_machine();
        assert_eq!(chosen(&s).as_deref(), Some("12 x 24 in mat"));
        assert_eq!(height(&s), 596.9);
        // Renamed at the same size: matched by size, stored again under the new name.
        assert_eq!(
            s.set_machine_value(&id, "area.0.name", "Long mat", 3),
            Ok(None)
        );
        assert!(s.follow_machine());
        assert_eq!(chosen(&s).as_deref(), Some("Long mat"));
        // Resized: matched by name, the page follows in one step.
        assert_eq!(
            s.set_machine_value(&id, "area.0.height", "500", 4),
            Ok(None)
        );
        let steps = s.undo_len();
        assert!(s.follow_machine());
        assert_eq!(s.undo_len(), steps + 1, "one step");
        assert!((height(&s) - 500.0).abs() < 1e-9);
        assert_eq!(s.work_area_notice(), None);
        // Deleted: no other area of its name or size, the page keeps its size with the notice.
        assert_eq!(s.set_machine_value(&id, "area_add", "", 5), Ok(None));
        assert_eq!(s.set_machine_value(&id, "area.1.width", "200", 6), Ok(None));
        assert_eq!(s.set_machine_value(&id, "area.0.delete", "", 7), Ok(None));
        let _ = s.follow_machine();
        assert!((height(&s) - 500.0).abs() < 1e-9, "the page keeps its size");
        assert_eq!(chosen(&s), None);
        assert_eq!(s.work_area_notice(), Some(super::AREA_MISSING_NOTICE));
        let picker: serde_json::Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
        assert_eq!(picker["workAreaNotice"], super::AREA_MISSING_NOTICE);
        assert_eq!(
            picker["workAreaName"], "Long mat",
            "the stored name stays in the label"
        );
        // Picking an area again clears it.
        assert!(s.pick_work_area(0));
        assert_eq!(s.work_area_notice(), None);
    }

    /// A stored choice without a name shows its size in the picker's label.
    #[test]
    fn an_unnamed_stored_choice_is_named_by_its_size() {
        let stored = serde_json::json!({"name": "", "width_mm": 304.8, "height_mm": 596.9});
        assert_eq!(
            super::stored_name(stored.as_object().unwrap()).as_deref(),
            Some("304.8 × 596.9 mm")
        );
    }

    /// The embroidery page keeps its centre (the DST origin) when the work area changes.
    #[test]
    fn an_embroidery_pick_keeps_the_page_centre() {
        let mut s = page_of(curvyo_embroidery_core::PROCESS_ID);
        let centre = |s: &Session| {
            let p = s.active_page();
            (
                p.origin.x + p.size.width.as_mm() / 2.0,
                p.origin.y + p.size.height.as_mm() / 2.0,
            )
        };
        let before = centre(&s);
        assert!(s.pick_work_area(1));
        assert_eq!(s.active_page().size.width.as_mm(), 100.0);
        let after = centre(&s);
        assert!((after.0 - before.0).abs() < 1e-9 && (after.1 - before.1).abs() < 1e-9);
    }
}
