//! Session tests of the Material for all operations pick (`specs/0150` criteria 30 to 34).

use curvyo_document_core::NodeId;

use super::super::Session;
use super::tests::{laser_with_two, ops, undo_label};

const SEED: [u8; 16] = [9; 16];

fn random(n: u8) -> [u8; 16] {
    let mut bytes = SEED;
    bytes[0] = n;
    bytes
}

/// A material with the given set kinds for the page's laser.
fn material(s: &mut Session, name: &str, kinds: &[&str], n: u8) -> String {
    let id = s.add_material(name, 3.0, &random(n)).unwrap();
    let laser = s.active_profile_id().unwrap();
    for (at, kind) in kinds.iter().enumerate() {
        let salt = n * 10 + u8::try_from(at).unwrap();
        s.add_material_set(&id, &laser, kind, &random(salt))
            .unwrap();
    }
    id
}

fn linked(s: &Session, op: NodeId) -> Option<String> {
    let stored = ops(s).into_iter().find(|o| o.id == op)?.settings?;
    stored["material"]["id"].as_str().map(str::to_owned)
}

fn default_register(s: &Session) -> Option<serde_json::Value> {
    s.active_manufacturing()?
        .process_values
        .get("x.curvyo.laser.default_material")
        .cloned()
}

/// Criterion 30: the pick is part of the view of every laser page, empty or not, and shows Own
/// numbers while nothing is linked.
#[test]
fn criterion_30_the_pick_is_in_the_view_also_without_operations() {
    let (mut s, _, _) = laser_with_two();
    let empty = s.operations_view().unwrap().all_material.unwrap();
    assert_eq!((empty.id, empty.name, empty.mixed), (None, None, false));
    s.add_test_operation("cut").unwrap();
    assert!(s.operations_view().unwrap().all_material.is_some());
}

/// Criterion 31: the material goes on every operation that can take it, typed numbers go, in one
/// step "Use material for all operations", and one undo restores all numbers.
#[test]
fn criterion_31_one_step_for_every_operation_and_one_undo() {
    let (mut s, _, _) = laser_with_two();
    let birch = material(&mut s, "Birch", &["cut", "engrave"], 1);
    let cut = s.add_test_operation("cut").unwrap();
    let engrave = s.add_test_operation("engrave").unwrap();
    assert_eq!(
        s.edit_operation_setting(cut, "main", "power", 70.0),
        Ok(true)
    );
    let before: Vec<_> = ops(&s).into_iter().map(|o| o.settings).collect();
    let steps = s.undo_len();
    assert!(s.use_material_on_all(Some(&birch)));
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert_eq!(undo_label(&mut s), "Use material for all operations");
    assert_eq!(linked(&s, cut).as_deref(), Some(birch.as_str()));
    assert_eq!(linked(&s, engrave).as_deref(), Some(birch.as_str()));
    let stored = ops(&s).into_iter().find(|o| o.id == cut).unwrap().settings;
    assert!(
        stored.unwrap().get("overrides").is_none(),
        "typed numbers go"
    );
    let _ = s.undo();
    let after: Vec<_> = ops(&s).into_iter().map(|o| o.settings).collect();
    assert_eq!(after, before, "Ctrl+Z restores every operation");
    assert_eq!(default_register(&s), None, "and the default");
}

/// Criterion 32: an operation whose kind the material has no set for stays as it is, the others
/// take it, no notice is set, and the pick then reads Mixed with the material it cannot give
/// nobody shown disabled.
#[test]
fn criterion_32_an_operation_without_a_set_is_left_without_a_notice() {
    let (mut s, _, _) = laser_with_two();
    let cut_only = material(&mut s, "Cut only", &["cut"], 2);
    let none = material(&mut s, "Empty", &[], 3);
    let cut = s.add_test_operation("cut").unwrap();
    let engrave = s.add_test_operation("engrave").unwrap();
    let engrave_before = ops(&s)
        .into_iter()
        .find(|o| o.id == engrave)
        .unwrap()
        .settings;
    assert!(s.use_material_on_all(Some(&cut_only)));
    assert_eq!(s.operations_notice(), None);
    assert_eq!(linked(&s, cut).as_deref(), Some(cut_only.as_str()));
    assert_eq!(
        ops(&s)
            .into_iter()
            .find(|o| o.id == engrave)
            .unwrap()
            .settings,
        engrave_before
    );
    let view = s.operations_view().unwrap().all_material.unwrap();
    assert!(view.mixed);
    // A material no operation can take is disabled with a reason; this one stays enabled.
    assert_eq!(view.disabled.len(), 1);
    assert_eq!(view.disabled[0].id, none);
    assert_eq!(view.disabled[0].reason, "No matching set");
}

/// Criterion 33: the pick shows the one material, Mixed, or Own numbers (none), and only that.
#[test]
fn criterion_33_the_value_is_derived_from_the_operations() {
    let (mut s, _, _) = laser_with_two();
    let birch = material(&mut s, "Birch", &["cut", "engrave"], 4);
    let cut = s.add_test_operation("cut").unwrap();
    s.add_test_operation("engrave").unwrap();
    let view = |s: &Session| s.operations_view().unwrap().all_material.unwrap();
    let none = view(&s);
    assert_eq!((none.id, none.name, none.mixed), (None, None, false));
    assert!(s.use_material_on(&[cut], &birch));
    assert!(view(&s).mixed, "one linked, one own: Mixed");
    assert!(s.use_material_on_all(Some(&birch)));
    let one = view(&s);
    assert_eq!(one.id.as_deref(), Some(birch.as_str()));
    assert_eq!(one.name.as_deref(), Some("Birch"));
    assert!(!one.mixed);
    assert!(s.use_material_on_all(None));
    let own = view(&s);
    assert_eq!((own.id, own.name, own.mixed), (None, None, false));
}

/// Criterion 34: the choice is the page's default material that an operation added later takes
/// (when it has a set for the kind); Own numbers clears it; undo returns it with the operations.
#[test]
fn criterion_34_the_choice_is_the_default_of_operations_added_later() {
    let (mut s, a, _) = laser_with_two();
    let birch = material(&mut s, "Birch", &["cut"], 5);
    assert!(
        s.use_material_on_all(Some(&birch)),
        "also with no operation"
    );
    assert_eq!(default_register(&s), Some(serde_json::json!(birch)));
    let shown = s.operations_view().unwrap().all_material.unwrap();
    assert_eq!(
        shown.id.as_deref(),
        Some(birch.as_str()),
        "empty page shows the default"
    );

    s.selection.set(&[a]);
    let cut = s.press_operation_kind("cut", false).unwrap();
    assert_eq!(linked(&s, cut).as_deref(), Some(birch.as_str()));
    let score = s.press_operation_kind("score", false).unwrap();
    assert_eq!(
        linked(&s, score),
        None,
        "no Score set: the machine defaults"
    );
    assert!(
        ops(&s)
            .into_iter()
            .find(|o| o.id == score)
            .unwrap()
            .settings
            .is_some(),
        "and still numbers of its own"
    );

    assert!(s.use_material_on_all(None));
    assert_eq!(undo_label(&mut s), "Use own numbers for all operations");
    assert_eq!(default_register(&s), None, "Own numbers clears the default");
    let engrave = s.press_operation_kind("engrave", false).unwrap();
    assert_eq!(linked(&s, engrave), None);
}
