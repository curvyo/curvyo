//! Slice 2 of `specs/0170-qr-studio` at the generator: the Wi-Fi, Contact and Location forms drive
//! the payload through the same rules as the five types of slice 1 (a field edit rebuilds, a refused
//! field keeps the last code, a type pick reads a fresh form from the payload), plus what is new: the
//! birthday written back as ISO text, the automatic formatted name, the large-card line, entry lists
//! saved and read, and one entry cap.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_extension_core::{Edit, Entry, Generated, ParamValue, StoredParams};
use serde_json::json;
use support::{choice, generate_from, params, text};

fn with(mut stored: StoredParams, key: &str, value: &ParamValue) -> StoredParams {
    stored.insert(key.to_owned(), value.to_stored());
    stored
}

fn content_of(generated: &Generated) -> String {
    generated.params["content"]["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn card() -> StoredParams {
    let start = with(params(&[]), "content_type", &choice("contact"));
    let start = with(start, "contact_family", &text("Muster"));
    generate_from(&start, Some(Edit::Param("content_type"))).params
}

fn phones(entries: &[(&str, &str)]) -> ParamValue {
    ParamValue::Entries(
        entries
            .iter()
            .map(|(kind, number)| Entry {
                kind: Some((*kind).to_owned()),
                fields: vec![("number".to_owned(), (*number).to_owned())],
            })
            .collect(),
    )
}

#[test]
fn a_new_card_is_a_vcard_with_the_fields_kept_as_typed_and_the_birthday_written_back_as_iso() {
    let typed = with(card(), "contact_birthday", &text("17.05.1980"));
    let edited = generate_from(&typed, Some(Edit::Param("contact_birthday")));
    assert!(content_of(&edited).contains("\r\nBDAY:1980-05-17\r\n"));
    assert_eq!(
        edited.params["contact_birthday"],
        json!({"text": "1980-05-17"})
    );
    let family = with(typed, "contact_family", &text("  Muster  "));
    let edited = generate_from(&family, Some(Edit::Param("contact_family")));
    assert_eq!(
        edited.params["contact_family"],
        json!({"text": "  Muster  "})
    );
    assert_eq!(
        edited.params["contact_birthday"],
        json!({"text": "17.05.1980"}),
        "only the birthday is rewritten, and only when it is the edited field"
    );
}

#[test]
fn the_formatted_name_is_reported_while_it_is_empty_and_never_stored() {
    let generated = generate_from(&card(), None);
    assert!(
        generated
            .automatic
            .iter()
            .any(|(key, value)| *key == "contact_formatted"
                && *value == ParamValue::Text("Muster".into()))
    );
    assert_eq!(generated.params["contact_formatted"], json!({"text": ""}));
    let own = with(card(), "contact_formatted", &text("Prof. M"));
    assert_eq!(generate_from(&own, None).automatic.len(), 0);
}

#[test]
fn an_entry_list_is_stored_and_read_and_its_cap_holds() {
    let list = phones(&[("mobile", "1"), ("work", "2")]);
    let edited = generate_from(
        &with(card(), "contact_phones", &list),
        Some(Edit::Param("contact_phones")),
    );
    assert!(content_of(&edited).contains("TEL;TYPE=CELL,PREF:1\r\n"));
    assert_eq!(
        edited.params["contact_phones"],
        json!({"entries": [{"type": "mobile", "number": "1"}, {"type": "work", "number": "2"}]})
    );
    let nine: Vec<(&str, &str)> = (0..9).map(|_| ("work", "5")).collect();
    let capped = generate_from(
        &with(card(), "contact_phones", &phones(&nine)),
        Some(Edit::Param("contact_phones")),
    );
    assert_eq!(content_of(&capped).matches("TEL;").count(), 8);
}

#[test]
fn a_card_over_version_15_carries_the_large_code_line_and_a_small_one_does_not() {
    let small = generate_from(&card(), None);
    assert!(small.warnings.iter().all(|w| w.id != "contact_large"));
    let big = with(card(), "contact_note", &text(&"x".repeat(900)));
    let big = generate_from(&big, Some(Edit::Param("contact_note")));
    assert!(!big.parts.is_empty(), "the form never drops a field to fit");
    assert!(
        big.warnings
            .iter()
            .any(|w| w.id == "contact_large" && w.param == Some("content"))
    );
}

#[test]
fn a_refused_field_keeps_the_last_card_and_the_fields_as_typed() {
    let valid = generate_from(&card(), None);
    let broken = with(valid.params.clone(), "contact_birthday", &text("yesterday"));
    let refused = generate_from(&broken, Some(Edit::Param("contact_birthday")));
    assert!(
        !refused.parts.is_empty(),
        "the last card stays drawn (review of #574)"
    );
    assert_eq!(content_of(&refused), content_of(&valid));
    assert_eq!(
        refused.params["contact_birthday"],
        json!({"text": "yesterday"})
    );
    assert!(
        refused
            .warnings
            .iter()
            .any(|w| w.id == "contact_birthday_invalid" && w.param == Some("contact_birthday"))
    );
}

#[test]
fn wifi_and_location_forms_follow_their_fields() {
    let start = with(params(&[]), "content_type", &choice("wifi"));
    let start = with(start, "wifi_ssid", &text("Net"));
    let start = with(start, "wifi_password", &text("password1"));
    let wifi = generate_from(&start, Some(Edit::Param("content_type")));
    assert_eq!(content_of(&wifi), "WIFI:T:WPA;S:Net;P:password1;;");
    let sae = with(wifi.params.clone(), "wifi_security", &choice("sae"));
    let sae = generate_from(&sae, Some(Edit::Param("wifi_security")));
    assert_eq!(content_of(&sae), "WIFI:T:SAE;S:Net;P:password1;;");
    let hidden = with(sae.params.clone(), "wifi_hidden", &ParamValue::Switch(true));
    let hidden = generate_from(&hidden, Some(Edit::Param("wifi_hidden")));
    assert_eq!(content_of(&hidden), "WIFI:T:SAE;S:Net;P:password1;H:true;;");
    assert_eq!(hidden.params["wifi_password"], json!({"text": "password1"}));

    let place = with(params(&[]), "content_type", &choice("location"));
    let place = with(place, "location_lat", &text("52.52"));
    let place = with(place, "location_lon", &text("13.405"));
    let place = generate_from(&place, Some(Edit::Param("content_type")));
    assert_eq!(content_of(&place), "geo:52.52,13.405");
    let map = with(place.params.clone(), "location_mode", &choice("map"));
    let map = generate_from(&map, Some(Edit::Param("location_mode")));
    assert_eq!(
        content_of(&map),
        "https://www.openstreetmap.org/?mlat=52.52&mlon=13.405#map=17/52.52/13.405"
    );
}

#[test]
fn a_fresh_form_reads_the_raw_payload_for_the_new_types() {
    for (payload, ty, key, value) in [
        (
            "WIFI:T:SAE;S:Cafe Bar;P:longpassword1;;",
            "wifi",
            "wifi_ssid",
            json!({"text": "Cafe Bar"}),
        ),
        (
            "WIFI:T:SAE;S:Cafe Bar;P:longpassword1;;",
            "wifi",
            "wifi_security",
            json!({"choice": "sae"}),
        ),
        (
            "geo:52.52,13.405",
            "location",
            "location_lat",
            json!({"text": "52.52"}),
        ),
        (
            "BEGIN:VCARD\r\nVERSION:4.0\r\nN:Muster;Maria;;;\r\nFN:Maria Muster\r\nEND:VCARD\r\n",
            "contact",
            "contact_format",
            json!({"choice": "v4"}),
        ),
        (
            "BEGIN:VCARD\r\nVERSION:4.0\r\nN:Muster;Maria;;;\r\nFN:Maria Muster\r\nEND:VCARD\r\n",
            "contact",
            "contact_given",
            json!({"text": "Maria"}),
        ),
    ] {
        let raw = with(
            params(&[("content", text(payload))]),
            "content_raw",
            &ParamValue::Switch(true),
        );
        let picked = with(raw, "content_type", &choice(ty));
        let generated = generate_from(&picked, Some(Edit::Param("content_type")));
        assert_eq!(generated.params[key], value, "{ty} {key}");
        assert_eq!(content_of(&generated), payload, "{ty} keeps its bytes");
    }
}

#[test]
fn a_type_switch_to_each_new_type_keeps_every_style_parameter() {
    let mut start = with(params(&[]), "module_shape", &choice("dot"));
    start = with(start, "logo", &ParamValue::Switch(true));
    start = with(start, "quiet_zone", &ParamValue::Count(2));
    start = with(start, "finder_outer", &choice("rounded"));
    let url = generate_from(&start, None);
    for (ty, fields) in [
        (
            "wifi",
            vec![("wifi_ssid", "Net"), ("wifi_password", "password1")],
        ),
        ("contact", vec![("contact_family", "Muster")]),
        (
            "location",
            vec![("location_lat", "52.52"), ("location_lon", "13.405")],
        ),
    ] {
        let mut picked = with(url.params.clone(), "content_type", &choice(ty));
        for (key, value) in fields {
            picked = with(picked, key, &text(value));
        }
        let typed = generate_from(&picked, Some(Edit::Param("content_type")));
        assert!(!typed.parts.is_empty(), "{ty} draws");
        assert_ne!(
            content_of(&typed),
            content_of(&url),
            "{ty} changed the payload"
        );
        for key in [
            "module_shape",
            "logo",
            "quiet_zone",
            "ec",
            "module_size",
            "finder_outer",
            "logo_size",
        ] {
            assert_eq!(
                typed.params[key], url.params[key],
                "{ty}: {key} survives (S7)"
            );
        }
        let back = generate_from(
            &with(typed.params.clone(), "content_type", &choice("url")),
            Some(Edit::Param("content_type")),
        );
        assert_eq!(
            content_of(&back),
            "https://example.com",
            "{ty}: the URL form comes back"
        );
    }
}
