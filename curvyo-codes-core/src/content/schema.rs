//! The QR code's Content groups: the type, the fields of each type and the Encoded content row
//! (the keys are file format, ADR 0108 decision 3).

use curvyo_extension_core::{
    ChoiceOption, EntryField, Param, ParamGroup, ParamKind, ParamValue, ShownWhen, TextInput,
};

use super::social::PLATFORMS;
use super::vcard::{
    MAX_ADDRESSES, MAX_EMAILS, MAX_PHONES, MAX_SOCIAL, MAX_WEBSITES, PHONE_KINDS, PLACE_KINDS,
};
use crate::qr::schema::DEFAULT_CONTENT;
use crate::rows::{choice, content, row, shown, switch, text};

const fn typed(
    id: &'static str,
    label: &'static str,
    detail: &'static str,
    group: &'static str,
) -> ChoiceOption {
    ChoiceOption {
        id,
        label,
        detail: Some(detail),
        group: Some(group),
    }
}

/// The type picker: grouped, with the format as a detail (UX notes of `0170` section 2).
const TYPES: &[ChoiceOption] = &[
    typed("text", "Text", "plain text", "Basics"),
    typed("url", "URL", "https://", "Basics"),
    typed("wifi", "Wi-Fi", "WIFI:", "Basics"),
    typed("contact", "Contact", "vCard", "Contact"),
    typed("phone", "Phone", "tel:", "Contact"),
    typed("email", "Email", "mailto:", "Contact"),
    typed("sms", "SMS", "sms:", "Contact"),
    typed("calendar", "Calendar", "iCalendar", "Events and places"),
    typed(
        "location",
        "Location",
        "geo: or map link",
        "Events and places",
    ),
    typed("payment", "Payment", "EPC QR, SEPA", "Payments"),
    typed("crypto", "Crypto", "bitcoin: (BIP-21)", "Payments"),
    typed("social", "Social", "profile link", "Links and data"),
    typed("media", "Media", "link", "Links and data"),
    typed("file", "File", "link", "Links and data"),
    typed("product", "Product", "GTIN, GS1 link", "Links and data"),
    typed("smart_home", "Smart home", "link", "Links and data"),
    typed("json", "JSON", "JSON", "Links and data"),
];

pub(super) const fn plain(id: &'static str, label: &'static str) -> ChoiceOption {
    ChoiceOption {
        id,
        label,
        detail: None,
        group: None,
    }
}

const SECURITY: &[ChoiceOption] = &[
    plain("wpa", "WPA/WPA2/WPA3"),
    plain("sae", "WPA3 only"),
    plain("wep", "WEP"),
    plain("none", "None"),
];
const VERSIONS: &[ChoiceOption] = &[plain("v3", "vCard 3.0"), plain("v4", "vCard 4.0")];
const MODES: &[ChoiceOption] = &[plain("geo", "Geo link"), plain("map", "Map link")];
const MAPS: &[ChoiceOption] = &[
    ChoiceOption {
        id: "osm",
        label: "OpenStreetMap",
        detail: Some("openstreetmap.org"),
        group: None,
    },
    ChoiceOption {
        id: "google",
        label: "Google Maps",
        detail: Some("google.com"),
        group: None,
    },
    ChoiceOption {
        id: "apple",
        label: "Apple Maps",
        detail: Some("maps.apple.com"),
        group: None,
    },
];

const NUMBER: &[EntryField] = &[EntryField {
    key: "number",
    label: "Number",
    input: TextInput::Phone,
}];
const ADDRESS: &[EntryField] = &[EntryField {
    key: "address",
    label: "Address",
    input: TextInput::Email,
}];
const POSTAL: &[EntryField] = &[
    EntryField {
        key: "pobox",
        label: "PO box",
        input: TextInput::Plain,
    },
    EntryField {
        key: "extended",
        label: "Extended address",
        input: TextInput::Plain,
    },
    EntryField {
        key: "street",
        label: "Street",
        input: TextInput::Plain,
    },
    EntryField {
        key: "city",
        label: "City",
        input: TextInput::Plain,
    },
    EntryField {
        key: "region",
        label: "Region",
        input: TextInput::Plain,
    },
    EntryField {
        key: "postal",
        label: "Postal code",
        input: TextInput::Plain,
    },
    EntryField {
        key: "country",
        label: "Country",
        input: TextInput::Plain,
    },
];
const WEBSITE: &[EntryField] = &[EntryField {
    key: "url",
    label: "Website",
    input: TextInput::Url,
}];
const PROFILE: &[EntryField] = &[EntryField {
    key: "profile",
    label: "Profile",
    input: TextInput::Plain,
}];

