//! The typed content of a QR code: the type a code is for, its fields and the payload text built
//! from them (ADR 0108, `specs/0170-qr-studio`).
//!
//! Slices 1 to 3 have seventeen types (Text, URL, Wi-Fi, Contact, Phone, Email, SMS, Location, Calendar,
//! Payment, Crypto, Social, Media, File, Product, Smart home, JSON). [`build`] is a pure function from fields to
//! the payload bytes or to the field problems that stop it; [`read`] and [`read_exact`] go the other
//! way for a type pick and for an Edit raw commit. No clock, randomness, I/O or float formatting.

mod bip21;
mod epc;
mod fields;
mod ical;
mod links;
mod location;
mod product;
mod punycode;
mod read;
pub(crate) mod schema;
mod schema_more;
pub(crate) use schema_more::CRYPTO_NETWORK;
mod social;
mod uri;
mod vcard;
mod vcard_read;
mod wifi;

pub use bip21::Crypto;
pub use epc::{EpcVersion, MAX_BYTES as EPC_MAX_BYTES, Payment, Remittance, iban_checksum_holds};
pub use fields::{Source, content_from, field_keys, fields_of};
pub use ical::{Calendar, CalendarZone, normalised_date, normalised_time};
pub use links::{compact as compact_json, json_error, media_provider};
pub use location::{Coordinates, LocationMode, MapChoice, parse_coordinates, with_decimal_point};
pub use product::{DEFAULT_RESOLVER, Product, ProductMode, gtin_check_holds};
pub use punycode::host_to_ascii;
pub use read::{read, read_exact};
pub use uri::{percent_decode, percent_encode};
pub use vcard::{
    Contact, MAX_ADDRESSES, MAX_EMAILS, MAX_PHONES, MAX_SOCIAL, MAX_WEBSITES, VcardVersion,
    automatic_name, fold, normalised_birthday, unfold,
};
pub use vcard_read::{Import, import};
pub use wifi::{WifiSecurity, mask_secret};

use crate::qr::{EcLevel, encode};

/// What a code is for. The ids are file format (ADR 0108 decision 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentType {
    /// Plain text.
    Text,
    /// A web address.
    Url,
    /// A Wi-Fi network (`WIFI:`).
    Wifi,
    /// A contact card (vCard).
    Contact,
    /// A phone number (`tel:`).
    Phone,
    /// An email draft (`mailto:`).
    Email,
    /// A text message draft (`sms:`).
    Sms,
    /// A place (`geo:` or a map link).
    Location,
    /// An event (`VCALENDAR`).
    Calendar,
    /// A SEPA transfer (EPC QR code).
    Payment,
    /// A Bitcoin payment link (BIP-21).
    Crypto,
    /// A social profile link.
    Social,
    /// A media link.
    Media,
    /// A file link.
    File,
    /// A product code (GTIN or GS1 Digital Link).
    Product,
    /// A smart home link.
    SmartHome,
    /// JSON text.
    Json,
}

impl ContentType {
    /// Every type a build has, in picker order.
    pub const ALL: [Self; 17] = [
        Self::Text,
        Self::Url,
        Self::Wifi,
        Self::Contact,
        Self::Phone,
        Self::Email,
        Self::Sms,
        Self::Calendar,
        Self::Location,
        Self::Payment,
        Self::Crypto,
        Self::Social,
        Self::Media,
        Self::File,
        Self::Product,
        Self::SmartHome,
        Self::Json,
    ];

    /// The stored id (`"url"`).
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Url => "url",
            Self::Wifi => "wifi",
            Self::Contact => "contact",
            Self::Phone => "phone",
            Self::Email => "email",
            Self::Sms => "sms",
            Self::Location => "location",
            Self::Calendar => "calendar",
            Self::Payment => "payment",
            Self::Crypto => "crypto",
            Self::Social => "social",
            Self::Media => "media",
            Self::File => "file",
            Self::Product => "product",
            Self::SmartHome => "smart_home",
            Self::Json => "json",
        }
    }

    /// The type a stored id names.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|ty| ty.id() == id)
    }
}

/// The fields of one type, as the maker typed them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// Plain text.
    Text {
        /// The text.
        text: String,
    },
    /// A web address.
    Url {
        /// The address as typed.
        address: String,
    },
    /// A phone number.
    Phone {
        /// The number as typed.
        number: String,
    },
    /// An email draft.
    Email {
        /// The addresses, comma separated.
        to: String,
        /// The copy addresses.
        cc: String,
        /// The blind copy addresses.
        bcc: String,
        /// The subject.
        subject: String,
        /// The body.
        body: String,
    },
    /// A text message draft.
    Sms {
        /// The number as typed.
        number: String,
        /// The message.
        message: String,
    },
    /// A Wi-Fi network.
    Wifi {
        /// The network name.
        ssid: String,
        /// How it is secured.
        security: WifiSecurity,
        /// The password (ignored for an open network).
        password: String,
        /// Whether the network does not announce its name.
        hidden: bool,
    },
    /// A contact card.
    Contact(Box<Contact>),
    /// A place.
    Location {
        /// The latitude as typed, decimal degrees.
        latitude: String,
        /// The longitude as typed.
        longitude: String,
        /// A `geo:` URI or a map link.
        mode: LocationMode,
        /// The map service of a map link.
        map: MapChoice,
        /// The label of the place.
        label: String,
    },
    /// An event.
    Calendar(Box<Calendar>),
    /// A SEPA transfer.
    Payment(Box<Payment>),
    /// A Bitcoin link.
    Crypto(Crypto),
    /// A social profile.
    Social {
        /// The platform id.
        platform: String,
        /// The name or link as typed.
        profile: String,
    },
    /// A media link.
    Media {
        /// The address as typed.
        url: String,
    },
    /// A file link.
    File {
        /// The address as typed.
        url: String,
        /// The label (a layer name, never encoded).
        label: String,
    },
    /// A product code.
    Product(Box<Product>),
    /// A smart home link.
    SmartHome {
        /// Whether it is a deep link (else an https endpoint).
        deep: bool,
        /// The address as typed.
        address: String,
    },
    /// JSON text.
    Json {
        /// The text.
        text: String,
        /// Whether a syntax error is a note.
        validate: bool,
    },
}

