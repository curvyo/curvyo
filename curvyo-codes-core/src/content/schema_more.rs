//! The rows of the nine types of slice 3 (Calendar, Payment, Crypto, Social, Media, File, Product,
//! Smart home, JSON): keys are file format (ADR 0108 decision 3), one `<type>_<field>` each.

use curvyo_extension_core::{ChoiceOption, Param, ParamKind, ParamValue, ShownWhen, TextInput};

use super::schema::{FORM, LINE, MULTILINE, choice_row, field, plain, switch_row};
use super::social::PLATFORMS;
use crate::rows::{content, row, shown};

macro_rules! form {
    ($name:ident, $id:literal) => {
        const $name: ShownWhen = ShownWhen::All {
            conditions: &[
                FORM,
                ShownWhen::Is {
                    key: "content_type",
                    choice: $id,
                },
            ],
        };
    };
}
macro_rules! form_and {
    ($name:ident, $id:literal, $also:expr) => {
        const $name: ShownWhen = ShownWhen::All {
            conditions: &[
                FORM,
                ShownWhen::Is {
                    key: "content_type",
                    choice: $id,
                },
                $also,
            ],
        };
    };
}

form!(CALENDAR, "calendar");
form!(PAYMENT, "payment");
form!(CRYPTO, "crypto");
form!(SOCIAL, "social");
form!(MEDIA, "media");
form!(FILE, "file");
form!(PRODUCT, "product");
form!(SMART_HOME, "smart_home");
form!(JSON, "json");
form_and!(
    CALENDAR_TIMED,
    "calendar",
    ShownWhen::Off {
        key: "calendar_all_day"
    }
);
form_and!(
    CALENDAR_LOCAL,
    "calendar",
    ShownWhen::Is {
        key: "calendar_zone",
        choice: "local"
    }
);
form_and!(
    CALENDAR_AMBIGUOUS,
    "calendar",
    ShownWhen::On {
        key: "calendar_ambiguous"
    }
);
form_and!(
    PRODUCT_PAGE,
    "product",
    ShownWhen::Is {
        key: "product_mode",
        choice: "page"
    }
);
form_and!(
    PRODUCT_GTIN,
    "product",
    ShownWhen::Any {
        conditions: &[
            ShownWhen::Is {
                key: "product_mode",
                choice: "gtin"
            },
            ShownWhen::Is {
                key: "product_mode",
                choice: "link"
            }
        ]
    }
);
form_and!(
    PRODUCT_LINK,
    "product",
    ShownWhen::Is {
        key: "product_mode",
        choice: "link"
    }
);
/// A row nothing shows: state the shell writes with an edit, and a row that only reads.
const NEVER: ShownWhen = ShownWhen::Any { conditions: &[] };

const ZONES: &[ChoiceOption] = &[
    plain("local", "This computer"),
    plain("utc", "UTC"),
    ChoiceOption {
        id: "floating",
        label: "Floating",
        detail: Some("the scanner's local time"),
        group: None,
    },
];
const FOLDS: &[ChoiceOption] = &[
    plain("ask", "Not chosen"),
    plain("before", "Before"),
    plain("after", "After"),
];
const EPC_VERSIONS: &[ChoiceOption] = &[plain("v2", "002"), plain("v1", "001")];
const REMITTANCE: &[ChoiceOption] = &[plain("reference", "Reference"), plain("message", "Message")];
const PRODUCT_MODES: &[ChoiceOption] = &[
    plain("page", "Web page"),
    plain("gtin", "GTIN"),
    plain("link", "GS1 Digital Link"),
];
const SMART_MODES: &[ChoiceOption] =
    &[plain("https", "HTTPS endpoint"), plain("deep", "Deep link")];

const DECIMAL: (bool, TextInput) = (false, TextInput::Decimal);
const URL: (bool, TextInput) = (false, TextInput::Url);
const DATE: (bool, TextInput) = (false, TextInput::Date);
const TIME: (bool, TextInput) = (false, TextInput::Time);

/// A read-only text row: its stored value is shown, never edited.
fn read_only(key: &'static str, label: &'static str, default: &str, form: ShownWhen) -> Param {
    let mut param = shown(
        row(
            key,
            label,
            ParamKind::Text {
                multiline: false,
                input: TextInput::Plain,
            },
            ParamValue::Text(default.to_owned()),
        ),
        form,
    );
    param.editable_when = Some(NEVER);
    param
}

/// A text row the shell writes with an edit; it has no row in the form.
fn hidden(key: &'static str, label: &'static str) -> Param {
    field(key, label, LINE, NEVER)
}

