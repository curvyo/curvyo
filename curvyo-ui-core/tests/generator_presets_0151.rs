//! Generator presets in core (`specs/0151-generator-ui-polish` slice 3, ADR 0105): the record
//! text and its goldens, the version tolerance of apply, update and the content rule, the name
//! rules and the list.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_extension_core::{Param, ParamKind, ParamValue, StoredParams};
use curvyo_laser_core::{LibraryWrite, RecordMerge};
use curvyo_ui_core::ExtensionSettings;
use curvyo_ui_core::instance;
use curvyo_ui_core::preset_library::{PresetLibrary, PresetRefusal};
use curvyo_ui_core::preset_record::{
    NameRefusal, Preset, PresetReadError, generator_of, merge_preset_record, read_preset,
    write_preset,
};
use curvyo_ui_core::preset_values::{
    apply_params, changed_notice, holds_content, save_params, summary_line, update_params,
};

const BOX: &str = "curvyo.generators/box";
const GEAR: &str = "curvyo.generators/gear";
const QR: &str = "curvyo.codes/qr";
const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
const OTHER: &str = "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c";
const THIRD: &str = "5d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875";
const MARKER: &str = "ZQX-CODE-7731";

fn schema(kind: &str) -> Vec<Param> {
    let settings = ExtensionSettings::default();
    instance::find_kind(&settings, kind).unwrap().kind.schema()
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/generator_presets")
        .join(name)
}

fn golden(name: &str, text: &str) {
    let path = fixture(name);
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        text,
        "{name} differs"
    );
}

fn preset(kind: &str, name: &str, params: StoredParams) -> Preset {
    Preset {
        id: ID.to_owned(),
        generator: kind.to_owned(),
        name: name.to_owned(),
        modified: 1_765_000_000_000,
        params,
    }
}

fn qr_params(content: &str) -> StoredParams {
    let schema = schema(QR);
    let mut params = Param::defaults(&schema);
    params.insert(
        "content".to_owned(),
        ParamValue::Text(content.to_owned()).to_stored(),
    );
    params
}

fn file() -> String {
    format!("{ID}.json")
}

/// Criteria 19, 24 and 28: the goldens of a box, a QR with and without its content; each reads
/// back to the same preset and writes the same bytes.
#[test]
fn golden_preset_records_v1() {
    let box_schema = schema(BOX);
    let mut box_values = Param::defaults(&box_schema);
    box_values.insert(
        "thickness".to_owned(),
        ParamValue::Length(curvyo_document_core::Length::from_mm(3.0)).to_stored(),
    );
    // The record was written with the Box's former 100 mm default; a stored value stays
    // (`0167` criterion 31), so the golden keeps it.
    box_values.insert(
        "inner_width".to_owned(),
        ParamValue::Length(curvyo_document_core::Length::from_mm(100.0)).to_stored(),
    );
    let boxed = preset(
        BOX,
        "Box 3 mm plywood",
        save_params(&box_schema, &box_values, true),
    );
    let qr_schema = schema(QR);
    let with = preset(
        QR,
        "Wi-Fi",
        save_params(&qr_schema, &qr_params(MARKER), true),
    );
    let without = preset(
        QR,
        "QR settings",
        save_params(&qr_schema, &qr_params(MARKER), false),
    );
    for (name, value) in [
        ("box_v1.json", &boxed),
        ("qr_with_content_v1.json", &with),
        ("qr_without_content_v1.json", &without),
    ] {
        let text = write_preset(value);
        golden(name, &text);
        assert_eq!(read_preset(&file(), &text).as_ref(), Ok(value), "{name}");
    }
    assert!(write_preset(&with).contains(MARKER));
    assert!(!write_preset(&without).contains(MARKER));
    assert!(holds_content(&qr_schema, &with.params));
    assert!(!holds_content(&qr_schema, &without.params));
}

/// Criteria 20 and 24: a record of an unknown kind reads (it is listed disabled by the session);
/// a newer format and a damaged text do not read, and their kind is still found for the row.
#[test]
fn unknown_newer_and_damaged_records() {
    let unknown = std::fs::read_to_string(fixture("unknown_kind_v1.json")).unwrap();
    let read = read_preset(&file(), &unknown).unwrap();
    assert_eq!(read.generator, "curvyo.future/spring");
    assert!(instance::find_kind(&ExtensionSettings::default(), &read.generator).is_none());

    let newer = std::fs::read_to_string(fixture("newer_format_v2.json")).unwrap();
    assert_eq!(read_preset(&file(), &newer), Err(PresetReadError::Newer));
    assert_eq!(generator_of(&newer).as_deref(), Some(GEAR));

    let damaged = std::fs::read_to_string(fixture("damaged.json")).unwrap();
    assert_eq!(
        read_preset(&file(), &damaged),
        Err(PresetReadError::Damaged)
    );

    // Kept verbatim: the library holds the exact text and never rewrites it.
    let library = PresetLibrary::load(&[
        (file(), newer.clone()),
        (format!("{OTHER}.json"), damaged.clone()),
        ("not-a-record.json".to_owned(), "{}".to_owned()),
    ]);
    assert_eq!(library.len(), 2);
    assert_eq!(library.get(ID).unwrap().text, newer);
    assert_eq!(library.get(OTHER).unwrap().text, damaged);
    assert_eq!(library.of_kind(GEAR).len(), 0);
}

