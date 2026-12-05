//! The Payment payload: an EPC "Quick Response Code" (`GiroCode`) that fills a SEPA credit transfer,
//! and the IBAN and BIC checks it needs.
//!
//! Source, **verified for slice 3 of `specs/0170-qr-studio`** (2026-12-04): EPC069-12 version 3.0
//! (issued and effective 13 September 2022; fetched from the European Payments Council's
//! document library and read from the PDF text). It gives: error correction level M, at most QR
//! version 13 "equivalent to module size 69 or 331 byte payload", character sets 1 (UTF-8) to 8,
//! the elements `BCD`, version, character set, `SCT`, BIC (version 001 mandatory, version 002
//! optional, "mandatory for SEPA payment transactions involving SCT scheme participants from
//! non-EEA countries"), name (at most 70), IBAN (at most 34), amount `EUR` and 0.01 to 999999999.99
//! (the guideline's examples write `EUR12.3`), purpose (4), structured reference (35) **or**
//! unstructured text (140), information (70); the separator is LF or CRLF (LF is written) and
//! "the last populated element is not followed by any character or element separator". Field limits
//! count characters, the 331 limit counts UTF-8 bytes. **Not verified:** whether a version of the
//! guideline newer than 3.0 exists (a search did not show one); the IBAN length table below is from
//! the SWIFT IBAN registry as known and the SEPA country list (EPC409-09) was not fetched, so a
//! country missing from the table is a warning, never an error (one table, [`IBAN_LENGTHS`]).
//!
//! The amount is written with two decimals (**Proposal**; the guideline also allows `EUR12.3`).
//! Nothing here says a payment was made or approved: the payload only pre-fills a form.

use super::{Built, FieldProblem, Payload};

/// The EPC version (Frage 504: 002 default, 001 selectable and then the BIC is required).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpcVersion {
    /// Version 002 (BIC optional).
    V2,
    /// Version 001 (BIC required).
    V1,
}

impl EpcVersion {
    /// Both versions, the default first.
    pub const ALL: [Self; 2] = [Self::V2, Self::V1];

    /// The stored id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::V2 => "v2",
            Self::V1 => "v1",
        }
    }

    /// The version a stored id names; an unknown id reads as 002.
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|version| version.id() == id)
            .unwrap_or(Self::V2)
    }

    const fn number(self) -> &'static str {
        match self {
            Self::V2 => "002",
            Self::V1 => "001",
        }
    }
}

/// Whether the one remittance field is a structured reference or a free message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remittance {
    /// A structured creditor reference (at most 35 characters).
    Reference,
    /// An unstructured message (at most 140 characters).
    Message,
}

impl Remittance {
    /// Both, the default first.
    pub const ALL: [Self; 2] = [Self::Reference, Self::Message];

    /// The stored id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Reference => "reference",
            Self::Message => "message",
        }
    }

    /// The kind a stored id names; an unknown id reads as a reference.
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|kind| kind.id() == id)
            .unwrap_or(Self::Reference)
    }
}

/// The fields of a transfer, as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payment {
    /// The EPC version written.
    pub version: EpcVersion,
    /// The beneficiary's name.
    pub name: String,
    /// The IBAN as typed.
    pub iban: String,
    /// The BIC.
    pub bic: String,
    /// The amount in euro as typed.
    pub amount: String,
    /// The purpose code.
    pub purpose: String,
    /// Which kind the remittance field is.
    pub remittance: Remittance,
    /// The reference or the message.
    pub remit: String,
    /// The information for the originator.
    pub info: String,
}

impl Payment {
    /// A transfer with every field empty.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            version: EpcVersion::V2,
            name: String::new(),
            iban: String::new(),
            bic: String::new(),
            amount: String::new(),
            purpose: String::new(),
            remittance: Remittance::Reference,
            remit: String::new(),
            info: String::new(),
        }
    }
}

