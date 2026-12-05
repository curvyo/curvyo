//! Slice 2 of `specs/0170-qr-studio` through the session: Wi-Fi, Contact and Location are typed forms
//! with one undo step per committed field, entry lists that are added and removed, a pasted position
//! that is one step, a card with every row that survives save and reopen, Import into the form, and
//! the preset row that starts without the content of a secret.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, Point, pack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const QR: &str = "curvyo.codes/qr";

fn session() -> Session {
    let mut session = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Generators);
    session.resize_viewport(1600.0, 900.0);
    session.set_generator_kind(QR);
    assert!(session.place_generated(200.0, 150.0));
    session.set_tool(Tool::Select);
    session
}

fn panel(session: &Session) -> Value {
    serde_json::from_str(&session.generated_panel_json()).unwrap()
}

fn row<'a>(panel: &'a Value, key: &str) -> &'a Value {
    panel["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["param"]["key"] == key)
        .unwrap_or_else(|| panic!("no row {key}"))
}

fn value<'a>(panel: &'a Value, key: &str) -> &'a Value {
    &row(panel, key)["value"]["value"]
}

fn undo_name(s: &mut Session) -> Option<String> {
    s.history_target_name(curvyo_document_core::Direction::Undo)
}

fn set(s: &mut Session, key: &str, value: &Value) {
    let answer = s.set_generated_value(key, &value.to_string());
    assert!(!answer.contains("error"), "{key}: {answer}");
}

fn marquee(s: &mut Session) {
    s.set_tool(Tool::Select);
    s.pointer_hover(Point::new(100.0, 50.0), false, false);
    s.pointer_down(Point::new(100.0, 50.0), false);
    s.pointer_hover(Point::new(300.0, 250.0), false, false);
    s.pointer_up(Point::new(300.0, 250.0), false, false);
    assert_eq!(s.selected_object_count(), 1);
}

fn payload(s: &Session) -> String {
    value(&panel(s), "content").as_str().unwrap().to_owned()
}

#[test]
fn a_wifi_code_is_one_step_per_field_masks_its_password_and_starts_its_preset_without_content() {
    let mut s = session();
    assert_eq!(
        serde_json::from_str::<Value>(&s.generator_presets_json()).unwrap()["keep_default"],
        true,
        "a URL code keeps its content by default"
    );
    set(&mut s, "content_type", &json!("wifi"));
    set(&mut s, "wifi_ssid", &json!("Cafe Bar"));
    set(&mut s, "wifi_password", &json!("hunter2hunter2"));
    assert_eq!(undo_name(&mut s).as_deref(), Some("QR code: Password"));
    set(&mut s, "wifi_security", &json!("sae"));
    assert_eq!(undo_name(&mut s).as_deref(), Some("QR code: Security"));
    set(&mut s, "wifi_hidden", &json!(true));
    assert_eq!(
        undo_name(&mut s).as_deref(),
        Some("QR code: Hidden network")
    );
    assert_eq!(
        payload(&s),
        "WIFI:T:SAE;S:Cafe Bar;P:hunter2hunter2;H:true;;"
    );
    let block = panel(&s);
    assert_eq!(block["content"]["sensitive"], true);
    assert_eq!(
        block["content"]["masked"],
        "WIFI:T:SAE;S:Cafe Bar;P:\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022};H:true;;"
    );
    let presets: Value = serde_json::from_str(&s.generator_presets_json()).unwrap();
    assert_eq!(
        presets["keep_default"], false,
        "Keep the content starts off (criterion 11b)"
    );
    for _ in 0..3 {
        s.undo();
    }
    assert_eq!(value(&panel(&s), "wifi_security"), "wpa");
    for _ in 0..3 {
        s.redo();
    }
    assert!(payload(&s).contains("T:SAE"));
    assert!(
        !undo_name(&mut s).unwrap().contains("hunter"),
        "no step name holds a value"
    );
}

fn phones(entries: &[(&str, &str)]) -> Value {
    Value::Array(
        entries
            .iter()
            .map(|(kind, number)| json!({"type": kind, "number": number}))
            .collect(),
    )
}

#[test]
fn an_entry_added_and_removed_is_one_undo_step_each_and_redo_brings_it_back() {
    let mut s = session();
    set(&mut s, "content_type", &json!("contact"));
    set(&mut s, "contact_family", &json!("Muster"));
    let steps = s.undo_len();
    set(&mut s, "contact_phones", &phones(&[("mobile", "+49 1")]));
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(undo_name(&mut s).as_deref(), Some("QR code: Phones"));
    set(
        &mut s,
        "contact_phones",
        &phones(&[("mobile", "+49 1"), ("work", "030 2")]),
    );
    assert_eq!(s.undo_len(), steps + 2);
    assert!(payload(&s).contains("TEL;TYPE=CELL,PREF:+49 1\r\nTEL;TYPE=WORK:030 2\r\n"));
    // Remove the first: the second becomes the only (not preferred-marked) entry.
    set(&mut s, "contact_phones", &phones(&[("work", "030 2")]));
    assert_eq!(s.undo_len(), steps + 3);
    assert!(payload(&s).contains("TEL;TYPE=WORK:030 2\r\n") && !payload(&s).contains("CELL"));
    s.undo();
    assert!(payload(&s).contains("TEL;TYPE=CELL,PREF:+49 1"));
    s.undo();
    s.undo();
    assert!(!payload(&s).contains("TEL"));
    s.redo();
    s.redo();
    s.redo();
    assert!(payload(&s).contains("TEL;TYPE=WORK:030 2\r\n") && !payload(&s).contains("CELL"));
}

