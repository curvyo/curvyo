//! `specs/cac8` slice 3 in the session (criteria 17, 18, 19, 20, 32, 33, 34): the listing of the
//! vendored release, the pick in the Machines tab, the pick in the Add page group, the choice of
//! variants and the vendor's settings rows. `CURVYO_BLESS=1` rewrites the golden listing.

use std::fmt::Write as _;

use curvyo_connector_core::machine_db::{self, EntryError, parse};
use curvyo_document_core::Direction;
use serde_json::Value;

use super::super::Session;
use super::Family;
use super::database::{database_listing, listing_text};

fn golden(name: &str, text: &str) {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "{name}");
}

fn session() -> Session {
    let mut s = Session::new(98_303);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    s
}

fn pages(s: &Session) -> usize {
    s.document.pages().len()
}

/// The report of the picker: the release line and the three states of the vendored release.
#[test]
fn the_listing_of_the_vendored_release_is_pinned() {
    let all = machine_db::load();
    let mut text = String::new();
    for family in [Family::Laser, Family::Cnc] {
        let rows = database_listing(family, &all);
        let _ = writeln!(text, "## {}", family.word());
        text.push_str(&listing_text(&rows));
        assert!(
            rows.iter()
                .all(|r| r.state != super::database::RowState::Unreadable),
            "the vendored release is read whole"
        );
    }
    let release = machine_db::release();
    let _ = writeln!(text, "## release {} {}", release.tag, &release.commit[..7]);
    golden("machine_db_listing.txt", &text);
    // 22 lasers and 31 mills: every one of the 53 entries has a line and a reason.
    assert_eq!(text.lines().filter(|l| l.contains(" | ")).count(), 53);
    assert_eq!(text.matches("Pickable |").count(), 13 + 16);
    assert_eq!(text.matches("Unsupported |").count(), 5);
    assert_eq!(text.matches("Placeholder |").count(), 19);
}

