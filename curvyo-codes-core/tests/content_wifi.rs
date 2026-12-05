//! Criteria 13 to 15 of `specs/0170-qr-studio`: the Wi-Fi payload. The byte-exact vectors are in
//! `fixtures/content/wifi/` (walked by `content_goldens.rs`, read back by `content_decoder.rs`); this
//! file adds the escape round trip, the hex rule and the reader.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_codes_core::content::{Content, ContentType, WifiSecurity, build, read, read_exact};
use proptest::prelude::*;

fn wifi(ssid: &str, security: WifiSecurity, password: &str, hidden: bool) -> Content {
    Content::Wifi {
        ssid: ssid.into(),
        security,
        password: password.into(),
        hidden,
    }
}

fn payload(ssid: &str, security: WifiSecurity, password: &str) -> String {
    build(&wifi(ssid, security, password, false)).unwrap().text
}

#[test]
fn wpa3_only_writes_sae_and_the_other_choices_their_words() {
    assert!(payload("Net", WifiSecurity::Sae, "password1").starts_with("WIFI:T:SAE;"));
    assert!(payload("Net", WifiSecurity::Wpa, "password1").starts_with("WIFI:T:WPA;"));
    assert!(payload("Net", WifiSecurity::Wep, "hello").starts_with("WIFI:T:WEP;"));
    assert!(payload("Net", WifiSecurity::None, "").starts_with("WIFI:T:nopass;"));
}

#[test]
fn the_hex_rule_quotes_a_hex_ssid_always_and_a_password_unless_it_is_a_raw_key() {
    assert_eq!(
        payload("ABCD", WifiSecurity::None, ""),
        "WIFI:T:nopass;S:\"ABCD\";;"
    );
    // Hex-only text of an ordinary length is a passphrase: quoted.
    assert!(payload("Net", WifiSecurity::Wpa, "deadbeef").contains("P:\"deadbeef\";"));
    // 63 hex digits are still a passphrase, 64 are the raw key and stay as they are.
    let sixty_three = "a".repeat(63);
    assert!(
        payload("Net", WifiSecurity::Wpa, &sixty_three).contains(&format!("P:\"{sixty_three}\";"))
    );
    let sixty_four = "a".repeat(64);
    assert!(payload("Net", WifiSecurity::Wpa, &sixty_four).contains(&format!("P:{sixty_four};")));
    // WEP: 10 and 26 hex digits are raw keys, 5 and 13 digits are ASCII keys that happen to be hex.
    assert!(
        payload("Net", WifiSecurity::Wep, &"1".repeat(10))
            .contains(&format!("P:{};", "1".repeat(10)))
    );
    assert!(
        payload("Net", WifiSecurity::Wep, &"1".repeat(13))
            .contains(&format!("P:\"{}\";", "1".repeat(13)))
    );
}

proptest! {
    #[test]
    fn any_ssid_and_password_with_special_characters_read_back(
        ssid in "[A-Za-z0-9 ;,:\\\\\"\u{e4}\u{1f44b}-]{1,8}",
        password in "[A-Za-z0-9 ;,:\\\\\"\u{e4}-]{8,20}",
        hidden in any::<bool>(),
        security in prop_oneof![Just(WifiSecurity::Wpa), Just(WifiSecurity::Sae)],
    ) {
        let content = wifi(&ssid, security, &password, hidden);
        let built = build(&content).unwrap().text;
        prop_assert!(built.ends_with(";;"));
        let again = read_exact(ContentType::Wifi, &built);
        prop_assert_eq!(again, Some(content));
    }
}

#[test]
fn the_reader_places_the_fields_and_refuses_what_the_form_cannot_carry() {
    assert_eq!(
        read(ContentType::Wifi, "WIFI:T:WPA2;S:Home;P:abc12345;H:true;;"),
        Some(wifi("Home", WifiSecurity::Wpa, "abc12345", true))
    );
    assert_eq!(
        read(ContentType::Wifi, "wifi:S:Open;;"),
        Some(wifi("Open", WifiSecurity::None, "", false))
    );
    assert_eq!(
        read(ContentType::Wifi, "WIFI:T:WPA2-EAP;S:Corp;P:x;;"),
        None
    );
    assert_eq!(
        read(ContentType::Wifi, "WIFI:T:WPA;P:abc12345;;"),
        None,
        "no name"
    );
    assert_eq!(read(ContentType::Wifi, "https://example.com"), None);
    // Written in another order or with another case it reads, but is not the bytes we write.
    assert_eq!(
        read_exact(ContentType::Wifi, "WIFI:S:Home;T:WPA;P:abc12345;;"),
        None
    );
}
