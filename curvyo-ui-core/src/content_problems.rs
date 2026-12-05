//! The words of a QR code's typed content (`specs/0170-qr-studio`): one sentence per field problem
//! with its tier, the fix button of a problem and the readout of the bytes. The core names facts,
//! this module words them; no sentence quotes content.

use curvyo_codes_core::EcLevel;
use curvyo_codes_core::content::{
    Content, ContentType, build, fields_of, import, mask_secret, read, read_exact,
    with_decimal_point,
};
use curvyo_extension_core::{ParamValue, StoredParams, Warning};
use serde::Serialize;

/// How serious a field problem is (criterion 11c, Frage 506 A).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    /// A fact worth knowing, nothing is wrong.
    Info,
    /// The code is drawn but may not work everywhere.
    Warning,
    /// The payload cannot be built or would certainly fail; the last valid code stays.
    Error,
}

/// The ids the content builders name, with their tier.
const IDS: [(&str, Tier); 97] = [
    ("text_empty", Tier::Error),
    ("url_empty", Tier::Error),
    ("url_no_scheme", Tier::Error),
    ("url_incomplete", Tier::Error),
    ("url_host", Tier::Error),
    ("url_script_scheme", Tier::Warning),
    ("url_http", Tier::Warning),
    ("url_credentials", Tier::Warning),
    ("phone_empty", Tier::Error),
    ("phone_no_digits", Tier::Error),
    ("phone_invalid_char", Tier::Error),
    ("phone_length", Tier::Warning),
    ("phone_no_country", Tier::Warning),
    ("email_empty", Tier::Error),
    ("email_address", Tier::Warning),
    ("sms_long", Tier::Info),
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
    ("calendar_title_empty", Tier::Error),
    ("calendar_date_empty", Tier::Error),
    ("calendar_date_invalid", Tier::Error),
    ("calendar_time_invalid", Tier::Error),
    ("calendar_start_time_empty", Tier::Error),
    ("calendar_end_time_empty", Tier::Error),
    ("calendar_end_before_start", Tier::Error),
    ("calendar_ambiguous", Tier::Error),
    ("calendar_skipped", Tier::Error),
    ("calendar_offset_missing", Tier::Error),
    ("payment_name_empty", Tier::Error),
    ("payment_name_long", Tier::Error),
    ("payment_iban_empty", Tier::Error),
    ("payment_iban_chars", Tier::Error),
    ("payment_iban_short", Tier::Error),
    ("payment_iban_long", Tier::Error),
    ("payment_iban_check", Tier::Error),
    ("payment_not_sepa", Tier::Warning),
    ("payment_bic_required", Tier::Error),
    ("payment_bic_invalid", Tier::Error),
    ("payment_bic_country", Tier::Warning),
    ("payment_amount_invalid", Tier::Error),
    ("payment_amount_decimals", Tier::Error),
    ("payment_amount_range", Tier::Error),
    ("payment_purpose_invalid", Tier::Error),
    ("payment_reference_long", Tier::Error),
    ("payment_message_long", Tier::Error),
    ("payment_info_long", Tier::Error),
    ("payment_line_break", Tier::Error),
    ("payment_too_long", Tier::Error),
    ("payment_ec", Tier::Warning),
    ("crypto_address_empty", Tier::Error),
    ("crypto_testnet", Tier::Error),
    ("crypto_check", Tier::Error),
    ("crypto_case", Tier::Error),
    ("crypto_address_invalid", Tier::Error),
    ("crypto_amount_invalid", Tier::Error),
    ("crypto_amount_decimals", Tier::Error),
    ("social_profile_empty", Tier::Error),
    ("social_credentials", Tier::Error),
    ("social_host", Tier::Warning),
    ("social_name_chars", Tier::Warning),
    ("social_whatsapp_number", Tier::Error),
    ("social_mastodon", Tier::Error),
    ("smart_home_empty", Tier::Error),
    ("smart_home_https", Tier::Error),
    ("smart_home_script", Tier::Error),
    ("smart_home_secret", Tier::Warning),
    ("product_gtin_empty", Tier::Error),
    ("product_gtin_chars", Tier::Error),
    ("product_gtin_length", Tier::Error),
    ("product_gtin_check", Tier::Error),
    ("product_resolver_invalid", Tier::Error),
    ("product_lot_long", Tier::Error),
    ("product_lot_chars", Tier::Error),
    ("product_serial_long", Tier::Error),
    ("product_serial_chars", Tier::Error),
    ("product_expiry_invalid", Tier::Error),
    ("json_empty", Tier::Error),
    ("json_invalid", Tier::Warning),
];

