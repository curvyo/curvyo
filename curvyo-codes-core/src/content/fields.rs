//! The key table: which stored keys hold the fields of each type (file format, ADR 0108 decision
//! 3), and the conversion between those keys and a [`Content`].

use curvyo_extension_core::{Entry, ParamValue};

use super::{
    Calendar, CalendarZone, Contact, Content, ContentType, Crypto, EpcVersion, LocationMode,
    MapChoice, Payment, Product, ProductMode, Remittance, VcardVersion, WifiSecurity,
};

/// Where the stored value of a key comes from: `None` for a key that holds nothing (it reads as
/// its empty or default value).
pub type Source<'a> = &'a dyn Fn(&str) -> Option<ParamValue>;

/// The text of `key`; a choice reads as its id.
pub(crate) fn text_of(source: Source<'_>, key: &str) -> String {
    match source(key) {
        Some(ParamValue::Text(text) | ParamValue::Choice(text)) => text,
        _ => String::new(),
    }
}

fn flag_of(source: Source<'_>, key: &str) -> bool {
    matches!(source(key), Some(ParamValue::Switch(true)))
}

fn entries_of(source: Source<'_>, key: &str) -> Vec<Entry> {
    match source(key) {
        Some(ParamValue::Entries(entries)) => entries,
        _ => Vec::new(),
    }
}

/// The stored keys of the fields of `ty`, in form order.
#[must_use]
pub const fn field_keys(ty: ContentType) -> &'static [&'static str] {
    match ty {
        ContentType::Text => &["text_text"],
        ContentType::Url => &["url_address"],
        ContentType::Wifi => &["wifi_ssid", "wifi_security", "wifi_password", "wifi_hidden"],
        ContentType::Contact => &[
            "contact_format",
            "contact_prefix",
            "contact_given",
            "contact_additional",
            "contact_family",
            "contact_suffix",
            "contact_formatted",
            "contact_nickname",
            "contact_organisation",
            "contact_department",
            "contact_title",
            "contact_role",
            "contact_phones",
            "contact_emails",
            "contact_addresses",
            "contact_websites",
            "contact_note",
            "contact_birthday",
            "contact_photo",
            "contact_social",
        ],
        ContentType::Phone => &["phone_number"],
        ContentType::Email => &[
            "email_to",
            "email_cc",
            "email_bcc",
            "email_subject",
            "email_body",
        ],
        ContentType::Sms => &["sms_number", "sms_message"],
        ContentType::Location => &[
            "location_lat",
            "location_lon",
            "location_mode",
            "location_map",
            "location_label",
        ],
        ContentType::Calendar => &[
            "calendar_title",
            "calendar_start_date",
            "calendar_start_time",
            "calendar_end_date",
            "calendar_end_time",
            "calendar_all_day",
            "calendar_zone",
            "calendar_zone_name",
            "calendar_location",
            "calendar_description",
            "calendar_url",
            "calendar_start_offset",
            "calendar_end_offset",
            "calendar_fold",
            "calendar_ambiguous",
        ],
        ContentType::Payment => &[
            "payment_version",
            "payment_name",
            "payment_iban",
            "payment_bic",
            "payment_amount",
            "payment_purpose",
            "payment_remit_kind",
            "payment_remit",
            "payment_info",
        ],
        ContentType::Crypto => &[
            "crypto_address",
            "crypto_amount",
            "crypto_label",
            "crypto_message",
        ],
        ContentType::Social => &["social_platform", "social_profile"],
        ContentType::Media => &["media_url"],
        ContentType::File => &["file_url", "file_label"],
        ContentType::Product => &[
            "product_mode",
            "product_url",
            "product_gtin",
            "product_lot",
            "product_serial",
            "product_expiry",
            "product_resolver",
        ],
        ContentType::SmartHome => &["smart_home_mode", "smart_home_address"],
        ContentType::Json => &["json_text", "json_validate"],
    }
}