pub(super) const FORM: ShownWhen = ShownWhen::Off { key: "content_raw" };
const TEXT_FORM: ShownWhen = ShownWhen::All {
    conditions: &[
        FORM,
        ShownWhen::Is {
            key: "content_type",
            choice: "text",
        },
    ],
};
const URL_FORM: ShownWhen = ShownWhen::All {
    conditions: &[
        FORM,
        ShownWhen::Is {
            key: "content_type",
            choice: "url",
        },
    ],
};
const PHONE_FORM: ShownWhen = ShownWhen::All {
    conditions: &[
        FORM,
        ShownWhen::Is {
            key: "content_type",
            choice: "phone",
        },
    ],
};
const EMAIL_FORM: ShownWhen = ShownWhen::All {
    conditions: &[
        FORM,
        ShownWhen::Is {
            key: "content_type",
            choice: "email",
        },
    ],
};
const SMS_FORM: ShownWhen = ShownWhen::All {
    conditions: &[
        FORM,
        ShownWhen::Is {
            key: "content_type",
            choice: "sms",
        },
    ],
};

const WIFI_FORM: ShownWhen = ShownWhen::All {
    conditions: &[
        FORM,
        ShownWhen::Is {
            key: "content_type",
            choice: "wifi",
        },
    ],
};
const CONTACT_FORM: ShownWhen = ShownWhen::All {
    conditions: &[
        FORM,
        ShownWhen::Is {
            key: "content_type",
            choice: "contact",
        },
    ],
};
const LOCATION_FORM: ShownWhen = ShownWhen::All {
    conditions: &[
        FORM,
        ShownWhen::Is {
            key: "content_type",
            choice: "location",
        },
    ],
};
/// The password row hides with an open network, its value kept (criterion 13).
const WIFI_PASSWORD: ShownWhen = ShownWhen::All {
    conditions: &[
        FORM,
        ShownWhen::Is {
            key: "content_type",
            choice: "wifi",
        },
        ShownWhen::Any {
            conditions: &[
                ShownWhen::Is {
                    key: "wifi_security",
                    choice: "wpa",
                },
                ShownWhen::Is {
                    key: "wifi_security",
                    choice: "sae",
                },
                ShownWhen::Is {
                    key: "wifi_security",
                    choice: "wep",
                },
            ],
        },
    ],
};
const MAP_ROW: ShownWhen = ShownWhen::All {
    conditions: &[
        FORM,
        ShownWhen::Is {
            key: "content_type",
            choice: "location",
        },
        ShownWhen::Is {
            key: "location_mode",
            choice: "map",
        },
    ],
};
/// The label shows for the outputs that carry one: a geo link and Apple Maps.
const LABEL_ROW: ShownWhen = ShownWhen::All {
    conditions: &[
        FORM,
        ShownWhen::Is {
            key: "content_type",
            choice: "location",
        },
        ShownWhen::Any {
            conditions: &[
                ShownWhen::Is {
                    key: "location_mode",
                    choice: "geo",
                },
                ShownWhen::Is {
                    key: "location_map",
                    choice: "apple",
                },
            ],
        },
    ],
};

pub(super) const LINE: (bool, TextInput) = (false, TextInput::Plain);
pub(super) const MULTILINE: (bool, TextInput) = (true, TextInput::Plain);

pub(super) fn field(
    key: &'static str,
    label: &'static str,
    kind: (bool, TextInput),
    form: ShownWhen,
) -> Param {
    shown(text(key, label, kind, ""), form)
}

fn type_row() -> Param {
    let mut param = content(row(
        "content_type",
        "Content type",
        ParamKind::Choice { options: TYPES },
        ParamValue::Choice("text".to_owned()),
    ));
    // A new code is a URL (criterion 1); a stored code without the key is Raw text with its bytes.
    param.initial = Some(ParamValue::Choice("url".to_owned()));
    param
}

/// Raw text is the state of a code whose bytes are its own content: every stored code without the
/// key, every code back from another symbology (ADR 0108 decision 3).
fn raw_row() -> Param {
    let mut param = content(row(
        "content_raw",
        "Raw text",
        ParamKind::Switch,
        ParamValue::Switch(true),
    ));
    param.initial = Some(ParamValue::Switch(false));
    param
}

fn url_row() -> Param {
    let mut param = field("url_address", "URL", (false, TextInput::Url), URL_FORM);
    param.initial = Some(ParamValue::Text(DEFAULT_CONTENT.to_owned()));
    param
}

/// The payload row: the text in the code. Read-only (with Copy) while the code is a typed form,
/// editable as Raw text.
fn encoded_row() -> Param {
    let mut param = text("content", "Encoded content", MULTILINE, DEFAULT_CONTENT);
    param.editable_when = Some(ShownWhen::On { key: "content_raw" });
    param
}

fn entries(
    key: &'static str,
    label: &'static str,
    (kinds, fields, max): (&'static [ChoiceOption], &'static [EntryField], u8),
    form: ShownWhen,
) -> Param {
    shown(
        content(row(
            key,
            label,
            ParamKind::Entries { kinds, fields, max },
            ParamValue::Entries(Vec::new()),
        )),
        form,
    )
}

fn secret(key: &'static str, label: &'static str, form: ShownWhen) -> Param {
    shown(text(key, label, (false, TextInput::Secret), ""), form)
}