/// Whether `id` is a problem of a typed content field.
#[must_use]
pub fn knows(id: &str) -> bool {
    IDS.iter().any(|(known, _)| *known == id)
}

/// The tier of the warning `id`; an id this module does not know (the capacity, an empty Raw text)
/// stops the build, so it is an error.
#[must_use]
pub fn tier_of(id: &str) -> Tier {
    IDS.iter()
        .find(|(known, _)| *known == id)
        .map_or(Tier::Error, |(_, tier)| *tier)
}

/// The sentence of the warnings `group` (all of one id, one field).
#[must_use]
pub fn sentence(group: &[&Warning]) -> Option<String> {
    let first = group.first()?;
    let entries: Vec<u32> = group.iter().flat_map(|w| w.pieces.clone()).collect();
    Some(match first.id {
        "text_empty" => "Enter a text to encode.".to_owned(),
        "url_empty" => "Enter a link.".to_owned(),
        "url_no_scheme" => "The link needs a scheme such as https://.".to_owned(),
        "url_incomplete" => "This is not a complete link.".to_owned(),
        "url_host" => "The host name cannot be written as a web address.".to_owned(),
        "url_script_scheme" => "Some scanners may run or open this directly.".to_owned(),
        "url_http" => "Not encrypted.".to_owned(),
        "url_credentials" => "The link holds a user name or a password.".to_owned(),
        "phone_empty" => "Enter a number.".to_owned(),
        "phone_no_digits" => "A number needs at least one digit.".to_owned(),
        "phone_invalid_char" => "Only digits, a leading +, * and # can be dialled.".to_owned(),
        "phone_length" => "A phone number usually has 3 to 20 digits.".to_owned(),
        "phone_no_country" => {
            "Without a country code the number works in one country only.".to_owned()
        }
        "email_empty" => "Enter an email address.".to_owned(),
        "email_address" => match entries.as_slice() {
            [] => "This is not an email address.".to_owned(),
            [one] => format!("Address {one} is not an email address."),
            many => format!(
                "Addresses {} are not email addresses.",
                many.iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        },
        "sms_long" => "A message over 160 characters may send as several messages.".to_owned(),
        "wifi_ssid_empty" => "Enter a network name.".to_owned(),
        "wifi_ssid_long" => "A network name is at most 32 bytes.".to_owned(),
        "wifi_password_empty" => "Enter a password.".to_owned(),
        "wifi_password_wpa" => {
            "A WPA password has 8 to 63 characters, or 64 hex digits.".to_owned()
        }
        "wifi_password_wep" => {
            "A WEP key has 5 or 13 characters, or 10 or 26 hex digits.".to_owned()
        }
        "wifi_wep" => "Many phones no longer join WEP networks.".to_owned(),
        "wifi_password_ignored" => "The password is ignored.".to_owned(),
        "contact_empty" => "Enter a name or an organisation".to_owned(),
        "contact_birthday_year" => "Year needed for vCard 3.0".to_owned(),
        "contact_birthday_invalid" => {
            "This is not a date. Use a form like 1980-05-17 or 17.05.1980.".to_owned()
        }
        "contact_photo" => {
            "Only an http or https link works here: a picture inside the code would not fit."
                .to_owned()
        }
        "contact_phone_char" => format!(
            "{} a character a phone number cannot have: use digits, +, spaces, - and brackets.",
            numbered("Phone", &entries, "has", "have")
        ),
        "contact_website" => format!(
            "{} not an http or https link.",
            numbered("Website", &entries, "is", "are")
        ),
        "contact_large" => {
            "Large codes need big, sharp modules to scan: try fewer fields or a larger code"
                .to_owned()
        }
        "location_lat_empty" => "Enter a latitude.".to_owned(),
        "location_lon_empty" => "Enter a longitude.".to_owned(),
        "location_lat_range" => "Latitude runs from -90 to 90.".to_owned(),
        "location_lon_range" => "Longitude runs from -180 to 180.".to_owned(),
        "location_decimal_comma" => {
            "Write the decimal fraction with a point, not a comma.".to_owned()
        }
        "location_not_number" => "Enter degrees as a decimal number, such as 52.52.".to_owned(),
        "location_swapped" => "Latitude first: this looks like longitude, latitude.".to_owned(),
        _ => return sentence_more(first, &entries),
    })
}

/// The sentences of the nine types of slice 3.
#[allow(clippy::too_many_lines)] // one flat arm per problem id
fn sentence_more(first: &Warning, entries: &[u32]) -> Option<String> {
    Some(match first.id {
        "calendar_title_empty" => "Enter a title.".to_owned(),
        "calendar_date_empty" => if first.param == Some("calendar_end_date") {
            "Enter an end date."
        } else {
            "Enter a start date."
        }
        .to_owned(),
        "calendar_date_invalid" => {
            "This is not a date. Use a form like 2026-12-24 or 24.12.2026.".to_owned()
        }
        "calendar_time_invalid" => "This is not a time. Use a form like 17:00 or 5pm.".to_owned(),
        "calendar_start_time_empty" => "Enter a start time.".to_owned(),
        "calendar_end_time_empty" => "Enter an end time.".to_owned(),
        "calendar_end_before_start" => "The end is before the start.".to_owned(),
        "calendar_ambiguous" => "Ambiguous: pick before or after the change".to_owned(),
        "calendar_skipped" => "This time does not exist: the clocks skip it.".to_owned(),
        "calendar_offset_missing" => {
            "The zone's offset is missing: edit the start or pick the zone again.".to_owned()
        }
        "payment_name_empty" => "Enter the recipient's name.".to_owned(),
        "payment_name_long" => "The name is at most 70 characters.".to_owned(),
        "payment_iban_empty" => "Enter an IBAN.".to_owned(),
        "payment_iban_chars" => {
            "An IBAN is two letters, two digits and then letters or digits.".to_owned()
        }
        "payment_iban_short" | "payment_iban_long" => format!(
            "IBAN is too {} for {}: {} characters",
            if first.id == "payment_iban_short" {
                "short"
            } else {
                "long"
            },
            first.subject.unwrap_or("this country"),
            first
                .limit
                .as_ref()
                .and_then(ParamValue::count)
                .unwrap_or(0)
        ),
        "payment_iban_check" | "crypto_check" => "Check digits do not match".to_owned(),
        "payment_not_sepa" => "EPC transfers cover SEPA countries".to_owned(),
        "payment_bic_required" => "Version 001 needs a BIC.".to_owned(),
        "payment_bic_invalid" => "A BIC has 8 or 11 letters and digits.".to_owned(),
        "payment_bic_country" => "The BIC's country differs from the IBAN's.".to_owned(),
        "payment_amount_invalid" | "crypto_amount_invalid" => {
            "Write the amount as digits with a decimal point.".to_owned()
        }
        "payment_amount_decimals" => "An amount has at most 2 decimals.".to_owned(),
        "payment_amount_range" => "The amount runs from 0.01 to 999999999.99.".to_owned(),
        "payment_purpose_invalid" => "A purpose code is up to 4 letters or digits.".to_owned(),
        "payment_reference_long" => "A reference is at most 35 characters.".to_owned(),
        "payment_message_long" => "A message is at most 140 characters.".to_owned(),
        "payment_info_long" => "The information is at most 70 characters.".to_owned(),
        "payment_line_break" => "This field takes one line.".to_owned(),
        "payment_too_long" => "Too long for a payment code: at most 331 bytes.".to_owned(),
        "payment_ec" => "The EPC guideline asks for error correction M.".to_owned(),
        "crypto_address_empty" | "smart_home_empty" => "Enter an address.".to_owned(),
        "crypto_testnet" => "Mainnet addresses only".to_owned(),
        "crypto_case" => "A Bech32 address is all lower case or all upper case.".to_owned(),
        "crypto_address_invalid" => "This is not a Bitcoin address.".to_owned(),
        "crypto_amount_decimals" => "An amount has at most 8 decimals.".to_owned(),
        "social_profile_empty" => "Enter a profile.".to_owned(),
        "social_credentials" => "The link holds a user name or a password.".to_owned(),
        "social_host" => "This link is not on the platform's own site.".to_owned(),
        "social_name_chars" => "This name has characters the platform does not use.".to_owned(),
        "social_whatsapp_number" => "Enter a phone number.".to_owned(),
        "social_mastodon" => "Write the profile as @name@server.".to_owned(),
        "smart_home_https" => "An HTTPS endpoint needs an http or https address.".to_owned(),
        "smart_home_script" => "A deep link cannot use this scheme.".to_owned(),
        "smart_home_secret" => "Anyone who sees the printed code can read this secret".to_owned(),
        "product_gtin_empty" => "Enter a GTIN.".to_owned(),
        "product_gtin_chars" => "A GTIN has digits only.".to_owned(),
        "product_gtin_length" => "A GTIN has 8, 12, 13 or 14 digits.".to_owned(),
        "product_gtin_check" => "The check digit does not match".to_owned(),
        "product_resolver_invalid" => {
            "The resolver is an http or https address without a query.".to_owned()
        }
        "product_lot_long" | "product_serial_long" => "At most 20 characters.".to_owned(),
        "product_lot_chars" | "product_serial_chars" => {
            "This has characters outside the GS1 character set.".to_owned()
        }
        "product_expiry_invalid" => "This is not a date between 2000 and 2099.".to_owned(),
        "json_empty" => "Enter a text to encode.".to_owned(),
        "json_invalid" => format!(
            "Not valid JSON: line {}, column {}",
            entries.first().copied().unwrap_or(0),
            first
                .limit
                .as_ref()
                .and_then(ParamValue::count)
                .unwrap_or(0)
        ),
        _ => return None,
    })
}

/// "Phone 2 has", "Phones 1 and 3 have": the entries a problem names.
fn numbered(noun: &str, entries: &[u32], one: &str, many: &str) -> String {
    match entries {
        [] => format!("A {} {one}", noun.to_lowercase()),
        [single] => format!("{noun} {single} {one}"),
        [rest @ .., last] => format!(
            "{noun}s {} and {last} {many}",
            rest.iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// A button in a problem line that writes the fix (criterion 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fix {
    /// The button's text ("Use https://").
    pub label: &'static str,
    /// The row the fix writes to when it is not the row the problem sits under ("ec").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<&'static str>,
    /// The text the field takes when the button is pressed.
    pub value: String,
}

/// The fix for the problem `id` of a field now holding `current`, `None` when there is none.
#[must_use]
pub fn fix_for(id: &str, current: &str) -> Option<Fix> {
    match id {
        "url_no_scheme" => Some(Fix {
            label: "Use https://",
            key: None,
            value: format!("https://{}", current.trim()),
        }),
        "location_decimal_comma" => Some(Fix {
            label: "Use a decimal point",
            key: None,
            value: with_decimal_point(current),
        }),
        "payment_ec" => Some(Fix {
            label: "Set to M",
            key: Some("ec"),
            value: "m".to_owned(),
        }),
        _ => None,
    }
}

/// The bytes of the payload against what the symbol holds (criterion 9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Readout {
    /// The payload size in UTF-8 bytes.
    pub bytes: usize,
    /// The most bytes version 40 holds at the level.
    pub capacity: usize,
    /// The error-correction letter ("M").
    pub level: char,
    /// The QR version the payload needs, `None` when it does not fit.
    pub version: Option<usize>,
}

/// The readout of the stored `params` of a QR code.
#[must_use]
pub fn readout(params: &StoredParams) -> Readout {
    let text = |key: &str| {
        params
            .get(key)
            .and_then(ParamValue::from_stored)
            .and_then(|value| value.text().map(str::to_owned))
    };
    let level = params
        .get("ec")
        .and_then(ParamValue::from_stored)
        .and_then(|value| value.choice().and_then(EcLevel::from_id))
        .unwrap_or(EcLevel::M);
    let found = curvyo_codes_core::content::readout(&text("content").unwrap_or_default(), level);
    Readout {
        bytes: found.bytes,
        capacity: found.capacity,
        level: level.letter(),
        version: found.version,
    }
}

/// Import into the form (criterion 24): offered for a Raw text that is a vCard.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ImportOffer {
    /// The property names of the lines the form cannot place, in order; when there are any,
    /// nothing converts and the maker can only keep the raw text.
    pub not_kept: Vec<String>,
    /// `[key, value]` pairs for `set_generated_values`: the type first, then every field of the card.
    pub values: Vec<(String, serde_json::Value)>,
}

/// What the view of a QR code adds beside its rows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ContentView {
    /// The bytes against the capacity.
    pub readout: Readout,
    /// For Raw text that reads as a URL: `use_url` when the URL type writes the same bytes,
    /// `url_changes` when it would not; `None` otherwise (criterion 8).
    pub suggestion: Option<&'static str>,
    /// Whether the content is a secret that stays out of a preset unless the maker keeps it
    /// (criterion 11b): a Wi-Fi code.
    pub sensitive: bool,
    /// The payload with its password hidden, for the Encoded content while Show is off (criterion
    /// 15); `None` for a payload with nothing to hide.
    pub masked: Option<String>,
    /// Import into the form, `None` unless the payload is a vCard in Raw text.
    pub import: Option<ImportOffer>,
    /// The provider of a typed Media link (`YouTube`), shown as a muted word; `None` otherwise.
    pub provider: Option<&'static str>,
    /// What Compact does to a typed JSON text, `None` when it is no JSON or already compact.
    pub compact: Option<Compact>,
}

