//! The shell side of the slice 2 types of `specs/0170-qr-studio` (Wi-Fi, Contact, Location): the
//! sentence and tier of every new problem, the fix, the masked payload and the
//! sensitive flag, Import into the form, the preset rules of criterion 11b and the entry lists in the
//! view.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, NodeId, Point};
use curvyo_extension_core::{Entry, ParamValue, StoredParams, Warning};
use curvyo_ui_core::ExtensionSettings;
use curvyo_ui_core::content_problems::{
    Tier, fix_for, is_sensitive, knows, sentence, tier_of, view,
};
use curvyo_ui_core::instance::{self, InstanceView, RowView};
use curvyo_ui_core::preset_values::{apply_params, save_params, summary_line};

const QR: &str = "curvyo.codes/qr";

fn placed() -> (Document, NodeId, ExtensionSettings) {
    let document = Document::new(1);
    let settings = ExtensionSettings::default();
    let id = instance::place(&document, &settings, QR, Point::new(50.0, 40.0)).unwrap();
    (document, id, settings)
}

fn text(value: &str) -> ParamValue {
    ParamValue::Text(value.to_owned())
}

fn choice(id: &str) -> ParamValue {
    ParamValue::Choice(id.to_owned())
}

fn set(
    document: &Document,
    settings: &ExtensionSettings,
    id: NodeId,
    key: &str,
    value: &ParamValue,
) {
    instance::change_value(document, settings, id, key, value).unwrap();
}

fn view_of(document: &Document, settings: &ExtensionSettings, id: NodeId) -> InstanceView {
    instance::view(settings, &document.generated(id).unwrap())
}

fn row(view: &InstanceView, key: &str) -> RowView {
    view.rows
        .iter()
        .find(|row| row.param.key == key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .clone()
}

fn keys(view: &InstanceView) -> Vec<&'static str> {
    view.rows.iter().map(|row| row.param.key).collect()
}

fn wifi(document: &Document, settings: &ExtensionSettings, id: NodeId) {
    set(document, settings, id, "content_type", &choice("wifi"));
    set(document, settings, id, "wifi_ssid", &text("Cafe Bar"));
    set(
        document,
        settings,
        id,
        "wifi_password",
        &text("hunter2hunter2"),
    );
}

#[test]
fn every_new_problem_has_a_sentence_a_tier_and_no_promise() {
    let ids: [(&str, Tier); 21] = [
        ("wifi_ssid_empty", Tier::Error),
        ("wifi_ssid_long", Tier::Error),
        ("wifi_password_empty", Tier::Error),
        ("wifi_password_wpa", Tier::Error),
        ("wifi_password_wep", Tier::Error),
        ("wifi_wep", Tier::Warning),
        ("wifi_password_ignored", Tier::Warning),
        ("contact_empty", Tier::Error),
        ("contact_birthday_year", Tier::Error),
        ("contact_birthday_invalid", Tier::Error),
        ("contact_photo", Tier::Error),
        ("contact_phone_char", Tier::Error),
        ("contact_website", Tier::Warning),
        ("contact_large", Tier::Info),
        ("location_lat_empty", Tier::Error),
        ("location_lon_empty", Tier::Error),
        ("location_lat_range", Tier::Error),
        ("location_lon_range", Tier::Error),
        ("location_decimal_comma", Tier::Error),
        ("location_not_number", Tier::Error),
        ("location_swapped", Tier::Error),
    ];
    let mut seen = Vec::new();
    for (id, tier) in ids {
        let warning = Warning {
            id,
            pieces: Vec::new(),
            value: None,
            limit: None,
            param: Some("wifi_ssid"),
            subject: None,
        };
        let line = sentence(&[&warning]).unwrap_or_else(|| panic!("no sentence for {id}"));
        assert!(knows(id) && tier_of(id) == tier, "{id}");
        for word in ["will ", "guarantee", "secure", "verified"] {
            assert!(!line.to_lowercase().contains(word), "{id}: {line}");
        }
        assert!(!seen.contains(&line), "{id} shares a sentence");
        seen.push(line);
    }
    // The sentences the spec words itself.
    let by = |id: &'static str| {
        let warning = Warning {
            id,
            pieces: Vec::new(),
            value: None,
            limit: None,
            param: None,
            subject: None,
        };
        sentence(&[&warning]).unwrap()
    };
    assert_eq!(by("contact_empty"), "Enter a name or an organisation");
    assert_eq!(by("contact_birthday_year"), "Year needed for vCard 3.0");
    assert_eq!(
        by("contact_large"),
        "Large codes need big, sharp modules to scan: try fewer fields or a larger code"
    );
}