impl Content {
    /// The type of these fields.
    #[must_use]
    pub const fn content_type(&self) -> ContentType {
        match self {
            Self::Text { .. } => ContentType::Text,
            Self::Url { .. } => ContentType::Url,
            Self::Phone { .. } => ContentType::Phone,
            Self::Email { .. } => ContentType::Email,
            Self::Sms { .. } => ContentType::Sms,
            Self::Wifi { .. } => ContentType::Wifi,
            Self::Contact(_) => ContentType::Contact,
            Self::Location { .. } => ContentType::Location,
            Self::Calendar(_) => ContentType::Calendar,
            Self::Payment(_) => ContentType::Payment,
            Self::Crypto(_) => ContentType::Crypto,
            Self::Social { .. } => ContentType::Social,
            Self::Media { .. } => ContentType::Media,
            Self::File { .. } => ContentType::File,
            Self::Product(_) => ContentType::Product,
            Self::SmartHome { .. } => ContentType::SmartHome,
            Self::Json { .. } => ContentType::Json,
        }
    }
}

/// One problem with one field: an error that stops the build, or a note that does not. Never the
/// content, only the field's key, which entry of a list, the problem's id and a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldProblem {
    /// The stored key of the field (`email_to`).
    pub key: &'static str,
    /// The entry of a list the problem is in (1 based), `None` for a field.
    pub entry: Option<u32>,
    /// What is wrong (`url_no_scheme`).
    pub id: &'static str,
    /// The limit the value breaks, `None` when there is none.
    pub limit: Option<u32>,
    /// A fixed word the sentence names (the country of an IBAN), `None` when there is none.
    pub subject: Option<&'static str>,
}

impl FieldProblem {
    pub(crate) const fn new(key: &'static str, id: &'static str) -> Self {
        Self {
            key,
            entry: None,
            id,
            limit: None,
            subject: None,
        }
    }

    pub(crate) const fn with_limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    pub(crate) const fn with_entry(mut self, entry: u32) -> Self {
        self.entry = Some(entry);
        self
    }
}

/// The text a code carries and the notes about it (problems that do not stop the build).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payload {
    /// The payload bytes as text, byte for byte what the symbol carries.
    pub text: String,
    /// What the maker should know: a warning or an info, by id.
    pub notes: Vec<FieldProblem>,
}

pub(crate) type Built = Result<Payload, Vec<FieldProblem>>;

/// The payload of `content`.
///
/// # Errors
/// The field problems that stop it: a required field empty, a value the type cannot carry.
pub fn build(content: &Content) -> Result<Payload, Vec<FieldProblem>> {
    match content {
        Content::Text { text } => {
            if text.is_empty() {
                return Err(vec![FieldProblem::new("text_text", "text_empty")]);
            }
            Ok(Payload {
                text: uri::lf(text),
                notes: Vec::new(),
            })
        }
        Content::Url { address } => uri::url("url_address", address),
        Content::Phone { number } => uri::phone("phone_number", number),
        Content::Email {
            to,
            cc,
            bcc,
            subject,
            body,
        } => uri::email(&uri::Mail {
            to,
            cc,
            bcc,
            subject,
            body,
        }),
        Content::Sms { number, message } => uri::sms("sms_number", "sms_message", number, message),
        Content::Wifi {
            ssid,
            security,
            password,
            hidden,
        } => wifi::build(ssid, *security, password, *hidden),
        Content::Contact(contact) => vcard::build(contact),
        Content::Location {
            latitude,
            longitude,
            mode,
            map,
            label,
        } => location::build(latitude, longitude, *mode, *map, label),
        Content::Calendar(event) => ical::build(event),
        Content::Payment(transfer) => epc::build(transfer),
        Content::Crypto(link) => bip21::build(link),
        Content::Social { platform, profile } => links::social(platform, profile),
        Content::Media { url } => links::media(url),
        Content::File { url, .. } => links::file(url),
        Content::Product(product) => product::build(product),
        Content::SmartHome { deep, address } => links::smart_home(*deep, address),
        Content::Json { text, validate } => links::json(text, *validate),
    }
}

/// How full a symbol is: the payload bytes against what version 40 holds at the level, and the
/// version it needs (criterion 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Readout {
    /// The payload size in UTF-8 bytes.
    pub bytes: usize,
    /// The most bytes version 40 holds at the level.
    pub capacity: usize,
    /// The level.
    pub level: EcLevel,
    /// The QR version the payload needs at the level, `None` when it does not fit or is empty.
    pub version: Option<usize>,
}

/// The [`Readout`] of `content` at `level`.
#[must_use]
pub fn readout(content: &str, level: EcLevel) -> Readout {
    Readout {
        bytes: content.len(),
        capacity: level.capacity_bytes(),
        level,
        version: encode(content, level).ok().map(|grid| grid.version()),
    }
}