/// The result of Compact for a JSON text: the text to write and the bytes it saves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Compact {
    /// The text without the white space outside its strings.
    pub text: String,
    /// The UTF-8 bytes saved.
    pub saved: usize,
}

/// The types whose content is a secret (criterion 11b): Wi-Fi, Payment and Crypto.
const SENSITIVE: [ContentType; 3] = [ContentType::Wifi, ContentType::Payment, ContentType::Crypto];

/// Whether the QR code with the stored `params` carries a secret: a typed Wi-Fi, Payment or Crypto
/// code, or Raw text that is such a payload.
#[must_use]
pub fn is_sensitive(params: &StoredParams) -> bool {
    let value = |key: &str| params.get(key).and_then(ParamValue::from_stored);
    let raw = value("content_raw")
        .and_then(|v| v.switch())
        .unwrap_or(true);
    let typed = value("content_type").and_then(|v| v.choice().and_then(ContentType::from_id));
    if let Some(ty) = typed.filter(|_| !raw) {
        return SENSITIVE.contains(&ty);
    }
    let payload = value("content")
        .and_then(|v| v.text().map(str::to_owned))
        .unwrap_or_default();
    SENSITIVE.iter().any(|ty| read(*ty, &payload).is_some())
}

/// The offer to import a vCard `payload` into the form.
fn import_offer(payload: &str) -> Option<ImportOffer> {
    let found = import(payload)?;
    let card = Content::Contact(Box::new(found.contact));
    let mut values = vec![("content_type".to_owned(), serde_json::json!("contact"))];
    for (key, value) in fields_of(&card) {
        let json = match value {
            ParamValue::Text(text) | ParamValue::Choice(text) => serde_json::Value::from(text),
            ParamValue::Switch(on) => serde_json::Value::from(on),
            ParamValue::Entries(_) => value.to_stored()["entries"].clone(),
            _ => continue,
        };
        values.push((key.to_owned(), json));
    }
    Some(ImportOffer {
        not_kept: found.not_kept,
        values,
    })
}

