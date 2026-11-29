//! The hinge box in the shell (`specs/0167-hinge-box` criteria 1 to 3 and 13, ADR 0106 decision
//! 9): the rows per hinge, hidden values kept across a switch, the angle clamp's notice, the
//! parts the Parts group lists with their names.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, Length, NodeId, Point};
use curvyo_extension_core::{Degrees, ParamValue};
use curvyo_ui_core::ExtensionSettings;
use curvyo_ui_core::instance;

const HINGE_BOX: &str = "curvyo.generators/hinge-box";

fn placed() -> (Document, NodeId, ExtensionSettings) {
    let document = Document::new(1);
    let settings = ExtensionSettings::default();
    let id = instance::place(&document, &settings, HINGE_BOX, Point::new(50.0, 40.0)).unwrap();
    (document, id, settings)
}

fn keys(document: &Document, id: NodeId, settings: &ExtensionSettings) -> Vec<&'static str> {
    instance::view(settings, &document.generated(id).unwrap())
        .rows
        .iter()
        .map(|row| row.param.key)
        .collect()
}

#[test]
fn pin_hides_the_band_rows_and_a_switch_keeps_their_values() {
    let (document, id, settings) = placed();
    let pin = keys(&document, id, &settings);
    assert!(pin.contains(&"hinge") && pin.contains(&"hinge_angle"));
    for hidden in [
        "hinge_radius",
        "slit_pattern",
        "slit_width",
        "slit_spacing",
        "slit_rows",
    ] {
        assert!(!pin.contains(&hidden), "{hidden} hidden for Pin");
    }
    let band = ParamValue::Choice("band".into());
    instance::change_value(&document, &settings, id, "hinge", &band).unwrap();
    let rows = keys(&document, id, &settings);
    for shown in [
        "hinge_radius",
        "slit_pattern",
        "slit_width",
        "slit_spacing",
        "slit_rows",
    ] {
        assert!(rows.contains(&shown), "{shown} shown for Band");
    }
    let view = instance::view(&settings, &document.generated(id).unwrap());
    let radius = view
        .rows
        .iter()
        .find(|r| r.param.key == "hinge_radius")
        .unwrap();
    assert_eq!(radius.used, Some(ParamValue::Length(Length::from_mm(9.0))));
    let own = ParamValue::Length(Length::from_mm(12.0));
    instance::change_value(&document, &settings, id, "hinge_radius", &own).unwrap();
    let pin_again = ParamValue::Choice("pin".into());
    instance::change_value(&document, &settings, id, "hinge", &pin_again).unwrap();
    instance::change_value(&document, &settings, id, "hinge", &band).unwrap();
    let record = document.generated(id).unwrap().record;
    assert_eq!(
        ParamValue::from_stored(&record.params["hinge_radius"]),
        Some(own)
    );
}

#[test]
fn the_pin_angle_clamp_names_opening_angle_and_its_limit() {
    let (document, id, settings) = placed();
    let notice = instance::change_value(
        &document,
        &settings,
        id,
        "hinge_angle",
        &ParamValue::Angle(Degrees(170.0)),
    )
    .unwrap();
    let text = format!("{notice:?}");
    assert!(
        text.contains("Opening angle set to 150")
            && text.contains("the most this hinge box allows"),
        "{text}"
    );
}

#[test]
fn the_parts_group_lists_every_part_by_its_name() {
    let (document, id, settings) = placed();
    let view = instance::view(&settings, &document.generated(id).unwrap());
    let names: Vec<&str> = view.parts.iter().map(|part| part.name).collect();
    assert_eq!(
        names,
        [
            "Lid",
            "Bottom",
            "Front",
            "Back",
            "Left side",
            "Right side",
            "Seat frame",
            "Left bearing",
            "Right bearing",
            "Left disc",
            "Right disc"
        ]
    );
    assert_eq!(instance::part_name(HINGE_BOX, "base"), None);
    assert_eq!(
        instance::part_name("curvyo.generators/rounded-box", "base"),
        Some("Inner base")
    );
    assert_eq!(instance::part_name("curvyo.generators/box", "lid"), None);
}
