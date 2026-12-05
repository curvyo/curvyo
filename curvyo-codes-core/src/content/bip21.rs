//! The Crypto payload: a Bitcoin payment link (BIP-21) and the address checks it needs (`Base58Check`,
//! `Bech32` and `Bech32m`).
//!
//! Sources, as known for slice 3 of `specs/0170-qr-studio` (the texts of BIP-21, BIP-173 and BIP-350
//! were **not re-fetched** for this build; the test vectors in `tests/content_crypto.rs` are the
//! published ones and fail if the algorithms here differ): BIP-21 (`bitcoin:<address>` and the query
//! `amount`, `label`, `message`, label and message percent-encoded, the amount a decimal in BTC
//! with a point, no exponent); BIP-173 (Bech32, constant 1, human readable part `bc`, witness
//! version 0 with a 20 or 32 byte program, all lower or all upper case); BIP-350 (Bech32m, constant
//! `0x2bc830a3`, witness versions 1 to 16); `Base58Check` (version byte `0x00` for P2PKH and `0x05` for
//! P2SH on mainnet, four checksum bytes of a double SHA-256). Only Bitcoin mainnet is supported;
//! whether a given wallet reads a `bitcoin:` link is not something this code can know.

use sha2::{Digest, Sha256};

use super::uri::percent_encode;
use super::{Built, FieldProblem, Payload};

const KEY: &str = "crypto_address";
const BASE58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
const BECH32: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// The fields of a Bitcoin link, as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crypto {
    /// The address.
    pub address: String,
    /// The amount in BTC, up to eight decimals.
    pub amount: String,
    /// The label of the payee.
    pub label: String,
    /// The message.
    pub message: String,
}

fn double_sha(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(Sha256::digest(bytes)).into()
}

/// The bytes of a Base58 text, `None` for a character outside the alphabet.
fn base58_decode(text: &str) -> Option<Vec<u8>> {
    let mut bytes: Vec<u8> = Vec::new();
    for c in text.bytes() {
        let mut carry = BASE58.iter().position(|&b| b == c)?;
        for byte in &mut bytes {
            carry += usize::from(*byte) * 58;
            *byte = u8::try_from(carry & 0xff).ok()?;
            carry >>= 8;
        }
        while carry > 0 {
            bytes.push(u8::try_from(carry & 0xff).ok()?);
            carry >>= 8;
        }
    }
    let zeros = text.bytes().take_while(|&c| c == b'1').count();
    bytes.extend(std::iter::repeat_n(0, zeros));
    bytes.reverse();
    Some(bytes)
}

/// Why an address is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AddressFault {
    /// A testnet or regtest address.
    Testnet,
    /// The checksum does not match.
    Check,
    /// Upper and lower case mixed in a Bech32 address.
    Case,
    /// Not an address of the supported kinds.
    Invalid,
}

fn check_base58(address: &str) -> Result<(), AddressFault> {
    let bytes = base58_decode(address).ok_or(AddressFault::Invalid)?;
    if bytes.len() != 25 {
        return Err(AddressFault::Invalid);
    }
    if double_sha(&bytes[..21])[..4] != bytes[21..] {
        return Err(AddressFault::Check);
    }
    match bytes[0] {
        0x00 | 0x05 => Ok(()),
        0x6f | 0xc4 => Err(AddressFault::Testnet),
        _ => Err(AddressFault::Invalid),
    }
}

fn polymod(values: &[u8]) -> u32 {
    const GENERATOR: [u32; 5] = [
        0x3b6a_57b2,
        0x2650_8e6d,
        0x1ea1_19fa,
        0x3d42_33dd,
        0x2a14_62b3,
    ];
    let mut check = 1_u32;
    for &value in values {
        let top = check >> 25;
        check = ((check & 0x01ff_ffff) << 5) ^ u32::from(value);
        for (bit, generator) in GENERATOR.iter().enumerate() {
            if (top >> bit) & 1 == 1 {
                check ^= generator;
            }
        }
    }
    check
}

/// The 5-bit groups of `data` regrouped to bytes, `None` when the padding is wrong (BIP-173).
fn bytes_of(groups: &[u8]) -> Option<Vec<u8>> {
    let (mut accumulator, mut bits, mut out) = (0_u32, 0_u32, Vec::new());
    for &group in groups {
        accumulator = (accumulator << 5) | u32::from(group);
        bits += 5;
        while bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((accumulator >> bits) & 0xff).ok()?);
        }
    }
    (bits < 5 && (accumulator << (8 - bits)).trailing_zeros() >= 8).then_some(out)
}