#[allow(clippy::too_many_lines)] // one flat arm per type
/// The fields of `ty` as the stored values give them; `source` answers for a key (an absent key
/// is the empty text).
pub fn content_from(ty: ContentType, source: Source<'_>) -> Content {
    let text = |key: &str| text_of(source, key);
    match ty {
        ContentType::Text => Content::Text {
            text: text("text_text"),
        },
        ContentType::Url => Content::Url {
            address: text("url_address"),
        },
        ContentType::Wifi => Content::Wifi {
            ssid: text("wifi_ssid"),
            security: WifiSecurity::from_id(&text("wifi_security")),
            password: text("wifi_password"),
            hidden: flag_of(source, "wifi_hidden"),
        },
        ContentType::Contact => Content::Contact(Box::new(Contact {
            version: VcardVersion::from_id(&text("contact_format")),
            prefix: text("contact_prefix"),
            given: text("contact_given"),
            additional: text("contact_additional"),
            family: text("contact_family"),
            suffix: text("contact_suffix"),
            formatted: text("contact_formatted"),
            nickname: text("contact_nickname"),
            organisation: text("contact_organisation"),
            department: text("contact_department"),
            title: text("contact_title"),
            role: text("contact_role"),
            phones: entries_of(source, "contact_phones"),
            emails: entries_of(source, "contact_emails"),
            addresses: entries_of(source, "contact_addresses"),
            websites: entries_of(source, "contact_websites"),
            social: entries_of(source, "contact_social"),
            note: text("contact_note"),
            birthday: text("contact_birthday"),
            photo: text("contact_photo"),
        })),
        ContentType::Phone => Content::Phone {
            number: text("phone_number"),
        },
        ContentType::Email => Content::Email {
            to: text("email_to"),
            cc: text("email_cc"),
            bcc: text("email_bcc"),
            subject: text("email_subject"),
            body: text("email_body"),
        },
        ContentType::Sms => Content::Sms {
            number: text("sms_number"),
            message: text("sms_message"),
        },
        ContentType::Location => Content::Location {
            latitude: text("location_lat"),
            longitude: text("location_lon"),
            mode: LocationMode::from_id(&text("location_mode")),
            map: MapChoice::from_id(&text("location_map")),
            label: text("location_label"),
        },
        ContentType::Calendar => Content::Calendar(Box::new(Calendar {
            title: text("calendar_title"),
            start_date: text("calendar_start_date"),
            start_time: text("calendar_start_time"),
            end_date: text("calendar_end_date"),
            end_time: text("calendar_end_time"),
            all_day: flag_of(source, "calendar_all_day"),
            zone: CalendarZone::from_id(&text("calendar_zone")),
            location: text("calendar_location"),
            description: text("calendar_description"),
            url: text("calendar_url"),
            zone_name: text("calendar_zone_name"),
            start_offset: text("calendar_start_offset"),
            end_offset: text("calendar_end_offset"),
            fold: text("calendar_fold"),
            ambiguous: flag_of(source, "calendar_ambiguous"),
        })),
        ContentType::Payment => Content::Payment(Box::new(Payment {
            version: EpcVersion::from_id(&text("payment_version")),
            name: text("payment_name"),
            iban: text("payment_iban"),
            bic: text("payment_bic"),
            amount: text("payment_amount"),
            purpose: text("payment_purpose"),
            remittance: Remittance::from_id(&text("payment_remit_kind")),
            remit: text("payment_remit"),
            info: text("payment_info"),
        })),
        ContentType::Crypto => Content::Crypto(Crypto {
            address: text("crypto_address"),
            amount: text("crypto_amount"),
            label: text("crypto_label"),
            message: text("crypto_message"),
        }),
        ContentType::Social => Content::Social {
            platform: text("social_platform"),
            profile: text("social_profile"),
        },
        ContentType::Media => Content::Media {
            url: text("media_url"),
        },
        ContentType::File => Content::File {
            url: text("file_url"),
            label: text("file_label"),
        },
        ContentType::Product => Content::Product(Box::new(Product {
            mode: ProductMode::from_id(&text("product_mode")),
            url: text("product_url"),
            gtin: text("product_gtin"),
            lot: text("product_lot"),
            serial: text("product_serial"),
            expiry: text("product_expiry"),
            resolver: text("product_resolver"),
        })),
        ContentType::SmartHome => Content::SmartHome {
            deep: text("smart_home_mode") == "deep",
            address: text("smart_home_address"),
        },
        ContentType::Json => Content::Json {
            text: text("json_text"),
            // The switch is on unless stored off; an absent key reads on.
            validate: !matches!(source("json_validate"), Some(ParamValue::Switch(false))),
        },
    }
}

fn plain(texts: &[&str]) -> Vec<ParamValue> {
    texts
        .iter()
        .map(|text| ParamValue::Text((*text).to_owned()))
        .collect()
}

