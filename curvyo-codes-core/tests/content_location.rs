//! Criteria 27 to 31 of `specs/0170-qr-studio`: the Location payload and the paste parser. The
//! byte-exact vectors are in `fixtures/content/location/` (walked by `content_goldens.rs`, read back by
//! `content_decoder.rs`); this file adds the pasted formats, the reader and the decimal rules.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_codes_core::content::{
    Content, ContentType, LocationMode, MapChoice, build, parse_coordinates, read, read_exact,
    with_decimal_point,
};
use proptest::prelude::*;

fn pair(text: &str) -> Option<(String, String)> {
    parse_coordinates(text).map(|found| (found.latitude, found.longitude))
}

fn berlin() -> Option<(String, String)> {
    pair("52.52, 13.405")
}

#[test]
fn a_pasted_pair_of_decimals_fills_both_fields_whatever_separates_them() {
    for text in [
        "52.5200, 13.4050",
        "52.52,13.405",
        "52.52; 13.405",
        "52.52;13.405",
        "52.52\t13.405",
        "52.52 13.405",
        "  (52.5200, 13.4050)  ",
        "[52.52, 13.405]",
        "52.52   13.405",
    ] {
        assert_eq!(pair(text), berlin(), "{text:?}");
    }
    assert_eq!(
        pair("-33.8688, 151.2093"),
        Some(("-33.8688".into(), "151.2093".into()))
    );
}

#[test]
fn degrees_and_decimal_minutes_and_degrees_minutes_seconds_are_converted_exactly() {
    // 12 arc-seconds are 0.0033333...: the sum is made in integers, so 31' 12" is exactly .52.
    for text in [
        "52\u{b0} 31.2' N, 13\u{b0} 24.3' E",
        "52\u{b0}31'12\"N 13\u{b0}24'18\"E",
        "52\u{b0}31\u{2032}12\u{2033}N, 13\u{b0}24\u{2032}18\u{2033}E",
        "N 52 31 12 E 13 24 18",
        "13\u{b0}24'18\"E 52\u{b0}31'12\"N",
        "52.52 N, 13.405 E",
    ] {
        assert_eq!(pair(text), berlin(), "{text:?}");
    }
    assert_eq!(
        pair("33\u{b0}52'7\"S 151\u{b0}12'33\"E"),
        Some(("-33.868611".into(), "151.209167".into()))
    );
    assert_eq!(
        pair("22\u{b0}54' S, 43\u{b0}10' W"),
        Some(("-22.9".into(), "-43.166667".into()))
    );
}

#[test]
fn a_geo_uri_and_the_three_map_links_are_read_into_the_fields() {
    for text in [
        "geo:52.52,13.405",
        "geo:52.52,13.405,34?z=15",
        "geo:52.52,13.405?q=52.52,13.405(Berlin)",
        "https://www.openstreetmap.org/?mlat=52.52&mlon=13.405#map=17/52.52/13.405",
        "https://www.google.com/maps?q=52.52,13.405",
        "https://maps.apple.com/?ll=52.52,13.405&q=Berlin",
    ] {
        assert_eq!(pair(text), berlin(), "{text:?}");
    }
}

#[test]
fn text_that_is_no_pair_is_left_to_paste_as_text() {
    for text in [
        "",
        "52.52",
        "hello",
        "52,5200",
        "52,5200 13,4050",
        "1 2 3",
        "52.52, 13.405, 34",
        "52\u{b0}31'12\"N",
        "52\u{b0}31'12\"N 13\u{b0}24'18\"N",
        "https://example.com/?q=1",
        "99\u{b0}70'N 13\u{b0}24'E",
    ] {
        assert_eq!(pair(text), None, "{text:?}");
    }
    // A pair outside the ranges is still a pair: the fields say what is wrong with it.
    assert_eq!(pair("120, 45"), Some(("120".into(), "45".into())));
}

#[test]
fn the_decimal_comma_fix_writes_a_point() {
    assert_eq!(with_decimal_point(" 52,5200 "), "52.5200");
}

fn location(lat: &str, lon: &str, mode: LocationMode, map: MapChoice, label: &str) -> Content {
    Content::Location {
        latitude: lat.into(),
        longitude: lon.into(),
        mode,
        map,
        label: label.into(),
    }
}

#[test]
fn every_output_reads_back_exactly() {
    for (mode, map, label) in [
        (LocationMode::Geo, MapChoice::Osm, ""),
        (LocationMode::Geo, MapChoice::Osm, "Caf\u{e9} (S\u{fc}d)"),
        (LocationMode::Map, MapChoice::Osm, ""),
        (LocationMode::Map, MapChoice::Google, ""),
        (LocationMode::Map, MapChoice::Apple, ""),
        (LocationMode::Map, MapChoice::Apple, "Home & away"),
    ] {
        let content = location("52.52", "-13.405", mode, map, label);
        let payload = build(&content).unwrap().text;
        assert_eq!(
            read_exact(ContentType::Location, &payload),
            Some(content),
            "{payload}"
        );
    }
    assert_eq!(
        read(ContentType::Location, "geo:1,2;u=3"),
        Some(location("1", "2", LocationMode::Geo, MapChoice::Osm, ""))
    );
    assert_eq!(
        read(ContentType::Location, "https://example.com/?q=1,2"),
        None
    );
}

proptest! {
    #[test]
    fn a_decimal_with_up_to_six_places_is_kept_and_more_places_are_rounded(
        whole in 0u32..90,
        places in 0usize..9,
        digits in "[0-9]{8}",
    ) {
        let typed = format!("{whole}.{}", &digits[..places]);
        let payload = build(&location(&typed, "0", LocationMode::Geo, MapChoice::Osm, "")).unwrap().text;
        let written = payload.strip_prefix("geo:").unwrap().split(',').next().unwrap().to_owned();
        prop_assert!(!written.ends_with('0') || !written.contains('.'), "trailing zeros trimmed: {written}");
        let places_written = written.split_once('.').map_or(0, |(_, f)| f.len());
        prop_assert!(places_written <= 6);
        if places <= 6 {
            let trimmed = typed.trim_end_matches('0').trim_end_matches('.');
            prop_assert_eq!(written, trimmed.to_owned());
        }
    }

    #[test]
    fn a_pasted_decimal_pair_is_the_pair_the_fields_take(
        lat in -9_000_000_i64..=9_000_000, lon in -18_000_000_i64..=18_000_000,
    ) {
        let text = |value: i64| format!("{}{}.{:05}", if value < 0 { "-" } else { "" }, value.abs() / 100_000, value.abs() % 100_000);
        let (la, lo) = (text(lat), text(lon));
        let found = parse_coordinates(&format!("{la}, {lo}")).unwrap();
        let built = build(&location(&found.latitude, &found.longitude, LocationMode::Geo, MapChoice::Osm, "")).unwrap().text;
        let direct = build(&location(&la, &lo, LocationMode::Geo, MapChoice::Osm, "")).unwrap().text;
        prop_assert_eq!(built, direct);
    }
}
