//! Session tests of `specs/0179-lbrn2-import` (criteria 1, 2, 13 to 16, 18, 19, 26): a hand-written
//! `LightBurn` project opened end to end in one step, with its laser page and operations.

use curvyo_document_core::{Length, OperationSnapshot};

use super::Session;
use super::image_import::ImportOutcome;

fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/../curvyo-laser-core/tests/fixtures/lbrn2/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn session() -> Session {
    let mut s = Session::new(179_001);
    s.resize_viewport(1200.0, 800.0);
    s
}

fn import(s: &mut Session, name: &str) -> ImportOutcome {
    s.import_begin(None);
    s.import_add(&fixture(name), name);
    s.import_finish(false)
}

/// The operations of the active page.
fn operations(s: &Session) -> Vec<OperationSnapshot> {
    let page = s.active_page();
    let manufacturing = page.kind.manufacturing().expect("a laser page");
    s.document.operations(manufacturing).unwrap()
}

fn main_number(op: &OperationSnapshot, key: &str) -> f64 {
    op.settings.as_ref().unwrap()["main"][key].as_f64().unwrap()
}

#[test]
fn criteria_2_14_16_a_project_is_one_step_with_a_page_and_operations_in_layer_order() {
    let mut s = session();
    let (pages, history) = (s.document.pages().len(), s.history_len());
    let outcome = import(&mut s, "two_layers.lbrn2");
    assert_eq!((outcome.imported, outcome.error.as_str()), (2, ""));
    assert_eq!(outcome.report, "", "a clean import says nothing");
    assert_eq!(outcome.notice, "");
    assert_eq!(s.history_len(), history + 1);
    assert!(s.history_rows_json(0, 1).contains("Import LightBurn file"));
    assert_eq!(s.document.pages().len(), pages + 1);
    let page = s.active_page();
    assert_eq!(
        (page.size.width, page.size.height),
        (Length::from_mm(400.0), Length::from_mm(300.0))
    );
    let ops = operations(&s);
    let names: Vec<(&str, Option<&str>)> = ops
        .iter()
        .map(|o| (o.name.as_str(), o.kind.as_deref()))
        .collect();
    assert_eq!(names, [("C00", Some("cut")), ("C01", Some("engrave"))]);
    assert_eq!(main_number(&ops[0], "speed_mm_min"), 1200.0);
    assert_eq!(main_number(&ops[0], "power_pct"), 80.0);
    assert_eq!(main_number(&ops[0], "passes"), 2.0);
    assert_eq!(main_number(&ops[1], "interval_mm"), 0.1);
    assert!(ops.iter().all(|o| o.members.len() == 1 && o.output));
    assert!(ops[0].settings.as_ref().unwrap().get("material").is_none());
}

/// `specs/x0k2-continue-job` criterion 35: a page the import makes has the Reference marks on, inside
/// the import's one step.
#[test]
fn x0k2_c35_a_page_made_by_the_import_has_the_reference_marks_on_in_the_same_step() {
    let mut s = session();
    let history = s.history_len();
    import(&mut s, "two_layers.lbrn2");
    assert_eq!(s.history_len(), history + 1, "no second step for the marks");
    let group: serde_json::Value = serde_json::from_str(&s.output_group_json()).unwrap();
    assert_eq!(group["referenceMarks"]["on"], true, "{group}");
}

#[test]
fn criterion_2_undo_removes_the_page_the_objects_and_the_operations() {
    let mut s = session();
    let pages = s.document.pages().len();
    import(&mut s, "two_layers.lbrn2");
    s.undo();
    assert_eq!(s.document.pages().len(), pages);
    assert_eq!(s.document.manufacturings().len(), 0);
}

#[test]
fn criteria_15_18_score_offset_fill_and_output_off_with_their_report() {
    let mut s = session();
    let outcome = import(&mut s, "layer_modes.lbrn2");
    let ops = operations(&s);
    let summary: Vec<(&str, Option<&str>, bool)> = ops
        .iter()
        .map(|o| (o.name.as_str(), o.kind.as_deref(), o.output))
        .collect();
    assert_eq!(
        summary,
        [
            ("Score lines", Some("score"), true),
            ("C04", Some("engrave"), false),
            ("C05", Some("cut"), true),
        ]
    );
    assert_eq!(
        outcome.report,
        "Offset Fill read as Fill: C04.\nMin power dropped on 1 layer.\n\
         Speed or power limited to the machine on 1 layer."
    );
}

#[test]
fn criterion_19_the_page_takes_the_selected_machine_and_reports_another_work_area() {
    let mut s = session();
    let outcome = import(&mut s, "nested_groups.lbrn2");
    assert!(
        outcome
            .report
            .contains("Work area differs: file 300 x 200 mm, machine 400 x 300 mm."),
        "{}",
        outcome.report
    );
    let page = s.active_page();
    assert_eq!(page.size.width, Length::from_mm(300.0));
}

#[test]
fn criteria_1_13_a_refused_file_changes_nothing_and_names_its_fault() {
    for (name, sentence) in [
        (
            "damaged_truncated.lbrn2",
            "damaged_truncated.lbrn2 is damaged at line 6: the file ends too early. Nothing was \
             changed.",
        ),
        (
            "not_lightburn.lbrn2",
            "not_lightburn.lbrn2 is not a LightBurn project. Nothing was changed.",
        ),
    ] {
        let mut s = session();
        let (pages, history) = (s.document.pages().len(), s.history_len());
        let outcome = import(&mut s, name);
        assert_eq!(outcome.error, sentence);
        assert_eq!(outcome.imported, 0);
        assert_eq!(
            (s.document.pages().len(), s.history_len()),
            (pages, history)
        );
    }
}
