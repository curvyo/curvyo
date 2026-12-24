//! The body of `/.well-known/curvyo-cloud` (ADR 1zr0 decision 2): the cloud's name, the relay
//! protocols it speaks, whether login is on and its public URL, for the app's own use.

use std::fmt::Write as _;

use curvyo_account_core::Login;
use curvyo_sync_core::{OLDEST_PROTOCOL_VERSION, PROTOCOL_VERSION};

use crate::public_url::PublicUrl;

/// The path of the document.
pub(crate) const WELL_KNOWN_PATH: &str = "/.well-known/curvyo-cloud";
/// The name when neither the setting nor a public URL gives one.
pub(crate) const FALLBACK_NAME: &str = "Curvyo cloud";

/// The JSON document, fields in a fixed order; `login` is the login in force (ADR 1zr0 note
/// 2026-12-14 decision 2).
#[must_use]
pub(crate) fn body(name: &str, public_url: Option<&PublicUrl>, login: Login) -> String {
    let mut json = format!(
        "{{\"name\":{},\"protocols\":[{OLDEST_PROTOCOL_VERSION},{PROTOCOL_VERSION}],\"login\":\"{}\"",
        json_string(name),
        login.word()
    );
    if let Some(url) = public_url {
        json.push_str(",\"public_url\":");
        json.push_str(&json_string(&url.to_string()));
    }
    json.push('}');
    json
}

/// The cloud's name: the setting, else the host of the public URL, else [`FALLBACK_NAME`]. The
/// machine's own host name is never read: anyone who reaches the cloud reads this document
/// (ADR 49wc decision 10 note of 2026-12-11).
#[must_use]
pub(crate) fn cloud_name(setting: Option<&str>, public_url: Option<&PublicUrl>) -> String {
    match (setting, public_url) {
        (Some(name), _) => name.to_owned(),
        (None, Some(url)) => url.host().to_owned(),
        (None, None) => FALLBACK_NAME.to_owned(),
    }
}

/// `text` as a JSON string: quotes, backslash and control characters escaped.
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The golden bodies with and without a public URL (ADR 1zr0 decision 2).
    #[test]
    fn the_body_is_the_golden_document() {
        assert_eq!(
            body("Workshop", None, Login::Off),
            "{\"name\":\"Workshop\",\"protocols\":[1,6],\"login\":\"off\"}"
        );
        let url: PublicUrl = "https://cloud.lan".parse().unwrap();
        assert_eq!(
            body("Workshop", Some(&url), Login::Off),
            "{\"name\":\"Workshop\",\"protocols\":[1,6],\"login\":\"off\",\
             \"public_url\":\"https://cloud.lan\"}"
        );
    }

    /// The login follows the login in force.
    #[test]
    fn the_login_is_the_one_in_force() {
        assert_eq!(
            body("Workshop", None, Login::Optional),
            "{\"name\":\"Workshop\",\"protocols\":[1,6],\"login\":\"optional\"}"
        );
    }

    #[test]
    fn a_name_is_escaped() {
        assert_eq!(
            body("a\"b\\c\u{1}", None, Login::Off),
            "{\"name\":\"a\\\"b\\\\c\\u0001\",\"protocols\":[1,6],\"login\":\"off\"}"
        );
    }

    /// The setting, else the public URL's host, else the fixed name; never the machine's name.
    #[test]
    fn the_name_is_the_setting_the_public_host_or_the_fixed_name() {
        let url: PublicUrl = "https://cloud.lan:8443".parse().unwrap();
        assert_eq!(cloud_name(Some("Workshop"), Some(&url)), "Workshop");
        assert_eq!(cloud_name(None, Some(&url)), "cloud.lan");
        let v6: PublicUrl = "http://[::1]:8787".parse().unwrap();
        assert_eq!(cloud_name(None, Some(&v6)), "[::1]");
        assert_eq!(cloud_name(None, None), "Curvyo cloud");
    }
}