/// The IBAN length of the countries the table knows (the SEPA area and a few more).
const IBAN_LENGTHS: [(&str, usize, bool); 41] = [
    ("AD", 24, true),
    ("AT", 20, true),
    ("BE", 16, true),
    ("BG", 22, true),
    ("CH", 21, true),
    ("CY", 28, true),
    ("CZ", 24, true),
    ("DE", 22, true),
    ("DK", 18, true),
    ("EE", 20, true),
    ("ES", 24, true),
    ("FI", 18, true),
    ("FR", 27, true),
    ("GB", 22, true),
    ("GR", 27, true),
    ("HR", 21, true),
    ("HU", 28, true),
    ("IE", 22, true),
    ("IS", 26, true),
    ("IT", 27, true),
    ("LI", 21, true),
    ("LT", 20, true),
    ("LU", 20, true),
    ("LV", 21, true),
    ("MC", 27, true),
    ("MT", 31, true),
    ("NL", 18, true),
    ("NO", 15, true),
    ("PL", 28, true),
    ("PT", 25, true),
    ("RO", 24, true),
    ("SE", 24, true),
    ("SI", 19, true),
    ("SK", 24, true),
    ("SM", 27, true),
    ("VA", 22, true),
    ("AE", 23, false),
    ("TR", 26, false),
    ("SA", 24, false),
    ("QA", 29, false),
    ("RS", 22, false),
];

/// An IBAN without spaces, upper case.
fn compact(iban: &str) -> String {
    iban.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Whether the mod-97 check of ISO 13616 holds for an IBAN of letters and digits.
#[must_use]
pub fn iban_checksum_holds(iban: &str) -> bool {
    let bytes = iban.as_bytes();
    if bytes.len() < 5 {
        return false;
    }
    let mut remainder = 0_u32;
    for &byte in bytes[4..].iter().chain(&bytes[..4]) {
        let digit = match byte {
            b'0'..=b'9' => u32::from(byte - b'0'),
            b'A'..=b'Z' => u32::from(byte - b'A') + 10,
            _ => return false,
        };
        remainder = if digit > 9 {
            (remainder * 100 + digit) % 97
        } else {
            (remainder * 10 + digit) % 97
        };
    }
    remainder == 1
}

/// The IBAN problems and notes: `Err` stops the payment.
fn check_iban(iban: &str, notes: &mut Vec<FieldProblem>) -> Result<(), FieldProblem> {
    const KEY: &str = "payment_iban";
    if iban.is_empty() {
        return Err(FieldProblem::new(KEY, "payment_iban_empty"));
    }
    let bytes = iban.as_bytes();
    let shaped = iban.len() >= 5
        && bytes[..2].iter().all(u8::is_ascii_uppercase)
        && bytes[2..4].iter().all(u8::is_ascii_digit)
        && bytes.iter().all(u8::is_ascii_alphanumeric);
    if !shaped {
        return Err(FieldProblem::new(KEY, "payment_iban_chars"));
    }
    let known = IBAN_LENGTHS.iter().find(|(code, _, _)| *code == &iban[..2]);
    if let Some(&(code, length, sepa)) = known {
        if iban.len() != length {
            let id = if iban.len() < length {
                "payment_iban_short"
            } else {
                "payment_iban_long"
            };
            let mut problem =
                FieldProblem::new(KEY, id).with_limit(u32::try_from(length).unwrap_or(0));
            problem.subject = Some(code);
            return Err(problem);
        }
        if !sepa {
            notes.push(FieldProblem::new(KEY, "payment_not_sepa"));
        }
    } else {
        if !(15..=34).contains(&iban.len()) {
            return Err(FieldProblem::new(KEY, "payment_iban_chars"));
        }
        notes.push(FieldProblem::new(KEY, "payment_not_sepa"));
    }
    if iban_checksum_holds(iban) {
        Ok(())
    } else {
        Err(FieldProblem::new(KEY, "payment_iban_check"))
    }
}

/// Whether `bic` has the shape of a BIC: four letters, two letters, two letters or digits, and an
/// optional branch of three letters or digits.
fn is_bic(bic: &str) -> bool {
    let bytes = bic.as_bytes();
    matches!(bytes.len(), 8 | 11)
        && bytes[..6].iter().all(u8::is_ascii_uppercase)
        && bytes[6..].iter().all(u8::is_ascii_alphanumeric)
}

/// The amount as `integer.cc`, `None` when it is no amount of at most two decimals.
fn amount_text(text: &str) -> Result<Option<String>, &'static str> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty()
        || !whole.chars().all(|c| c.is_ascii_digit())
        || !fraction.chars().all(|c| c.is_ascii_digit())
    {
        return Err("payment_amount_invalid");
    }
    if fraction.len() > 2 {
        return Err("payment_amount_decimals");
    }
    let whole = whole.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let cents = format!("{fraction:0<2}");
    if whole.len() > 9 || (whole == "0" && cents == "00") {
        return Err("payment_amount_range");
    }
    Ok(Some(format!("{whole}.{cents}")))
}