/// ADR 0105 decision 3: apply starts from the new-object values; an added key takes the
/// new-object value, a removed key is ignored, a narrowed range is clamped, a removed choice
/// falls back, each counted for the notice; the same preset gives the same values everywhere.
#[test]
fn apply_tolerates_added_removed_and_narrowed_keys() {
    let gear = schema(GEAR);
    let mut stored = save_params(&gear, &Param::defaults(&gear), true);
    // A key a newer build wrote; a value over today's range; the pitch key removed (added later).
    stored.insert("future_key".to_owned(), serde_json::json!({"count": 3}));
    stored.insert("teeth".to_owned(), serde_json::json!({"count": 500}));
    stored.remove("pitch_diameter");
    let applied = apply_params(&gear, &stored, &StoredParams::new());
    assert!(!applied.params.contains_key("future_key"));
    let teeth = gear.iter().find(|p| p.key == "teeth").unwrap();
    assert_eq!(teeth.read(&applied.params), ParamValue::Count(200));
    let defaults = Param::defaults(&gear);
    assert_eq!(
        applied.params.get("pitch_diameter"),
        defaults.get("pitch_diameter")
    );
    assert_eq!(applied.changed.len(), 1);
    assert_eq!(
        changed_notice(&gear, &applied.changed).as_deref(),
        Some("Teeth limited to 200.")
    );
    // A choice that is gone and a mistyped value fall back and count.
    let with_choice = gear
        .iter()
        .find(|p| matches!(p.kind, ParamKind::Choice { .. }));
    if let Some(choice) = with_choice {
        stored.insert(choice.key.to_owned(), serde_json::json!({"choice": "gone"}));
        let again = apply_params(&gear, &stored, &StoredParams::new());
        assert_eq!(again.changed.len(), 2);
        assert_eq!(
            changed_notice(&gear, &again.changed).as_deref(),
            Some("2 values of this preset were changed to fit.")
        );
    }
    // Deterministic: the same preset on another target gives the same values.
    let other_target = Param::defaults(&gear);
    assert_eq!(
        apply_params(&gear, &stored, &other_target).params,
        apply_params(&gear, &stored, &StoredParams::new()).params
    );
}

/// Criteria 21 and 28 (Frage 465 A): a preset saved without content keeps the target's content;
/// one with content writes it.
#[test]
fn a_preset_without_content_keeps_the_targets_content() {
    let qr = schema(QR);
    let without = save_params(&qr, &qr_params(MARKER), false);
    let target = qr_params("target text");
    let applied = apply_params(&qr, &without, &target);
    assert_eq!(
        applied.params.get("content"),
        Some(&ParamValue::Text("target text".to_owned()).to_stored())
    );
    let with = save_params(&qr, &qr_params(MARKER), true);
    let applied = apply_params(&qr, &with, &target);
    assert_eq!(
        applied.params.get("content"),
        Some(&ParamValue::Text(MARKER.to_owned()).to_stored())
    );
    assert_eq!(applied.changed, Vec::new());
}

/// Criterion 23, ADR 0105 decision 3: Update writes the block's values, keeps the keys this
/// schema does not know, and adds content only when "Keep the content" is ticked.
#[test]
fn update_keeps_unknown_keys_and_the_content_rule() {
    let qr = schema(QR);
    let mut old = save_params(&qr, &qr_params("old"), false);
    old.insert("future_key".to_owned(), serde_json::json!({"on": true}));
    let current = qr_params(MARKER);
    let kept = update_params(&qr, &current, &old, false);
    assert_eq!(
        kept.get("future_key"),
        Some(&serde_json::json!({"on": true}))
    );
    assert!(!kept.contains_key("content"));
    let ticked = update_params(&qr, &current, &old, true);
    assert_eq!(
        ticked.get("content"),
        Some(&ParamValue::Text(MARKER.to_owned()).to_stored())
    );
}

/// Criterion 19: an outline (the path box's source) is never saved.
#[test]
fn an_outline_is_never_saved() {
    let path_box = schema("curvyo.generators/path-box");
    let outline = path_box
        .iter()
        .find(|p| matches!(p.kind, ParamKind::Path))
        .expect("the path box has an outline");
    let mut current = Param::defaults(&path_box);
    current.insert(
        outline.key.to_owned(),
        serde_json::json!({"path": [0.0, 0.0]}),
    );
    assert!(!save_params(&path_box, &current, true).contains_key(outline.key));
}

