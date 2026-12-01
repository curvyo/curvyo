//! Session tests of `specs/0160-embroidery` slice 10 (criteria 118, 126): the Output format pick
//! on an own embroidery machine, one step, and the page's Output group and Export job file
//! following it.

use curvyo_document_core::{Point, RectBounds};
use curvyo_embroidery_core::W6_EU7;
use serde_json::Value;

use super::super::Session;
use super::super::machines::FieldKind;

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.embroidery_view_json()).unwrap()
}

/// The Output field of machine `id` in the Machines tab.
fn output(s: &Session, id: &str) -> super::super::machines::MachineFieldView {
    let view = s.machines_view();
    let section = view
        .sections
        .iter()
        .find(|x| x.family == "embroidery")
        .unwrap();
    let row = section.rows.iter().find(|r| r.id == id).unwrap();
    row.fields
        .iter()
        .find(|f| f.key == "output")
        .unwrap()
        .clone()
}

fn line2(s: &Session, id: &str) -> String {
    let view = s.machines_view();
    let section = view
        .sections
        .iter()
        .find(|x| x.family == "embroidery")
        .unwrap();
    section
        .rows
        .iter()
        .find(|r| r.id == id)
        .unwrap()
        .line2
        .clone()
}

#[test]
fn criterion_118_an_own_machine_picks_pes_and_the_page_exports_it() {
    let mut s = Session::new(160_118);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    let builtin = output(&s, W6_EU7.id);
    assert_eq!(
        (builtin.kind, builtin.value.as_str()),
        (FieldKind::Text, "DST")
    );
    let id = s.duplicate_machine(W6_EU7.id, [6; 16], 1).unwrap();
    s.rename_machine(&id, "My EU7", 2);
    assert!(s.pick_embroidery_profile(&id));
    let pick = output(&s, &id);
    assert_eq!((pick.kind, pick.value.as_str()), (FieldKind::Pick, "dst"));
    let rows: Vec<(&str, &str)> = pick
        .rows
        .as_ref()
        .unwrap()
        .iter()
        .map(|r| (r.name, r.detail))
        .collect();
    assert_eq!(
        rows,
        [
            ("DST", "Tajima"),
            ("JEF", "Janome"),
            ("EXP", "Melco"),
            ("PES", "Brother"),
            ("VP3", "Pfaff"),
            ("XXX", "Singer"),
            ("U01", "Barudan")
        ]
    );
    let steps = s.undo_len();
    assert!(s.set_machine_value(&id, "output", "pes", 3).is_ok());
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert!(s.follow_machine(), "Update pages");
    assert_eq!(output(&s, &id).value, "pes");
    assert_eq!(line2(&s, &id), "150 × 250 mm · PES");
    assert_eq!(view(&s)["machineLine"], "My EU7 · PES");
    assert!(s.set_machine_value(&id, "output", "hus", 4).is_err());

    let c = s.active_embroidery().unwrap().centre();
    let square = s.document.create_rect(RectBounds::from_corners(
        Point::new(c.x - 10.0, c.y - 10.0),
        Point::new(c.x + 10.0, c.y + 10.0),
    ));
    s.selection.set(&[square]);
    s.press_embroidery_kind("running", false).unwrap();
    let export = s.embroidery_export().unwrap();
    assert_eq!((export.extension, export.file_type), ("pes", "Brother PES"));
    assert_eq!(&export.bytes[..8], b"#PES0001");
}

/// Criteria 128, 129: VP3, XXX and U01 export with their names and types; VP3 names its thread
/// after the operation.
#[test]
fn criterion_128_vp3_xxx_and_u01_export_with_their_names_and_types() {
    let mut s = Session::new(160_128);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    let id = s.duplicate_machine(W6_EU7.id, [7; 16], 1).unwrap();
    assert!(s.pick_embroidery_profile(&id));
    let c = s.active_embroidery().unwrap().centre();
    let square = s.document.create_rect(RectBounds::from_corners(
        Point::new(c.x - 10.0, c.y - 10.0),
        Point::new(c.x + 10.0, c.y + 10.0),
    ));
    s.selection.set(&[square]);
    s.press_embroidery_kind("running", false).unwrap();
    for (n, (key, file_type)) in [
        ("vp3", "Pfaff VP3"),
        ("xxx", "Singer XXX"),
        ("u01", "Barudan U01"),
    ]
    .into_iter()
    .enumerate()
    {
        let at = 10 + i64::try_from(n).unwrap();
        assert!(s.set_machine_value(&id, "output", key, at).is_ok());
        assert!(s.follow_machine(), "Update pages");
        let export = s.embroidery_export().unwrap();
        assert_eq!((export.extension, export.file_type), (key, file_type));
        assert_eq!(s.embroidery_export().unwrap(), export, "byte-identical");
        if key == "vp3" {
            assert_eq!(&export.bytes[..6], b"%vsm%\0");
            let op = view(&s)["operations"][0]["name"]
                .as_str()
                .unwrap()
                .to_owned();
            let mut name = u16::try_from(op.len()).unwrap().to_be_bytes().to_vec();
            name.extend(op.as_bytes());
            assert!(
                export.bytes.windows(name.len()).any(|w| w == name),
                "the thread is named {op}"
            );
        }
    }
}