#[test]
fn an_entry_that_cannot_be_read_is_listed_with_its_field() {
    let bad = std::fs::read_to_string(format!(
        "{}/../curvyo-connector-core/tests/fixtures/machine_db_bad/extent_is_zero.toml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let error: EntryError = parse("acme-l10.toml", &bad).unwrap_err();
    let rows = database_listing(Family::Laser, &[Err(error)]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].line2, "Cannot be read: machine.work_area");
    golden("machine_db_listing_unreadable.txt", &listing_text(&rows));
    // It has no kind, so a mill lists it too; a plotter has no database run.
    assert_eq!(
        database_listing(
            Family::Cnc,
            &[Err(EntryError {
                file: "x.toml".into(),
                field: "id".into(),
                why: "w".into()
            })]
        )
        .len(),
        1
    );
    assert_eq!(
        database_listing(Family::Plotter, &machine_db::load()),
        Vec::new()
    );
}

#[test]
fn the_listing_json_names_the_release_and_the_axes_of_a_variant_entry() {
    let s = session();
    let json: Value = serde_json::from_str(&s.database_listing_json("laser")).unwrap();
    assert_eq!(json["release"]["tag"], machine_db::release().tag);
    assert_eq!(json["release"]["commit"].as_str().unwrap().len(), 7);
    let ortur = json["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "ortur-laser-master-3")
        .unwrap();
    assert_eq!(ortur["state"], "pickable");
    assert_eq!(ortur["axes"][0]["label"], "Module");
    assert_eq!(ortur["axes"][0]["choices"][0]["id"], "lu2-10a");
    assert_eq!(ortur["axes"][1]["choices"][0]["id"], "none");
    assert_eq!(ortur["line2"], "400 × 400 mm · GRBL");
    let none: Value = serde_json::from_str(&s.database_listing_json("plotter")).unwrap();
    assert_eq!(none["rows"], serde_json::json!([]));
}

/// Criterion 18, Machines tab: a machine, one step "Add machine", no page changes.
#[test]
fn a_pick_in_the_machines_tab_adds_a_machine_and_changes_no_page() {
    let mut s = session();
    let before = (pages(&s), s.active_page().id, s.active_page().size);
    let steps = s.undo_len();
    let id = s
        .add_machine_from_database("cnc", "sienci-longmill-mk2-12x30", "", [9; 16], 5)
        .unwrap();
    assert_eq!(
        (pages(&s), s.active_page().id, s.active_page().size),
        before
    );
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Add machine")
    );
    assert_eq!(s.family_of_record(&id), Some(Family::Cnc));
    let name = s.record_name(&id).unwrap();
    assert!(name.contains("12x30") || name.contains("12"), "{name}");
    s.undo();
    assert!(
        s.family_of_record(&id).is_none(),
        "one undo removes the machine"
    );
    assert_eq!(pages(&s), before.0);
}

/// Criterion 18, Add page group: machine and page in one step, the page has the entry's area.
#[test]
fn a_pick_in_the_add_page_group_makes_the_machine_and_the_page_in_one_undo_step() {
    for (process, family, entry, row, name, side) in [
        (
            "curvyo.cnc",
            Family::Cnc,
            "sienci-altmill-4x4",
            "",
            "Add CNC page",
            1.0,
        ),
        (
            "curvyo.laser",
            Family::Laser,
            "atomstack-a5-pro",
            "",
            "Add laser page",
            1.0,
        ),
    ] {
        let mut s = session();
        let (pages_before, steps) = (pages(&s), s.undo_len());
        let id_before: Vec<String> = s.machine_rows(family).into_iter().map(|r| r.id).collect();
        let page = s
            .add_page_with_database_machine(process, entry, row, [8; 16], 6)
            .unwrap_or_else(|e| panic!("{entry}: {e}"));
        assert_eq!(pages(&s), pages_before + 1, "{process}");
        assert_eq!(s.active_page().id, page, "the new page is active");
        assert_eq!(s.undo_len(), steps + 1, "{process}: one step");
        assert_eq!(
            s.history_target_name(Direction::Undo).as_deref(),
            Some(name),
            "{process}"
        );
        let new: Vec<String> = s
            .machine_rows(family)
            .into_iter()
            .map(|r| r.id)
            .filter(|id| !id_before.contains(id))
            .collect();
        assert_eq!(new.len(), 1, "{process}: one machine");
        // The page has the machine's work area.
        let expected = machine_db::load()
            .into_iter()
            .flatten()
            .find(|e| e.id == entry)
            .unwrap()
            .combination(&[])
            .unwrap()
            .work_area()
            .unwrap();
        let size = s.active_page().size;
        assert!(
            (size.width.as_mm() - expected[0].0).abs() < side * 0.01
                && (size.height.as_mm() - expected[1].0).abs() < side * 0.01,
            "{process}: {size:?} vs {expected:?}"
        );
        s.undo();
        assert_eq!(
            pages(&s),
            pages_before,
            "{process}: one undo removes the page"
        );
        assert!(
            s.family_of_record(&new[0]).is_none(),
            "{process}: and the machine"
        );
        s.redo();
        assert_eq!(
            pages(&s),
            pages_before + 1,
            "{process}: one redo brings both back"
        );
        assert!(s.family_of_record(&new[0]).is_some(), "{process}");
    }
}

/// Criterion 32: the first variant of an axis is preselected, a choice fills the machine, a choice
/// without a work area cannot be picked.
#[test]
fn a_variant_entry_is_picked_by_choice_and_a_choice_without_a_work_area_cannot_be() {
    let mut s = session();
    let line = |variants: &str| -> Value {
        serde_json::from_str(&s.database_choice_json("laser", "ortur-laser-master-3", variants))
            .unwrap()
    };
    assert_eq!(line("lu2-10a,none")["line2"], "400 × 400 mm · GRBL");
    assert_eq!(line("lu2-10a,y-850")["line2"], "400 × 850 mm · GRBL");
    assert_eq!(line("lu3-20a,none")["line2"], "400 × 380 mm · GRBL");
    assert_eq!(
        line("lu3-20a,y-850")["error"],
        "No work area for this choice."
    );
    assert!(line("lu2-10a")["error"].is_string(), "one choice per axis");
    let err = s
        .add_machine_from_database("laser", "ortur-laser-master-3", "lu3-20a,y-850", [1; 16], 1)
        .unwrap_err();
    assert_eq!(err, "No work area for this choice.");
    let id = s
        .add_machine_from_database("laser", "ortur-laser-master-3", "lu2-10a,y-850", [2; 16], 2)
        .unwrap();
    let name = s.record_name(&id).unwrap();
    assert!(name.starts_with("Ortur Laser Master 3 ("), "{name}");
    assert!(name.chars().count() <= 60);
}

/// Criterion 17: what cannot be picked is refused with a reason, and nothing changes.
#[test]
fn a_placeholder_an_unsupported_controller_and_an_unknown_entry_cannot_be_picked() {
    let mut s = session();
    let steps = s.undo_len();
    let machines = s.machine_rows(Family::Cnc).len();
    for (family, entry) in [
        ("laser", "atomstack-a10-pro-v2"),
        ("cnc", "carbide3d-nomad-3"),
        ("cnc", "no-such-entry"),
        ("laser", "sienci-altmill-4x4"),
        ("plotter", "sienci-altmill-4x4"),
    ] {
        assert!(
            s.add_machine_from_database(family, entry, "", [3; 16], 1)
                .is_err(),
            "{entry}"
        );
    }
    assert!(
        s.add_page_with_database_machine("curvyo.cnc", "carbide3d-nomad-3", "", [3; 16], 1)
            .is_err()
    );
    assert!(
        s.add_page_with_database_machine("curvyo.cutter", "sienci-altmill-4x4", "", [3; 16], 1)
            .is_err()
    );
    assert_eq!(s.undo_len(), steps, "no step");
    assert_eq!(s.machine_rows(Family::Cnc).len(), machines, "no machine");
}

/// Criterion 18: the vendor's `$` values are changed rows of the Settings tab of the new machine;
/// only Write sends them. Criterion 34: nothing of them is in the record.
#[test]
fn the_vendors_settings_become_changed_rows_in_the_settings_tab() {
    let mut s = session();
    let id = s
        .add_machine_from_database("cnc", "sienci-longmill-mk2-12x30", "", [4; 16], 1)
        .unwrap();
    assert_eq!(
        s.machine_settings_changed(&id),
        6,
        "$110 to $112 and $130 to $132"
    );
    let plain = s
        .add_machine_from_database("cnc", "sainsmart-genmitsu-4040-pro", "", [5; 16], 2)
        .unwrap();
    assert_eq!(
        s.machine_settings_changed(&plain),
        0,
        "an entry without [settings] has no rows"
    );
    assert!(!s.machine_record_text(&id).unwrap().contains("$130"));
}

/// Criteria 19 and 20: a picked machine follows the controller: its work area shows as a difference
/// from what the controller reports, the entry never overwrites a reported value, and a pick changes
/// no value another machine reports.
#[test]
fn a_pick_changes_no_reported_value() {
    let mut s = session();
    let own = s.add_machine("generic-grbl-router", [6; 16], 1).unwrap();
    let controller = |text: &str| {
        let table = curvyo_connector_core::read_text(text).table;
        serde_json::to_string(&curvyo_connector_core::ControllerSettings::from_table(
            &table,
        ))
        .unwrap()
    };
    let reported = controller("$130=300\n$131=400\n$132=60\n");
    let rows_of = |s: &Session, id: &str| -> Value {
        serde_json::from_str(&s.machine_differences_json(id, &reported)).unwrap()
    };
    let before = rows_of(&s, &own);
    let id = s
        .add_machine_from_database("cnc", "sienci-altmill-4x4", "", [7; 16], 2)
        .unwrap();
    assert_eq!(
        before,
        rows_of(&s, &own),
        "the pick left another machine's differences as they were"
    );
    // The picked machine differs from the controller where the entry's area is not the controller's.
    let rows = rows_of(&s, &id);
    let names: Vec<&str> = rows["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"Work area"), "{names:?}");
    // Taking the controller's numbers is the maker's press: the entry's values stand until then.
    let record: Value = serde_json::from_str(&s.machine_record_text(&id).unwrap()).unwrap();
    let entry_area = machine_db::load()
        .into_iter()
        .flatten()
        .find(|e| e.id == "sienci-altmill-4x4")
        .unwrap()
        .combination(&[])
        .unwrap()
        .work_area()
        .unwrap();
    assert!((record["work_area_mm"]["width"].as_f64().unwrap() - entry_area[0].0).abs() < 0.01);
    assert!(s.take_from_machine_of(&id, &reported, 3));
    let after = rows_of(&s, &id);
    assert!(
        after["rows"].as_array().is_none_or(Vec::is_empty),
        "no row left after Take"
    );
}

/// Criterion 33: with no connector and no network the pick works on the copy that is in the app.
#[test]
fn the_pick_needs_no_connector_and_no_network() {
    let s = Session::new(98_304);
    let json: Value = serde_json::from_str(&s.database_listing_json("cnc")).unwrap();
    assert_eq!(json["rows"].as_array().unwrap().len(), 31);
}

/// The shell names no process: the families come from the session.
#[test]
fn the_session_names_the_families_the_database_has_machines_for() {
    let s = Session::new(98_305);
    let json: Value = serde_json::from_str(&s.database_families_json()).unwrap();
    assert_eq!(json[0]["family"], "laser");
    assert_eq!(json[0]["process"], "curvyo.laser");
    assert_eq!(json[1]["family"], "cnc");
    assert_eq!(json[1]["word"], "CNC");
}