/// Compact for `text`: only when it parses and the white space outside strings is not already gone.
fn compact_of(text: &str) -> Option<Compact> {
    let compacted = curvyo_codes_core::content::compact_json(text)?;
    (compacted.len() < text.len()).then(|| Compact {
        saved: text.len() - compacted.len(),
        text: compacted,
    })
}

/// The view of the typed content of a QR code with the stored `params`.
#[must_use]
pub fn view(params: &StoredParams) -> ContentView {
    let value = |key: &str| params.get(key).and_then(ParamValue::from_stored);
    let text = |key: &str| {
        value(key)
            .and_then(|v| v.text().map(str::to_owned))
            .unwrap_or_default()
    };
    // A stored code without the keys is Raw text; an unknown type id is too (spec S6).
    let raw = value("content_raw")
        .and_then(|v| v.switch())
        .unwrap_or(true);
    let ty = value("content_type").and_then(|v| v.choice().and_then(ContentType::from_id));
    let payload = text("content");
    let typed = ty.filter(|_| !raw);
    // Only a Raw text code that reads as a link has a suggestion (criterion 8).
    let suggestion = if typed.is_some() {
        None
    } else {
        read(ContentType::Url, &payload)
            .filter(|content| build(content).is_ok())
            .map(|_| {
                if read_exact(ContentType::Url, &payload).is_some() {
                    "use_url"
                } else {
                    "url_changes"
                }
            })
    };
    let sensitive = is_sensitive(params);
    ContentView {
        readout: readout(params),
        suggestion,
        sensitive,
        masked: sensitive.then(|| mask_secret(&payload)).flatten(),
        import: typed.is_none().then(|| import_offer(&payload)).flatten(),
        provider: (typed == Some(ContentType::Media))
            .then(|| curvyo_codes_core::content::media_provider(&text("media_url")))
            .flatten(),
        compact: (typed == Some(ContentType::Json))
            .then(|| compact_of(&text("json_text")))
            .flatten(),
    }
}

/// The position a pasted text holds as the two decimal texts of the coordinate fields
/// (criterion 29): the shell asks, the core's parser answers.
#[must_use]
pub fn pasted_coordinates(text: &str) -> Option<(String, String)> {
    curvyo_codes_core::content::parse_coordinates(text)
        .map(|found| (found.latitude, found.longitude))
}

/// A typed calendar date (`kind` `date`) or time (`time`) as the form writes it back (`2026-12-24`,
/// `17:00`), `None` for text that reads as neither: the shell asks before it computes the zone's
/// offsets, so it never parses a date a second time.
#[must_use]
pub fn normalised_calendar_text(kind: &str, text: &str) -> Option<String> {
    match kind {
        "date" => curvyo_codes_core::content::normalised_date(text),
        "time" => curvyo_codes_core::content::normalised_time(text),
        _ => None,
    }
}
