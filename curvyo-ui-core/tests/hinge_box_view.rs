//! The hinge box in the shell (`specs/0167-hinge-box` criteria 1 to 3 and 13, ADR 0106 decision
//! 9): the rows per hinge, hidden values kept across a switch, the angle clamp's notice, the
//! parts the Parts group lists with their names.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, Length, NodeId, Point};
use curvyo_extension_core::{Degrees, ParamValue, StoredParams};
use curvyo_ui_core::ExtensionSettings;
use curvyo_ui_core::instance;

const HINGE_BOX: &str = "curvyo.generators/hinge-box";

fn placed() -> (Document, NodeId, ExtensionSettings) {
    let document = Document::new(1);
    let settings = ExtensionSettings::default();
    let id = instance::place(&document, &settings, HINGE_BOX, Point::new(50.0, 40.0)).unwrap();
    // The shell tests below read the Pin's parts; In wall is the default hinge.
    let pin = ParamValue::Choice("pin".into());
    instance::change_value(&document, &settings, id, "hinge", &pin).unwrap();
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
    let none = StoredParams::new();
    assert_eq!(instance::part_name(HINGE_BOX, &none, "base"), None);
    assert_eq!(
        instance::part_name("curvyo.generators/rounded-box", &none, "base"),
        Some("Inner base")
    );
    assert_eq!(
        instance::part_name("curvyo.generators/box", &none, "lid"),
        None
    );
}

/// The names of the parts of a box hinged on `side` (UX notes §13.4).
fn names_on(side: &str) -> Vec<&'static str> {
    let (document, id, settings) = placed();
    instance::change_value(
        &document,
        &settings,
        id,
        "hinge_side",
        &ParamValue::Choice(side.into()),
    )
    .unwrap();
    let view = instance::view(&settings, &document.generated(id).unwrap());
    view.parts.iter().map(|part| part.name).collect()
}

#[test]
fn the_walls_are_named_by_position_and_numbered_by_role() {
    let tail = |a: &'static str, b: &'static str| {
        [
            format!("{a} bearing"),
            format!("{b} bearing"),
            format!("{a} disc"),
            format!("{b} disc"),
        ]
    };
    for (side, walls, small) in [
        (
            "back",
            ["Front", "Back", "Left side", "Right side"],
            tail("Left", "Right"),
        ),
        (
            "front",
            ["Back", "Front", "Left side", "Right side"],
            tail("Left", "Right"),
        ),
        (
            "left",
            ["Right side", "Left side", "Front", "Back"],
            tail("Front", "Back"),
        ),
        (
            "right",
            ["Left side", "Right side", "Front", "Back"],
            tail("Front", "Back"),
        ),
    ] {
        let names = names_on(side);
        assert_eq!(names[..2], ["Lid", "Bottom"], "{side}");
        assert_eq!(names[2..6], walls, "{side}");
        assert_eq!(names[6], "Seat frame", "{side}");
        assert_eq!(names[7..], small, "{side}");
    }
}

#[test]
fn an_unknown_side_is_named_as_back() {
    let mut params = StoredParams::new();
    params.insert(
        "hinge_side".to_owned(),
        ParamValue::Choice("top".into()).to_stored(),
    );
    assert_eq!(
        instance::part_name(HINGE_BOX, &params, "front"),
        Some("Front")
    );
    assert_eq!(
        instance::part_name(HINGE_BOX, &params, "bearing-left"),
        Some("Left bearing")
    );
}

/// `0167` criteria 34 and 35 (UX notes §16.1, §16.3): In wall shows the Pin's rows and lists
/// the discs as parts 8 and 9, named by position.
#[test]
fn in_wall_shows_the_pin_rows_and_lists_the_discs_without_bearings() {
    let (document, id, settings) = placed();
    let pin = keys(&document, id, &settings);
    let wall = ParamValue::Choice("wall".into());
    instance::change_value(&document, &settings, id, "hinge", &wall).unwrap();
    // The Pin's rows, but no Opening angle: In wall opens freely (Frage 484 A).
    let expected: Vec<&str> = pin
        .iter()
        .copied()
        .filter(|k| *k != "hinge_angle")
        .collect();
    assert_eq!(keys(&document, id, &settings), expected);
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
            "Left disc",
            "Right disc"
        ]
    );
    let left = ParamValue::Choice("left".into());
    instance::change_value(&document, &settings, id, "hinge_side", &left).unwrap();
    let view = instance::view(&settings, &document.generated(id).unwrap());
    let names: Vec<&str> = view.parts.iter().map(|part| part.name).collect();
    assert_eq!(names[7..], ["Front disc", "Back disc"]);
}
