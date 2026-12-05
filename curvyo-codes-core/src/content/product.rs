//! The Product payload: a web page, a GTIN, or a GS1 Digital Link.
//!
//! Sources, as known for slice 3 of `specs/0170-qr-studio` (the GS1 General Specifications were
//! **not re-fetched**): the GS1 check digit (weights 3 and 1 from the right over the digits before
//! the check digit, GTIN-8, -12, -13 and -14), and the Digital Link path form
//! `<resolver>/01/<gtin14>[/10/<lot>][/21/<serial>][?17=<yymmdd>]` with lot and serial of at most 20
//! characters of the GS1 character set 82 (`!"%&'()*+,-./0-9:;<=>?A-Z_a-z`), percent-encoded. This
//! is a **syntax check**: the code makes no claim of GS1 conformance (the UI says "syntax checked").

use super::uri::{percent_encode, url};
use super::vcard::date_of;
use super::{Built, FieldProblem, Payload};

/// What the code carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductMode {
    /// A web page about the product.
    Page,
    /// The GTIN digits.
    Gtin,
    /// A GS1 Digital Link.
    Link,
}

impl ProductMode {
    /// Every mode, in form order.
    pub const ALL: [Self; 3] = [Self::Page, Self::Gtin, Self::Link];

    /// The stored id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Gtin => "gtin",
            Self::Link => "link",
        }
    }

    /// The mode a stored id names; an unknown id reads as a web page.
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|mode| mode.id() == id)
            .unwrap_or(Self::Page)
    }
}

/// The default resolver of a Digital Link.
pub const DEFAULT_RESOLVER: &str = "https://id.gs1.org";

/// The fields of a product code, as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    /// What is written.
    pub mode: ProductMode,
    /// The page address.
    pub url: String,
    /// The GTIN.
    pub gtin: String,
    /// The lot or batch (AI 10).
    pub lot: String,
    /// The serial number (AI 21).
    pub serial: String,
    /// The expiry date (AI 17).
    pub expiry: String,
    /// The resolver; empty is [`DEFAULT_RESOLVER`].
    pub resolver: String,
}

impl Product {
    /// A product with every field empty (the resolver is the default).
    #[must_use]
    pub fn empty() -> Self {
        Self {
            mode: ProductMode::Page,
            url: String::new(),
            gtin: String::new(),
            lot: String::new(),
            serial: String::new(),
            expiry: String::new(),
            resolver: DEFAULT_RESOLVER.to_owned(),
        }
    }
}

/// Whether the last digit of `digits` is the GS1 check digit of the others.
#[must_use]
pub fn gtin_check_holds(digits: &str) -> bool {
    let values: Vec<u32> = digits.chars().filter_map(|c| c.to_digit(10)).collect();
    if values.len() != digits.len() || values.len() < 2 {
        return false;
    }
    let body = &values[..values.len() - 1];
    let sum: u32 = body
        .iter()
        .rev()
        .enumerate()
        .map(|(at, digit)| digit * if at % 2 == 0 { 3 } else { 1 })
        .sum();
    (10 - sum % 10) % 10 == values[values.len() - 1]
}

fn check_gtin(text: &str) -> Result<String, FieldProblem> {
    let digits: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if digits.is_empty() {
        return Err(FieldProblem::new("product_gtin", "product_gtin_empty"));
    }
    if !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(FieldProblem::new("product_gtin", "product_gtin_chars"));
    }
    if ![8, 12, 13, 14].contains(&digits.len()) {
        return Err(FieldProblem::new("product_gtin", "product_gtin_length"));
    }
    if !gtin_check_holds(&digits) {
        return Err(FieldProblem::new("product_gtin", "product_gtin_check"));
    }
    Ok(digits)
}

fn in_set_82(c: char) -> bool {
    c.is_ascii_alphanumeric() || "!\"%&'()*+,-./:;<=>?_".contains(c)
}

fn identifier(
    key: &'static str,
    text: &str,
    chars: &'static str,
    long: &'static str,
) -> Result<String, FieldProblem> {
    if text.chars().count() > 20 {
        return Err(FieldProblem::new(key, long).with_limit(20));
    }
    if !text.chars().all(in_set_82) {
        return Err(FieldProblem::new(key, chars));
    }
    Ok(percent_encode(text, ""))
}

/// The expiry as `YYMMDD`, years 2000 to 2099.
fn expiry_text(text: &str) -> Option<String> {
    let (year, month, day) = date_of(text)?;
    let year = year.filter(|year| (2000..=2099).contains(year))?;
    Some(format!("{:02}{month:02}{day:02}", year % 100))
}

fn digital_link(product: &Product) -> Built {
    let mut problems = Vec::new();
    let gtin = check_gtin(&product.gtin)
        .map_err(|problem| problems.push(problem))
        .ok();
    let resolver = if product.resolver.trim().is_empty() {
        DEFAULT_RESOLVER
    } else {
        product.resolver.trim()
    };
    let lower = resolver.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://"))
        || resolver.contains(['?', '#'])
        || resolver.chars().any(char::is_whitespace)
    {
        problems.push(FieldProblem::new(
            "product_resolver",
            "product_resolver_invalid",
        ));
    }
    let lot = identifier(
        "product_lot",
        &product.lot,
        "product_lot_chars",
        "product_lot_long",
    );
    let serial = identifier(
        "product_serial",
        &product.serial,
        "product_serial_chars",
        "product_serial_long",
    );
    problems.extend(lot.as_ref().err().copied());
    problems.extend(serial.as_ref().err().copied());
    let expiry = if product.expiry.trim().is_empty() {
        None
    } else if let Some(text) = expiry_text(&product.expiry) {
        Some(text)
    } else {
        problems.push(FieldProblem::new(
            "product_expiry",
            "product_expiry_invalid",
        ));
        None
    };
    if !problems.is_empty() {
        return Err(problems);
    }
    // invariant: no problem means the GTIN, lot and serial were read.
    let gtin = gtin.unwrap_or_default();
    let mut text = format!("{}/01/{gtin:0>14}", resolver.trim_end_matches('/'));
    if let Ok(lot) = lot.as_ref().map(String::as_str)
        && !lot.is_empty()
    {
        text.push_str("/10/");
        text.push_str(lot);
    }
    if let Ok(serial) = serial.as_ref().map(String::as_str)
        && !serial.is_empty()
    {
        text.push_str("/21/");
        text.push_str(serial);
    }
    if let Some(expiry) = expiry {
        text.push_str("?17=");
        text.push_str(&expiry);
    }
    Ok(Payload {
        text,
        notes: Vec::new(),
    })
}

/// The payload of `product` (criterion 45).
pub(crate) fn build(product: &Product) -> Built {
    match product.mode {
        ProductMode::Page => url("product_url", &product.url),
        ProductMode::Gtin => check_gtin(&product.gtin)
            .map(|text| Payload {
                text,
                notes: Vec::new(),
            })
            .map_err(|problem| vec![problem]),
        ProductMode::Link => digital_link(product),
    }
}