fn check_bech32(address: &str) -> Result<(), AddressFault> {
    let lower = address.to_ascii_lowercase();
    if address != lower && address != address.to_ascii_uppercase() {
        return Err(AddressFault::Case);
    }
    let split = lower.rfind('1').ok_or(AddressFault::Invalid)?;
    let (hrp, rest) = (&lower[..split], &lower[split + 1..]);
    if hrp == "tb" || hrp == "bcrt" {
        return Err(AddressFault::Testnet);
    }
    if hrp != "bc" || rest.len() < 7 || lower.len() > 90 {
        return Err(AddressFault::Invalid);
    }
    let data: Vec<u8> = rest
        .bytes()
        .map(|c| {
            BECH32
                .iter()
                .position(|&b| b == c)
                .and_then(|at| u8::try_from(at).ok())
        })
        .collect::<Option<_>>()
        .ok_or(AddressFault::Invalid)?;
    let mut values: Vec<u8> = hrp.bytes().map(|b| b >> 5).collect();
    values.push(0);
    values.extend(hrp.bytes().map(|b| b & 31));
    values.extend(&data);
    let constant = polymod(&values);
    let (version, program) = (data[0], &data[1..data.len() - 6]);
    if version > 16 {
        return Err(AddressFault::Invalid);
    }
    let expected = if version == 0 { 1 } else { 0x2bc8_30a3 };
    if constant != expected {
        return Err(AddressFault::Check);
    }
    let program = bytes_of(program).ok_or(AddressFault::Invalid)?;
    let sized = (2..=40).contains(&program.len())
        && (version != 0 || program.len() == 20 || program.len() == 32);
    if sized {
        Ok(())
    } else {
        Err(AddressFault::Invalid)
    }
}

/// Checks a Bitcoin mainnet address of the three kinds.
pub(crate) fn check_address(address: &str) -> Result<(), AddressFault> {
    let lower = address.to_ascii_lowercase();
    if lower.starts_with("bc1") || lower.starts_with("tb1") || lower.starts_with("bcrt1") {
        check_bech32(address)
    } else if address.starts_with(['1', '3']) {
        check_base58(address)
    } else if address.starts_with(['m', 'n', '2']) && base58_decode(address).is_some() {
        Err(AddressFault::Testnet)
    } else {
        Err(AddressFault::Invalid)
    }
}

/// The amount as BIP-21 writes it: digits, an optional point and at most eight decimals, no
/// trailing zeros; `Ok(None)` for an empty amount.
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
        return Err("crypto_amount_invalid");
    }
    if fraction.len() > 8 {
        return Err("crypto_amount_decimals");
    }
    let whole = whole.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let fraction = fraction.trim_end_matches('0');
    Ok(Some(if fraction.is_empty() {
        whole.to_owned()
    } else {
        format!("{whole}.{fraction}")
    }))
}

/// The BIP-21 link of `crypto` (criterion 41).
pub(crate) fn build(crypto: &Crypto) -> Built {
    let address = crypto.address.trim();
    let mut problems = Vec::new();
    if address.is_empty() {
        problems.push(FieldProblem::new(KEY, "crypto_address_empty"));
    } else if let Err(fault) = check_address(address) {
        let id = match fault {
            AddressFault::Testnet => "crypto_testnet",
            AddressFault::Check => "crypto_check",
            AddressFault::Case => "crypto_case",
            AddressFault::Invalid => "crypto_address_invalid",
        };
        problems.push(FieldProblem::new(KEY, id));
    }
    let amount = match amount_text(&crypto.amount) {
        Ok(amount) => amount,
        Err(id) => {
            problems.push(FieldProblem::new("crypto_amount", id));
            None
        }
    };
    if !problems.is_empty() {
        return Err(problems);
    }
    let mut query = Vec::new();
    if let Some(amount) = amount {
        query.push(format!("amount={amount}"));
    }
    if !crypto.label.is_empty() {
        query.push(format!("label={}", percent_encode(&crypto.label, "")));
    }
    if !crypto.message.is_empty() {
        query.push(format!("message={}", percent_encode(&crypto.message, "")));
    }
    let mut text = format!("bitcoin:{address}");
    if !query.is_empty() {
        text.push('?');
        text.push_str(&query.join("&"));
    }
    Ok(Payload {
        text,
        notes: Vec::new(),
    })
}

/// The fields of a `bitcoin:` link (`read`): `None` for any other text.
pub(crate) fn read(payload: &str) -> Option<Crypto> {
    let head = payload
        .get(..8)
        .filter(|h| h.eq_ignore_ascii_case("bitcoin:"))?;
    let rest = &payload[head.len()..];
    let (address, query) = rest.split_once('?').unwrap_or((rest, ""));
    let mut crypto = Crypto {
        address: address.to_owned(),
        amount: String::new(),
        label: String::new(),
        message: String::new(),
    };
    for pair in query.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let value = super::uri::percent_decode(value);
        match name {
            "amount" => crypto.amount = value,
            "label" => crypto.label = value,
            "message" => crypto.message = value,
            _ => {}
        }
    }
    (!crypto.address.is_empty()).then_some(crypto)
}