#[test]
fn entry_problems_name_the_entries() {
    let at = |id: &'static str, entry: u32| Warning {
        id,
        pieces: vec![entry],
        value: None,
        limit: None,
        param: Some("contact_phones"),
        subject: None,
    };
    assert_eq!(
        sentence(&[&at("contact_phone_char", 2)]).unwrap(),
        "Phone 2 has a character a phone number cannot have: use digits, +, spaces, - and brackets."
    );
    assert_eq!(
        sentence(&[&at("contact_website", 1), &at("contact_website", 3)]).unwrap(),
        "Websites 1 and 3 are not an http or https link."
    );
}

#[test]
fn the_decimal_comma_has_a_fix_that_writes_a_point() {
    let fix = fix_for("location_decimal_comma", " 52,5200 ").unwrap();
    assert_eq!(
        (fix.label, fix.value.as_str()),
        ("Use a decimal point", "52.5200")
    );
    assert_eq!(fix_for("location_swapped", "120"), None);
}

#[test]
fn a_wifi_code_is_sensitive_masks_its_password_and_hides_the_password_row_for_an_open_network() {
    let (document, id, settings) = placed();
    assert!(!view(&document.generated(id).unwrap().record.params).sensitive);
    wifi(&document, &settings, id);
    let params = document.generated(id).unwrap().record.params;
    assert!(is_sensitive(&params));
    let shown = view(&params);
    assert!(shown.sensitive);
    let masked = shown.masked.unwrap();
    assert_eq!(
        masked,
        "WIFI:T:WPA;S:Cafe Bar;P:\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022};;"
    );
    assert!(!masked.contains("hunter"));
    assert!(keys(&view_of(&document, &settings, id)).contains(&"wifi_password"));
    set(&document, &settings, id, "wifi_security", &choice("none"));
    let open = view_of(&document, &settings, id);
    assert!(
        !keys(&open).contains(&"wifi_password"),
        "hidden, its value kept"
    );
    assert_eq!(
        document.generated(id).unwrap().record.params["wifi_password"]["text"],
        "hunter2hunter2"
    );
    assert_eq!(
        view(&document.generated(id).unwrap().record.params).masked,
        None,
        "no password in an open network"
    );
}

#[test]
fn raw_text_that_is_a_wifi_payload_is_sensitive_too_and_other_codes_are_not() {
    let (document, id, settings) = placed();
    set(
        &document,
        &settings,
        id,
        "content",
        &text("WIFI:T:WPA;S:Net;P:password1;;"),
    );
    let params = document.generated(id).unwrap().record.params;
    assert_eq!(params["content_raw"]["on"], true);
    assert!(is_sensitive(&params));
    assert!(view(&params).masked.unwrap().contains('\u{2022}'));
    set(&document, &settings, id, "content", &text("hello"));
    assert!(!is_sensitive(
        &document.generated(id).unwrap().record.params
    ));
}