#[test]
fn a_card_with_every_row_survives_save_and_reopen_in_both_versions() {
    for version in ["v3", "v4"] {
        let mut s = session();
        set(&mut s, "content_type", &json!("contact"));
        set(&mut s, "contact_format", &json!(version));
        for (key, text) in [
            ("contact_prefix", "Dr."),
            ("contact_given", "Maria"),
            ("contact_additional", "Anna"),
            ("contact_family", "M\u{fc}ller"),
            ("contact_suffix", "Jr."),
            ("contact_formatted", "Dr. Maria M."),
            ("contact_nickname", "Mia"),
            ("contact_organisation", "Curvyo"),
            ("contact_department", "R&D"),
            ("contact_title", "CTO"),
            ("contact_role", "Lead"),
            ("contact_note", "Zeile 1\nZeile 2"),
            ("contact_birthday", "17.05.1980"),
            ("contact_photo", "https://example.com/p.jpg"),
        ] {
            set(&mut s, key, &json!(text));
        }
        set(
            &mut s,
            "contact_phones",
            &phones(&[("mobile", "1"), ("home", "2")]),
        );
        set(
            &mut s,
            "contact_emails",
            &json!([{"type": "work", "address": "a@b.de"}]),
        );
        set(
            &mut s,
            "contact_addresses",
            &json!([{"type": "home", "street": "Weg 1", "city": "Berlin"}]),
        );
        set(
            &mut s,
            "contact_websites",
            &json!([{"url": "https://example.com"}]),
        );
        set(
            &mut s,
            "contact_social",
            &json!([{"type": "github", "profile": "mariam"}]),
        );
        let before = payload(&s);
        assert!(
            before.contains("X-SOCIALPROFILE;TYPE=github:https://github.com/mariam"),
            "{before}"
        );
        assert!(before.contains("FN:Dr. Maria M."));
        let drawn = s.draw_list().triangles.len();
        let mut reopened = Session::open(2, &s.pack("0.1.0").unwrap()).unwrap();
        marquee(&mut reopened);
        let block = panel(&reopened);
        assert_eq!(payload(&reopened), before, "{version}");
        assert_eq!(
            value(&block, "contact_birthday"),
            "1980-05-17",
            "written back as ISO"
        );
        assert_eq!(
            value(&block, "contact_phones")[1],
            json!({"type": "home", "number": "2"})
        );
        assert_eq!(value(&block, "contact_addresses")[0]["street"], "Weg 1");
        assert_eq!(value(&block, "contact_family"), "M\u{fc}ller");
        assert_eq!(reopened.draw_list().triangles.len(), drawn);
    }
}

#[test]
fn a_pasted_position_writes_both_fields_in_one_step_named_coordinates() {
    let mut s = session();
    set(&mut s, "content_type", &json!("location"));
    let before = s.undo_len();
    let answer = s.set_generated_values(r#"[["location_lat","52.52"],["location_lon","13.405"]]"#);
    assert!(answer.contains("\"written\":true"), "{answer}");
    assert_eq!(s.undo_len(), before + 1);
    assert_eq!(undo_name(&mut s).as_deref(), Some("QR code: Coordinates"));
    assert_eq!(payload(&s), "geo:52.52,13.405");
    s.undo();
    let block = panel(&s);
    assert_eq!(value(&block, "location_lat"), "");
    assert_eq!(value(&block, "location_lon"), "");
    s.redo();
    assert_eq!(payload(&s), "geo:52.52,13.405");
    set(&mut s, "location_mode", &json!("map"));
    set(&mut s, "location_map", &json!("google"));
    assert_eq!(payload(&s), "https://www.google.com/maps?q=52.52,13.405");
}

#[test]
fn import_into_the_form_is_offered_for_a_raw_vcard_and_writes_the_card_in_one_step() {
    let mut s = session();
    let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Muster;Maria;;;\r\nFN:Maria Muster\r\nTEL;TYPE=CELL:+49 1\r\nEND:VCARD\r\n";
    set(&mut s, "content", &json!(card));
    let offer = panel(&s)["content"]["import"].clone();
    assert_eq!(offer["not_kept"], json!([]));
    let before = s.undo_len();
    let answer = s.set_generated_values(&offer["values"].to_string());
    assert!(answer.contains("\"written\":true"), "{answer}");
    assert_eq!(s.undo_len(), before + 1);
    let block = panel(&s);
    assert_eq!(value(&block, "content_type"), "contact");
    assert_eq!(value(&block, "content_raw"), false);
    assert_eq!(value(&block, "contact_given"), "Maria");
    assert_eq!(payload(&s), card, "the same bytes");
    assert!(block["content"]["import"].is_null());
    s.undo();
    assert_eq!(value(&panel(&s), "content_raw"), true);
}

#[test]
fn the_panel_carries_the_new_kinds_rows_and_the_automatic_name_as_used() {
    let mut s = session();
    set(&mut s, "content_type", &json!("contact"));
    set(&mut s, "contact_given", &json!("Maria"));
    set(&mut s, "contact_family", &json!("Muster"));
    let block = panel(&s);
    assert_eq!(
        row(&block, "contact_phones")["param"]["kind"]["kind"],
        "entries"
    );
    assert_eq!(row(&block, "contact_phones")["param"]["kind"]["max"], 8);
    assert_eq!(row(&block, "contact_addresses")["group"], "More fields");
    assert_eq!(
        row(&block, "contact_formatted")["used"]["value"],
        "Maria Muster"
    );
}