pub(super) fn choice_row(
    key: &'static str,
    label: &'static str,
    options: &'static [ChoiceOption],
    default: &str,
    form: ShownWhen,
) -> Param {
    shown(content(choice(key, label, options, default)), form)
}

pub(super) fn switch_row(key: &'static str, label: &'static str, form: ShownWhen) -> Param {
    shown(content(switch(key, label)), form)
}

/// The rows of a Wi-Fi network (criterion 13).
fn wifi_rows() -> Vec<Param> {
    vec![
        field("wifi_ssid", "Network name", LINE, WIFI_FORM),
        choice_row("wifi_security", "Security", SECURITY, "wpa", WIFI_FORM),
        secret("wifi_password", "Password", WIFI_PASSWORD),
        switch_row("wifi_hidden", "Hidden network", WIFI_FORM),
    ]
}

/// The first view of a Contact: the compact rows (the rest sits under More fields).
fn contact_rows() -> Vec<Param> {
    let phones = (PHONE_KINDS, NUMBER, MAX_PHONES);
    let emails = (PLACE_KINDS, ADDRESS, MAX_EMAILS);
    vec![
        choice_row("contact_format", "Format", VERSIONS, "v3", CONTACT_FORM),
        field("contact_given", "Given name", LINE, CONTACT_FORM),
        field("contact_family", "Family name", LINE, CONTACT_FORM),
        field("contact_organisation", "Organisation", LINE, CONTACT_FORM),
        field("contact_title", "Title", LINE, CONTACT_FORM),
        entries("contact_phones", "Phones", phones, CONTACT_FORM),
        entries("contact_emails", "Emails", emails, CONTACT_FORM),
    ]
}

/// The place's rows (criterion 27): the coordinates, the output and the label.
fn location_rows() -> Vec<Param> {
    let decimal = (false, TextInput::Decimal);
    vec![
        field("location_lat", "Latitude", decimal, LOCATION_FORM),
        field("location_lon", "Longitude", decimal, LOCATION_FORM),
        choice_row("location_mode", "Mode", MODES, "geo", LOCATION_FORM),
        choice_row("location_map", "Map", MAPS, "osm", MAP_ROW),
        field("location_label", "Label", LINE, LABEL_ROW),
    ]
}

/// The rest of a Contact, folded under More fields.
fn contact_more_rows() -> Vec<Param> {
    let addresses = (PLACE_KINDS, POSTAL, MAX_ADDRESSES);
    let websites: (&[ChoiceOption], &[EntryField], u8) = (&[], WEBSITE, MAX_WEBSITES);
    let profiles = (PLATFORMS, PROFILE, MAX_SOCIAL);
    vec![
        field("contact_prefix", "Prefix", LINE, CONTACT_FORM),
        field("contact_additional", "Additional names", LINE, CONTACT_FORM),
        field("contact_suffix", "Suffix", LINE, CONTACT_FORM),
        field("contact_formatted", "Formatted name", LINE, CONTACT_FORM),
        field("contact_nickname", "Nickname", LINE, CONTACT_FORM),
        field("contact_department", "Department", LINE, CONTACT_FORM),
        field("contact_role", "Role", LINE, CONTACT_FORM),
        entries("contact_addresses", "Addresses", addresses, CONTACT_FORM),
        entries("contact_websites", "Websites", websites, CONTACT_FORM),
        field("contact_note", "Note", MULTILINE, CONTACT_FORM),
        field(
            "contact_birthday",
            "Birthday",
            (false, TextInput::Date),
            CONTACT_FORM,
        ),
        field(
            "contact_photo",
            "Photo URL",
            (false, TextInput::Url),
            CONTACT_FORM,
        ),
        entries("contact_social", "Social profiles", profiles, CONTACT_FORM),
    ]
}

/// The Content group and the More fields group of a QR code.
pub(crate) fn groups() -> Vec<ParamGroup> {
    let mut content = vec![
        type_row(),
        raw_row(),
        field("text_text", "Text", MULTILINE, TEXT_FORM),
        url_row(),
    ];
    content.extend(wifi_rows());
    content.extend(contact_rows());
    content.extend([
        field(
            "phone_number",
            "Number",
            (false, TextInput::Phone),
            PHONE_FORM,
        ),
        field("email_to", "To", (false, TextInput::Email), EMAIL_FORM),
        field("email_subject", "Subject", LINE, EMAIL_FORM),
        field("email_body", "Body", MULTILINE, EMAIL_FORM),
        field("sms_number", "Number", (false, TextInput::Phone), SMS_FORM),
        field("sms_message", "Message", MULTILINE, SMS_FORM),
    ]);
    content.extend(location_rows());
    content.extend(super::schema_more::rows());
    content.push(encoded_row());
    let mut more = vec![
        field("email_cc", "Cc", (false, TextInput::Email), EMAIL_FORM),
        field("email_bcc", "Bcc", (false, TextInput::Email), EMAIL_FORM),
    ];
    more.extend(contact_more_rows());
    vec![
        ParamGroup {
            label: "Content",
            params: content,
        },
        ParamGroup {
            label: "More fields",
            params: more,
        },
    ]
}
