//! The Wi-Fi payload `WIFI:T:<type>;S:<ssid>;P:<password>;H:true;;` and its reader.
//!
//! Sources, as read for slice 2 of `specs/0170-qr-studio` (2026-12-04): the `ZXing` wiki page
//! "Barcode Contents", section Wi-Fi network config, fetched for this build. It names the fields `T`
//! (authentication type: `WEP`, `WPA`, `WPA2-EAP` or `nopass`), `S`, `P`, `H`; the escaping of `\`,
//! `;`, `,`, `"` and `:` with a backslash; and "enclose in double quotes if it is an ASCII name, but
//! could be interpreted as hex". The Android Settings source `WifiQrCode.java` (AOSP, `main`, read through the fetch tool's summary of the
//! source, not a build of it) defines `SECURITY_SAE = "SAE"` next to the `T:` prefix, which is the one
//! source for `T:SAE`; the `ZXing` page does not list it and no phone reader was tried, so WPA3 only stays a
//! demo check on real phones ([`WPA3_ONLY_TYPE`] is the one constant to change to `WPA` if that fails). The
//! 64-hex-digit raw key and the 10 or 26 hex digit WEP
//! key are written without quotes (quoted they would read as a text of the wrong length); that
//! reading of the hex rule is this build's (**Proposal**), unverified against a reader.

use super::{Built, FieldProblem, Payload};

/// The `T:` value of "WPA3 only". One constant, so a failed demo check is a one-word change.
pub(crate) const WPA3_ONLY_TYPE: &str = "SAE";

/// How the network is secured (criterion 13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiSecurity {
    /// WPA, WPA2 or WPA3 personal (`T:WPA`).
    Wpa,
    /// WPA3 only (`T:SAE`).
    Sae,
    /// WEP.
    Wep,
    /// An open network (`T:nopass`).
    None,
}

impl WifiSecurity {
    /// Every choice, in form order.
    pub const ALL: [Self; 4] = [Self::Wpa, Self::Sae, Self::Wep, Self::None];

    /// The stored id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Wpa => "wpa",
            Self::Sae => "sae",
            Self::Wep => "wep",
            Self::None => "none",
        }
    }

    /// The choice a stored id names; an unknown id reads as the default, WPA.
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|choice| choice.id() == id)
            .unwrap_or(Self::Wpa)
    }

    const fn type_word(self) -> &'static str {
        match self {
            Self::Wpa => "WPA",
            Self::Sae => WPA3_ONLY_TYPE,
            Self::Wep => "WEP",
            Self::None => "nopass",
        }
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | ';' | ',' | ':' | '"') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn is_hex(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// Whether a hex-only password is a raw key of the security's own length (it must not be quoted).
fn is_raw_key(security: WifiSecurity, password: &str) -> bool {
    let length = password.chars().count();
    is_hex(password)
        && match security {
            WifiSecurity::Wpa | WifiSecurity::Sae => length == 64,
            WifiSecurity::Wep => length == 10 || length == 26,
            WifiSecurity::None => false,
        }
}

/// A value as written: escaped, and in double quotes when it is hex-only text (criterion 14).
fn value(text: &str, raw_key: bool) -> String {
    let escaped = escape(text);
    if is_hex(text) && !raw_key {
        format!("\"{escaped}\"")
    } else {
        escaped
    }
}

/// The Wi-Fi payload (criteria 13 and 14).
pub(crate) fn build(ssid: &str, security: WifiSecurity, password: &str, hidden: bool) -> Built {
    let mut problems = Vec::new();
    let mut notes = Vec::new();
    if ssid.is_empty() {
        problems.push(FieldProblem::new("wifi_ssid", "wifi_ssid_empty"));
    } else if ssid.len() > 32 {
        let mut long = FieldProblem::new("wifi_ssid", "wifi_ssid_long");
        long.limit = Some(32);
        problems.push(long);
    }
    let length = password.chars().count();
    match security {
        WifiSecurity::Wpa | WifiSecurity::Sae => {
            if length == 0 {
                problems.push(FieldProblem::new("wifi_password", "wifi_password_empty"));
            } else if !(8..=63).contains(&length) && (length != 64 || !is_hex(password)) {
                problems.push(FieldProblem::new("wifi_password", "wifi_password_wpa"));
            }
        }
        WifiSecurity::Wep => {
            if length == 0 {
                problems.push(FieldProblem::new("wifi_password", "wifi_password_empty"));
            } else if ![5, 13, 10, 26].contains(&length) {
                problems.push(FieldProblem::new("wifi_password", "wifi_password_wep"));
            }
            notes.push(FieldProblem::new("wifi_security", "wifi_wep"));
        }
        WifiSecurity::None => {
            if length > 0 {
                notes.push(FieldProblem::new("wifi_password", "wifi_password_ignored"));
            }
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let mut text = format!("WIFI:T:{};S:{}", security.type_word(), value(ssid, false));
    if security != WifiSecurity::None {
        text.push_str(";P:");
        text.push_str(&value(password, is_raw_key(security, password)));
    }
    if hidden {
        text.push_str(";H:true");
    }
    text.push_str(";;");
    Ok(Payload { text, notes })
}

/// A value read: its escapes undone, the hex quotes taken off.
fn unvalue(raw: &str) -> String {
    let quoted = raw.len() >= 2
        && raw.starts_with('"')
        && raw.ends_with('"')
        && !raw[..raw.len() - 1].ends_with('\\');
    let inner = if quoted { &raw[1..raw.len() - 1] } else { raw };
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            out.extend(chars.next());
        } else {
            out.push(c);
        }
    }
    out
}

/// The fields of the fields' text after `WIFI:`, split at every `;` that is not escaped.
fn split_fields(rest: &str) -> Vec<&str> {
    let mut fields = Vec::new();
    let mut start = 0;
    let mut escaped = false;
    for (at, c) in rest.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == ';' {
            fields.push(&rest[start..at]);
            start = at + 1;
        }
    }
    fields.push(&rest[start..]);
    fields
}