#[test]
fn a_wifi_preset_row_shows_the_network_name_never_the_password_and_keep_off_stores_no_content() {
    let (document, id, settings) = placed();
    wifi(&document, &settings, id);
    let params = document.generated(id).unwrap().record.params;
    let schema = instance::find_kind(&settings, QR).unwrap().kind.schema();
    let kept = save_params(&schema, &params, true);
    let line = summary_line(&schema, &kept);
    assert!(line.starts_with("Cafe Bar"), "{line}");
    assert!(
        !line.contains("hunter") && !line.contains("WIFI:"),
        "{line}"
    );
    let styles_only = save_params(&schema, &params, false);
    for key in [
        "content",
        "content_type",
        "content_raw",
        "wifi_ssid",
        "wifi_security",
        "wifi_password",
        "wifi_hidden",
        "contact_phones",
        "location_lat",
    ] {
        assert!(
            !styles_only.contains_key(key),
            "{key} stays out without Keep the content"
        );
    }
    // Applying it to a code keeps the code's own content.
    let target = document.generated(id).unwrap().record.params;
    let applied = apply_params(&schema, &styles_only, &target).params;
    assert_eq!(applied["wifi_password"], target["wifi_password"]);
    assert_eq!(applied["content"], target["content"]);
}

#[test]
fn a_pasted_wifi_payload_in_a_raw_preset_shows_its_ssid_too() {
    let (document, id, settings) = placed();
    set(
        &document,
        &settings,
        id,
        "content",
        &text("WIFI:T:WPA;S:Net;P:password1;;"),
    );
    let params = document.generated(id).unwrap().record.params;
    let schema = instance::find_kind(&settings, QR).unwrap().kind.schema();
    let line = summary_line(&schema, &save_params(&schema, &params, true));
    assert!(
        line.starts_with("Net") && !line.contains("password1"),
        "{line}"
    );
}

fn contact_with_phones(document: &Document, settings: &ExtensionSettings, id: NodeId) {
    set(document, settings, id, "content_type", &choice("contact"));
    set(document, settings, id, "contact_family", &text("Muster"));
    let phones = ParamValue::Entries(vec![
        Entry {
            kind: Some("mobile".into()),
            fields: vec![("number".into(), "+49 1".into())],
        },
        Entry {
            kind: Some("work".into()),
            fields: vec![("number".into(), "12x".into())],
        },
    ]);
    instance::change_value(document, settings, id, "contact_phones", &phones).unwrap();
}

#[test]
fn a_contact_shows_its_compact_rows_and_the_rest_under_more_fields_and_names_a_bad_entry() {
    let (document, id, settings) = placed();
    contact_with_phones(&document, &settings, id);
    let shown = view_of(&document, &settings, id);
    for key in [
        "contact_format",
        "contact_given",
        "contact_family",
        "contact_organisation",
        "contact_title",
        "contact_phones",
        "contact_emails",
    ] {
        assert_eq!(row(&shown, key).group, "Content", "{key}");
    }
    for key in [
        "contact_prefix",
        "contact_formatted",
        "contact_addresses",
        "contact_websites",
        "contact_note",
        "contact_birthday",
        "contact_photo",
        "contact_social",
        "contact_role",
    ] {
        assert_eq!(row(&shown, key).group, "More fields", "{key}");
    }
    let phones = row(&shown, "contact_phones");
    assert_eq!(
        phones.problem.as_deref(),
        Some(
            "Phone 2 has a character a phone number cannot have: use digits, +, spaces, - and brackets."
        )
    );
    assert_eq!(phones.problem_tier, Some(Tier::Error));
    assert!(matches!(phones.value, ParamValue::Entries(ref list) if list.len() == 2));
    // The first card stays: the code keeps the last valid geometry.
    assert_eq!(
        document.generated(id).unwrap().record.params["contact_phones"]["entries"][1]["number"],
        "12x"
    );
}

#[test]
fn an_empty_card_names_the_given_name_field_and_the_automatic_name_is_the_rows_used_value() {
    let (document, id, settings) = placed();
    set(&document, &settings, id, "content_type", &choice("contact"));
    let shown = view_of(&document, &settings, id);
    assert_eq!(
        row(&shown, "contact_given").problem.as_deref(),
        Some("Enter a name or an organisation")
    );
    set(&document, &settings, id, "contact_given", &text("Maria"));
    set(&document, &settings, id, "contact_family", &text("Muster"));
    let shown = view_of(&document, &settings, id);
    assert_eq!(
        row(&shown, "contact_formatted").used,
        Some(text("Maria Muster"))
    );
    assert_eq!(row(&shown, "contact_formatted").value, text(""));
}