#[allow(clippy::too_many_lines)] // one flat arm per type
/// The key and value of every field of `content`, in form order: what a reader's result writes.
#[must_use]
pub fn fields_of(content: &Content) -> Vec<(&'static str, ParamValue)> {
    let keys = field_keys(content.content_type());
    let values: Vec<ParamValue> = match content {
        Content::Text { text } => plain(&[text]),
        Content::Url { address } => plain(&[address]),
        Content::Phone { number } => plain(&[number]),
        Content::Email {
            to,
            cc,
            bcc,
            subject,
            body,
        } => plain(&[to, cc, bcc, subject, body]),
        Content::Sms { number, message } => plain(&[number, message]),
        Content::Wifi {
            ssid,
            security,
            password,
            hidden,
        } => vec![
            ParamValue::Text(ssid.clone()),
            ParamValue::Choice(security.id().to_owned()),
            ParamValue::Text(password.clone()),
            ParamValue::Switch(*hidden),
        ],
        Content::Contact(card) => {
            let mut values = vec![ParamValue::Choice(card.version.id().to_owned())];
            values.extend(plain(&[
                &card.prefix,
                &card.given,
                &card.additional,
                &card.family,
                &card.suffix,
                &card.formatted,
                &card.nickname,
                &card.organisation,
                &card.department,
                &card.title,
                &card.role,
            ]));
            values.extend([
                ParamValue::Entries(card.phones.clone()),
                ParamValue::Entries(card.emails.clone()),
                ParamValue::Entries(card.addresses.clone()),
                ParamValue::Entries(card.websites.clone()),
            ]);
            values.extend(plain(&[&card.note, &card.birthday, &card.photo]));
            values.push(ParamValue::Entries(card.social.clone()));
            values
        }
        Content::Location {
            latitude,
            longitude,
            mode,
            map,
            label,
        } => vec![
            ParamValue::Text(latitude.clone()),
            ParamValue::Text(longitude.clone()),
            ParamValue::Choice(mode.id().to_owned()),
            ParamValue::Choice(map.id().to_owned()),
            ParamValue::Text(label.clone()),
        ],
        Content::Calendar(event) => vec![
            ParamValue::Text(event.title.clone()),
            ParamValue::Text(event.start_date.clone()),
            ParamValue::Text(event.start_time.clone()),
            ParamValue::Text(event.end_date.clone()),
            ParamValue::Text(event.end_time.clone()),
            ParamValue::Switch(event.all_day),
            ParamValue::Choice(event.zone.id().to_owned()),
            ParamValue::Text(event.zone_name.clone()),
            ParamValue::Text(event.location.clone()),
            ParamValue::Text(event.description.clone()),
            ParamValue::Text(event.url.clone()),
            ParamValue::Text(event.start_offset.clone()),
            ParamValue::Text(event.end_offset.clone()),
            ParamValue::Choice(event.fold.clone()),
            ParamValue::Switch(event.ambiguous),
        ],
        Content::Payment(transfer) => vec![
            ParamValue::Choice(transfer.version.id().to_owned()),
            ParamValue::Text(transfer.name.clone()),
            ParamValue::Text(transfer.iban.clone()),
            ParamValue::Text(transfer.bic.clone()),
            ParamValue::Text(transfer.amount.clone()),
            ParamValue::Text(transfer.purpose.clone()),
            ParamValue::Choice(transfer.remittance.id().to_owned()),
            ParamValue::Text(transfer.remit.clone()),
            ParamValue::Text(transfer.info.clone()),
        ],
        Content::Crypto(link) => plain(&[&link.address, &link.amount, &link.label, &link.message]),
        Content::Social { platform, profile } => vec![
            ParamValue::Choice(platform.clone()),
            ParamValue::Text(profile.clone()),
        ],
        Content::Media { url } => plain(&[url]),
        Content::File { url, label } => plain(&[url, label]),
        Content::Product(product) => {
            let mut values = vec![ParamValue::Choice(product.mode.id().to_owned())];
            values.extend(plain(&[
                &product.url,
                &product.gtin,
                &product.lot,
                &product.serial,
                &product.expiry,
                &product.resolver,
            ]));
            values
        }
        Content::SmartHome { deep, address } => vec![
            ParamValue::Choice(if *deep { "deep" } else { "https" }.to_owned()),
            ParamValue::Text(address.clone()),
        ],
        Content::Json { text, validate } => {
            vec![
                ParamValue::Text(text.clone()),
                ParamValue::Switch(*validate),
            ]
        }
    };
    keys.iter().copied().zip(values).collect()
}