/// The network a `WIFI:` payload describes: `(ssid, security, password, hidden)`; `None` for
/// another text, a network without a name or one the form cannot carry (EAP).
pub(crate) fn read(payload: &str) -> Option<(String, WifiSecurity, String, bool)> {
    let rest = payload
        .get(..5)
        .filter(|head| head.eq_ignore_ascii_case("WIFI:"))?;
    let rest = &payload[rest.len()..];
    let (mut ssid, mut kind, mut password, mut hidden) = (None, None, String::new(), false);
    for field in split_fields(rest) {
        let Some((key, raw)) = field.split_once(':') else {
            continue;
        };
        match key.to_ascii_uppercase().as_str() {
            "S" => ssid = Some(unvalue(raw)),
            "T" => kind = Some(unvalue(raw)),
            "P" => password = unvalue(raw),
            "H" => hidden = unvalue(raw).eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    let security = match kind.as_deref().map(str::to_ascii_uppercase).as_deref() {
        Some(word) if word == WPA3_ONLY_TYPE => WifiSecurity::Sae,
        Some("WPA" | "WPA2" | "WPA3") => WifiSecurity::Wpa,
        Some("WEP") => WifiSecurity::Wep,
        Some("NOPASS" | "") => WifiSecurity::None,
        None => {
            if password.is_empty() {
                WifiSecurity::None
            } else {
                WifiSecurity::Wpa
            }
        }
        Some(_) => return None,
    };
    Some((
        ssid.filter(|name| !name.is_empty())?,
        security,
        password,
        hidden,
    ))
}

/// The bullets that stand for a password in the Encoded content while Show is off.
const MASK: &str = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";

/// `payload` with the value of its `P:` field replaced by bullets; `None` for a text that is no Wi-Fi
/// payload or has no password.
#[must_use]
pub fn mask_secret(payload: &str) -> Option<String> {
    let head = payload
        .get(..5)
        .filter(|head| head.eq_ignore_ascii_case("WIFI:"))?;
    let fields: Vec<String> = split_fields(&payload[head.len()..])
        .into_iter()
        .map(|field| match field.split_once(':') {
            Some((key, _)) if key.eq_ignore_ascii_case("P") => format!("{key}:{MASK}"),
            _ => field.to_owned(),
        })
        .collect();
    let hidden = fields.iter().any(|field| field.contains(MASK));
    hidden.then(|| format!("{head}{}", fields.join(";")))
}