const CARD: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Muster;Maria;;;\r\nFN:Maria Muster\r\n\
    TEL;TYPE=CELL:+49 1\r\nEND:VCARD\r\n";

#[test]
fn a_raw_vcard_offers_import_that_writes_the_card_in_one_step_and_names_unplaced_lines() {
    let (document, id, settings) = placed();
    set(&document, &settings, id, "content", &text(CARD));
    let offer = view(&document.generated(id).unwrap().record.params)
        .import
        .unwrap();
    assert_eq!(offer.not_kept.len(), 0);
    assert_eq!(offer.values[0].0, "content_type");
    let pairs: Vec<(&str, ParamValue)> = offer
        .values
        .iter()
        .map(|(key, json)| {
            let param = instance::find_kind(&settings, QR)
                .unwrap()
                .kind
                .params()
                .find(|param| param.key == key)
                .unwrap()
                .clone();
            (
                key.as_str(),
                instance::value_from_json(&param, json).unwrap(),
            )
        })
        .collect();
    instance::change_several(&document, &settings, id, &pairs).unwrap();
    let after = document.generated(id).unwrap().record.params;
    assert_eq!(after["content_raw"]["on"], false);
    assert_eq!(after["content_type"]["choice"], "contact");
    assert_eq!(after["contact_given"]["text"], "Maria");
    assert_eq!(after["contact_phones"]["entries"][0]["type"], "mobile");
    assert_eq!(after["content"]["text"], CARD, "the same bytes");
    assert!(
        view(&after).import.is_none(),
        "a typed code offers no import"
    );

    set(&document, &settings, id, "content_type", &choice("url"));
    let odd = format!("{}X-ABC:1\r\n", CARD.replace("END:VCARD\r\n", ""));
    set(
        &document,
        &settings,
        id,
        "content",
        &text(&format!("{odd}END:VCARD\r\n")),
    );
    let offer = view(&document.generated(id).unwrap().record.params)
        .import
        .unwrap();
    assert_eq!(offer.not_kept, ["X-ABC"]);
}

#[test]
fn location_rows_follow_the_mode_and_a_comma_error_carries_its_fix() {
    let (document, id, settings) = placed();
    set(
        &document,
        &settings,
        id,
        "content_type",
        &choice("location"),
    );
    let shown = view_of(&document, &settings, id);
    let shown_keys = keys(&shown);
    for key in [
        "location_lat",
        "location_lon",
        "location_mode",
        "location_label",
    ] {
        assert!(shown_keys.contains(&key), "{key}");
    }
    assert!(
        !shown_keys.contains(&"location_map"),
        "the map choice is for a map link"
    );
    set(&document, &settings, id, "location_lat", &text("52,5200"));
    let shown = view_of(&document, &settings, id);
    let lat = row(&shown, "location_lat");
    assert_eq!(
        lat.problem.as_deref(),
        Some("Write the decimal fraction with a point, not a comma.")
    );
    assert_eq!(
        lat.problem_fix.as_ref().map(|fix| fix.value.as_str()),
        Some("52.5200")
    );
    set(&document, &settings, id, "location_lat", &text("52.52"));
    set(&document, &settings, id, "location_lon", &text("13.405"));
    set(&document, &settings, id, "location_mode", &choice("map"));
    let shown = view_of(&document, &settings, id);
    assert!(keys(&shown).contains(&"location_map") && !keys(&shown).contains(&"location_label"));
    set(&document, &settings, id, "location_map", &choice("apple"));
    assert!(keys(&view_of(&document, &settings, id)).contains(&"location_label"));
    let params: StoredParams = document.generated(id).unwrap().record.params;
    assert_eq!(
        params["content"]["text"],
        "https://maps.apple.com/?ll=52.52,13.405"
    );
}

// ---- criterion 34: Convert to paths and SVG export of a card, Merged and Separate -----------------------