fn single_line(
    key: &'static str,
    text: &str,
    limit: usize,
    long: &'static str,
) -> Option<FieldProblem> {
    if text.contains(['\n', '\r']) {
        return Some(FieldProblem::new(key, "payment_line_break"));
    }
    (text.chars().count() > limit)
        .then(|| FieldProblem::new(key, long).with_limit(u32::try_from(limit).unwrap_or(0)))
}

/// The most bytes of a payload (EPC069-12 version 3.0).
pub const MAX_BYTES: usize = 331;

/// The EPC payload of `payment` (criteria 38 and 39).
pub(crate) fn build(payment: &Payment) -> Built {
    let mut problems = Vec::new();
    let mut notes = Vec::new();
    let name = payment.name.trim();
    if name.is_empty() {
        problems.push(FieldProblem::new("payment_name", "payment_name_empty"));
    } else {
        problems.extend(single_line("payment_name", name, 70, "payment_name_long"));
    }
    let iban = compact(&payment.iban);
    if let Err(problem) = check_iban(&iban, &mut notes) {
        problems.push(problem);
    }
    let bic = compact(&payment.bic);
    if bic.is_empty() {
        if payment.version == EpcVersion::V1 {
            problems.push(FieldProblem::new("payment_bic", "payment_bic_required"));
        }
    } else if !is_bic(&bic) {
        problems.push(FieldProblem::new("payment_bic", "payment_bic_invalid"));
    } else if iban.len() >= 2 && bic[4..6] != iban[..2] {
        notes.push(FieldProblem::new("payment_bic", "payment_bic_country"));
    }
    let amount = match amount_text(&payment.amount) {
        Ok(amount) => amount,
        Err(id) => {
            problems.push(FieldProblem::new("payment_amount", id));
            None
        }
    };
    let purpose = payment.purpose.trim().to_ascii_uppercase();
    if purpose.len() > 4 || !purpose.chars().all(|c| c.is_ascii_alphanumeric()) {
        problems.push(FieldProblem::new(
            "payment_purpose",
            "payment_purpose_invalid",
        ));
    }
    let remit = payment.remit.trim();
    let (limit, long) = match payment.remittance {
        Remittance::Reference => (35, "payment_reference_long"),
        Remittance::Message => (140, "payment_message_long"),
    };
    problems.extend(single_line("payment_remit", remit, limit, long));
    problems.extend(single_line(
        "payment_info",
        payment.info.trim(),
        70,
        "payment_info_long",
    ));
    if !problems.is_empty() {
        return Err(problems);
    }
    let (reference, message) = match payment.remittance {
        Remittance::Reference => (remit, ""),
        Remittance::Message => ("", remit),
    };
    let amount = amount
        .map(|amount| format!("EUR{amount}"))
        .unwrap_or_default();
    let mut lines = vec![
        "BCD",
        payment.version.number(),
        "1",
        "SCT",
        &bic,
        name,
        &iban,
        &amount,
        &purpose,
        reference,
        message,
        payment.info.trim(),
    ];
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    let text = lines.join("\n");
    if text.len() > MAX_BYTES {
        let too_long = FieldProblem::new("content", "payment_too_long").with_limit(331);
        return Err(vec![too_long]);
    }
    Ok(Payload { text, notes })
}

/// The fields of an EPC payload (`read`): `None` for any other text.
pub(crate) fn read(payload: &str) -> Option<Payment> {
    let lines: Vec<&str> = payload.split('\n').collect();
    if lines.len() < 7 || lines[0] != "BCD" || lines[2] != "1" || lines[3] != "SCT" {
        return None;
    }
    let line = |at: usize| lines.get(at).copied().unwrap_or("").to_owned();
    let amount = line(7).strip_prefix("EUR").unwrap_or("").to_owned();
    let (remittance, remit) = if line(9).is_empty() {
        (Remittance::Message, line(10))
    } else {
        (Remittance::Reference, line(9))
    };
    Some(Payment {
        version: if lines[1] == "001" {
            EpcVersion::V1
        } else {
            EpcVersion::V2
        },
        name: line(5),
        iban: line(6),
        bic: line(4),
        amount,
        purpose: line(8),
        remittance,
        remit,
        info: line(11),
    })
}