fn calendar_rows() -> Vec<Param> {
    let mut ambiguous = switch_row("calendar_ambiguous", "Repeated hour", NEVER);
    ambiguous.default = ParamValue::Switch(false);
    let mut fold = choice_row(
        "calendar_fold",
        "Repeated hour",
        FOLDS,
        "ask",
        CALENDAR_AMBIGUOUS,
    );
    fold.tooltip = "The time happens twice when the clocks go back: before or after the change";
    vec![
        field("calendar_title", "Title", LINE, CALENDAR),
        field("calendar_start_date", "Start", DATE, CALENDAR),
        field("calendar_start_time", "Start time", TIME, CALENDAR_TIMED),
        field("calendar_end_date", "End", DATE, CALENDAR),
        field("calendar_end_time", "End time", TIME, CALENDAR_TIMED),
        switch_row("calendar_all_day", "All day", CALENDAR),
        choice_row("calendar_zone", "Time zone", ZONES, "local", CALENDAR),
        content(read_only("calendar_zone_name", "Zone", "", CALENDAR_LOCAL)),
        fold,
        field("calendar_location", "Location", LINE, CALENDAR),
        field("calendar_description", "Description", MULTILINE, CALENDAR),
        field("calendar_url", "URL", URL, CALENDAR),
        hidden("calendar_start_offset", "Start offset"),
        hidden("calendar_end_offset", "End offset"),
        ambiguous,
    ]
}

fn payment_rows() -> Vec<Param> {
    vec![
        choice_row(
            "payment_version",
            "EPC version",
            EPC_VERSIONS,
            "v2",
            PAYMENT,
        ),
        field("payment_name", "Recipient name", LINE, PAYMENT),
        field("payment_iban", "IBAN", LINE, PAYMENT),
        field("payment_bic", "BIC", LINE, PAYMENT),
        field("payment_amount", "Amount", DECIMAL, PAYMENT),
        field("payment_purpose", "Purpose code", LINE, PAYMENT),
        choice_row(
            "payment_remit_kind",
            "Remittance",
            REMITTANCE,
            "reference",
            PAYMENT,
        ),
        field("payment_remit", "Text", LINE, PAYMENT),
        field("payment_info", "Information", LINE, PAYMENT),
    ]
}

fn product_rows() -> Vec<Param> {
    let mut resolver = field("product_resolver", "Resolver", URL, PRODUCT_LINK);
    resolver.default = ParamValue::Text(super::DEFAULT_RESOLVER.to_owned());
    vec![
        choice_row("product_mode", "Mode", PRODUCT_MODES, "page", PRODUCT),
        field("product_url", "URL", URL, PRODUCT_PAGE),
        field("product_gtin", "GTIN", DECIMAL, PRODUCT_GTIN),
        field("product_lot", "Lot or batch", LINE, PRODUCT_LINK),
        field("product_serial", "Serial", LINE, PRODUCT_LINK),
        field("product_expiry", "Expiry", DATE, PRODUCT_LINK),
        resolver,
    ]
}

/// The text of the read-only Network row: the build's constant, written on every generation so a
/// later wording never leaves the old text in an old file (architect review 2026-12-04 item 3).
pub(crate) const CRYPTO_NETWORK: &str = "Bitcoin (bitcoin:, BIP-21)";

/// The rows of the nine types in picker order, for the Content group.
pub(super) fn rows() -> Vec<Param> {
    let mut rows = calendar_rows();
    rows.extend(payment_rows());
    rows.extend([
        content(read_only(
            "crypto_network",
            "Network",
            CRYPTO_NETWORK,
            CRYPTO,
        )),
        field("crypto_address", "Address", MULTILINE, CRYPTO),
        field("crypto_amount", "Amount", DECIMAL, CRYPTO),
        field("crypto_label", "Label", LINE, CRYPTO),
        field("crypto_message", "Message", LINE, CRYPTO),
        choice_row(
            "social_platform",
            "Platform",
            PLATFORMS,
            "instagram",
            SOCIAL,
        ),
        field("social_profile", "Profile", LINE, SOCIAL),
        field("media_url", "Media URL", URL, MEDIA),
        field("file_url", "File URL", URL, FILE),
        field("file_label", "Label", LINE, FILE),
    ]);
    rows.extend(product_rows());
    rows.extend([
        choice_row("smart_home_mode", "Mode", SMART_MODES, "https", SMART_HOME),
        field("smart_home_address", "Address", URL, SMART_HOME),
        field("json_text", "JSON", MULTILINE, JSON),
        {
            let mut validate = switch_row("json_validate", "Validate", JSON);
            validate.default = ParamValue::Switch(true);
            validate
        },
    ]);
    rows
}