fn full_card(document: &Document, settings: &ExtensionSettings, id: NodeId, output: &str) {
    let pairs: Vec<(&str, ParamValue)> = vec![
        ("content_type", choice("contact")),
        ("contact_given", text("Maria")),
        ("contact_family", text("M\u{fc}ller")),
        ("contact_organisation", text("Curvyo")),
        (
            "contact_phones",
            ParamValue::Entries(vec![Entry {
                kind: Some("mobile".into()),
                fields: vec![("number".into(), "+49 170 1234567".into())],
            }]),
        ),
        ("contact_note", text("Zeile 1\nZeile 2 \u{1f44b}")),
        ("output", choice(output)),
    ];
    instance::change_several(document, settings, id, &pairs).unwrap();
}

fn svg_paths(document: &Document) -> Vec<String> {
    use curvyo_text_core::FaceStore;
    use curvyo_ui_core::{ExportScope, ImportFaces, SvgExportOptions, svg_export};
    let store = FaceStore::new();
    let outcome = svg_export(
        document,
        &document.read_objects(),
        &ImportFaces {
            faces: &[],
            store: &store,
            substitute: None,
        },
        &ExportScope {
            selection: &[],
            active_page: 0,
        },
        SvgExportOptions::default(),
    )
    .unwrap();
    let svg = curvyo_svg_core::write_svg(&outcome.svg);
    svg.split("<path ")
        .skip(1)
        .map(|p| p.split("/>").next().unwrap_or("").to_owned())
        .collect()
}

#[test]
fn a_card_converts_and_exports_as_a_text_code_does_in_merged_and_separate_output() {
    use curvyo_ui_core::AnchorIdMinter;
    for output in ["merged", "separate"] {
        let (card_doc, card, settings) = placed();
        full_card(&card_doc, &settings, card, output);
        let (text_doc, plain, _) = placed();
        set(
            &text_doc,
            &settings,
            plain,
            "content",
            &text("https://example.com"),
        );
        set(&text_doc, &settings, plain, "output", &choice(output));
        let card_paths = svg_paths(&card_doc);
        let text_paths = svg_paths(&text_doc);
        assert!(!card_paths.is_empty(), "{output}: the card exports");
        assert_eq!(
            card_paths.len(),
            text_paths.len(),
            "{output}: one path per paint, as a text code"
        );
        assert_ne!(card_paths, text_paths);
        assert!(
            card_paths
                .iter()
                .all(|p| p.contains(" d=\"") && p.contains('Z')),
            "{output}"
        );
        let mut minter = AnchorIdMinter::new(1);
        assert_eq!(
            instance::convert(&card_doc, &mut minter, card).unwrap(),
            None,
            "no background: the one path it was"
        );
        let mut minter = AnchorIdMinter::new(1);
        assert_eq!(
            instance::convert(&text_doc, &mut minter, plain).unwrap(),
            None
        );
        assert_eq!(
            card_doc.leaves_of(card).len(),
            text_doc.leaves_of(plain).len(),
            "{output}"
        );
        // The converted card is plain paths now: the same export, and no generated record left to edit.
        assert_eq!(
            svg_paths(&card_doc),
            card_paths,
            "{output}: convert keeps the picture"
        );
    }
}

#[test]
fn a_wifi_code_and_a_labelled_location_convert_and_export_too() {
    use curvyo_ui_core::AnchorIdMinter;
    for output in ["merged", "separate"] {
        for kind in ["wifi", "location"] {
            let (document, id, settings) = placed();
            if kind == "wifi" {
                wifi(&document, &settings, id);
            } else {
                for (key, value) in [
                    ("content_type", choice("location")),
                    ("location_lat", text("52.52")),
                    ("location_lon", text("13.405")),
                    ("location_label", text("Caf\u{e9} (S\u{fc}d)")),
                ] {
                    set(&document, &settings, id, key, &value);
                }
            }
            set(&document, &settings, id, "output", &choice(output));
            let before = svg_paths(&document);
            assert!(!before.is_empty(), "{kind} {output}");
            let mut minter = AnchorIdMinter::new(1);
            instance::convert(&document, &mut minter, id).unwrap();
            assert_eq!(svg_paths(&document), before, "{kind} {output}");
        }
    }
}