/// Criteria 19 and 23: names per kind, the automatic name rule, the record limit, a merge by
/// the newest `modified`, rename and update raise `modified`, delete is a host removal.
#[test]
fn the_library_saves_renames_updates_and_deletes() {
    let gear = schema(GEAR);
    let mut library = PresetLibrary::default();
    let write = library
        .save(
            ID,
            GEAR,
            "Gear",
            None,
            save_params(&gear, &Param::defaults(&gear), true),
            10,
        )
        .unwrap();
    assert!(matches!(write, LibraryWrite::Write { ref id, .. } if id == ID));
    assert_eq!(library.preset(ID).unwrap().name, "Gear preset");
    library
        .save(OTHER, GEAR, "Gear", None, StoredParams::new(), 11)
        .unwrap();
    assert_eq!(library.preset(OTHER).unwrap().name, "Gear preset 2");
    assert_eq!(
        library.save(
            THIRD,
            GEAR,
            "Gear",
            Some("Gear preset"),
            StoredParams::new(),
            12
        ),
        Err(PresetRefusal::Name(NameRefusal::Taken))
    );
    // Another kind may use the name.
    library
        .save(
            THIRD,
            BOX,
            "Box",
            Some("Gear preset"),
            StoredParams::new(),
            12,
        )
        .unwrap();
    assert_eq!(
        library.rename(OTHER, "Gear preset", 13),
        Err(PresetRefusal::Name(NameRefusal::Taken))
    );
    library.rename(OTHER, "  Big gear ", 5).unwrap();
    let renamed = library.preset(OTHER).unwrap();
    assert_eq!(renamed.name, "Big gear");
    assert_eq!(renamed.modified, 12, "modified rises past the old one");
    let names: Vec<_> = library
        .of_kind(GEAR)
        .iter()
        .map(|p| p.name.clone())
        .collect();
    assert_eq!(names, ["Big gear", "Gear preset"]);
    let too_large = qr_params(&"x".repeat(70 * 1024));
    assert_eq!(
        library.update(ID, too_large, 20),
        Err(PresetRefusal::TooLarge)
    );
    assert_eq!(
        library.delete(ID),
        Some(LibraryWrite::Remove { id: ID.to_owned() })
    );
    assert!(library.preset(ID).is_none());
}

/// Criterion 27: the merge of two edits of one preset, newest `modified` wins.
#[test]
fn the_merge_keeps_the_newer_edit() {
    let mut a = preset(GEAR, "On A", StoredParams::new());
    let b = preset(GEAR, "On B", StoredParams::new());
    a.modified += 5;
    let (a, b) = (write_preset(&a), write_preset(&b));
    assert_eq!(
        merge_preset_record(ID, &a, Some(&b)),
        RecordMerge::IncomingWins {
            loser: Some(b.clone())
        }
    );
    let newer = std::fs::read_to_string(fixture("newer_format_v2.json")).unwrap();
    assert!(matches!(
        merge_preset_record(ID, &newer, Some(&b)),
        RecordMerge::SkipIncoming { .. }
    ));
}

/// UX notes P2.4: the row's second line names the content first, then what differs.
#[test]
fn the_summary_line_names_content_and_differences() {
    let qr = schema(QR);
    assert!(summary_line(&qr, &save_params(&qr, &qr_params(MARKER), true)).starts_with(MARKER));
    let gear = schema(GEAR);
    assert_eq!(
        summary_line(&gear, &save_params(&gear, &Param::defaults(&gear), true)),
        "Factory values"
    );
    let mut twelve = Param::defaults(&gear);
    twelve.insert("teeth".to_owned(), serde_json::json!({"count": 12}));
    assert!(summary_line(&gear, &twelve).contains("Teeth 12"));
}

/// Criterion 19: the 1,001st preset is refused with the reason.
#[test]
fn the_thousand_and_first_preset_is_refused() {
    let files: Vec<(String, String)> = (0..1000u32)
        .map(|n| {
            let mut bytes = [0u8; 16];
            bytes[..4].copy_from_slice(&n.to_be_bytes());
            let id = curvyo_laser_core::new_record_id(bytes);
            let mut value = preset(GEAR, &format!("Gear {n}"), StoredParams::new());
            value.id.clone_from(&id);
            (format!("{id}.json"), write_preset(&value))
        })
        .collect();
    let mut library = PresetLibrary::load(&files);
    assert_eq!(library.len(), 1000);
    let refusal = library
        .save(ID, GEAR, "Gear", None, StoredParams::new(), 1)
        .unwrap_err();
    assert_eq!(refusal, PresetRefusal::Full);
    assert_eq!(
        refusal.to_string(),
        "1,000 presets are the most that can be kept."
    );
}
