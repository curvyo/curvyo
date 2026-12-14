//! The identifiers and secrets of accounts, sessions and sign-ins: an account id, a provider id and
//! a reference are types of their own; the session token, the transaction id and the other random
//! 32-byte secrets are all the one type `Secret` (a token can be taken for an id by the type
//! system, so the callers name what they hold).

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

/// The characters of a [`Reference`]: the 32 letters of `scripts/new_id.py`, upper case.
pub const REFERENCE_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// The most characters of a [`ProviderId`].
pub const PROVIDER_ID_MAX: usize = 32;

/// `bytes` as lower-case hex.
pub(crate) fn hex(bytes: &[u8]) -> String {
    use fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// `text` (lower-case hex only) as `N` bytes.
pub(crate) fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let digits = text.as_bytes();
    if digits.len() != N * 2 {
        return None;
    }
    let value = |d: u8| match d {
        b'0'..=b'9' => Some(d - b'0'),
        b'a'..=b'f' => Some(d - b'a' + 10),
        _ => None,
    };
    let mut out = [0_u8; N];
    for (byte, pair) in out.iter_mut().zip(digits.chunks(2)) {
        *byte = value(pair[0])? << 4 | value(pair[1])?;
    }
    Some(out)
}

/// An account's 16 random bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccountId(pub [u8; 16]);

impl AccountId {
    /// The id of 32 lower-case hex digits; `None` for anything else.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        unhex(text).map(Self)
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&hex(&self.0))
    }
}

/// The SHA-256 of a secret's 32 raw bytes: what is stored and compared instead of the secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TokenHash(pub [u8; 32]);

impl TokenHash {
    /// The hash of 64 lower-case hex digits; `None` for anything else.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        unhex(text).map(Self)
    }
}

impl fmt::Display for TokenHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&hex(&self.0))
    }
}

/// 32 random bytes that are secret: a session token, a transaction id, a `state`, a nonce or a
/// PKCE verifier. Its text is base64url without padding (43 characters).
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(pub [u8; 32]);

impl Secret {
    /// The 43-character text.
    #[must_use]
    pub fn to_text(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0)
    }

    /// The secret of a 43-character text; `None` for any other text.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        if text.len() != 43 {
            return None;
        }
        let bytes = URL_SAFE_NO_PAD.decode(text).ok()?;
        // A text whose last character carries stray bits decodes to the same bytes as another
        // text; only the canonical text is accepted.
        let secret = Self(bytes.try_into().ok()?);
        (secret.to_text() == text).then_some(secret)
    }

    /// The SHA-256 of the 32 bytes.
    #[must_use]
    pub fn hash(&self) -> TokenHash {
        TokenHash(Sha256::digest(self.0).into())
    }

    /// Whether `text` is this secret's text, compared by digest so that the time taken does not
    /// say how many leading characters were right.
    #[must_use]
    pub fn matches_text(&self, text: &str) -> bool {
        Sha256::digest(text.as_bytes()) == Sha256::digest(self.to_text().as_bytes())
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[secret]")
    }
}

/// A session token: the cookie's value.
pub type SessionToken = Secret;
/// A sign-in transaction's id: the transaction cookie's value.
pub type TransactionId = Secret;

/// An `[[oidc]]` entry's id: 1 to 32 characters of `a-z`, `0-9` and `-`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProviderId(String);

impl ProviderId {
    /// The id of `text`; `None` when it is not of that form.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let ok = (1..=PROVIDER_ID_MAX).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        ok.then(|| Self(text.to_owned()))
    }

    /// The id as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProviderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The 16 bytes of a client address as the relay keys its limits (`source_bytes` of the server).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Source(pub [u8; 16]);

/// The 4 characters a refused person is shown and the operator finds in `admin identities`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Reference([u8; 4]);

impl Reference {
    /// The reference of the top 20 bits of 3 random bytes, four groups of 5 bits.
    #[must_use]
    pub fn from_entropy(bytes: [u8; 3]) -> Self {
        let bits = u32::from(bytes[0]) << 16 | u32::from(bytes[1]) << 8 | u32::from(bytes[2]);
        let letter = |shift: u32| REFERENCE_ALPHABET[(bits >> shift & 31) as usize];
        // The 24 bits are cut to the top 20: groups at bits 23..19, 18..14, 13..9, 8..4.
        Self([letter(19), letter(14), letter(9), letter(4)])
    }

    /// The reference of 4 characters of the alphabet in either case; `None` for any other text.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let upper = text.to_ascii_uppercase();
        let bytes: [u8; 4] = upper.as_bytes().try_into().ok()?;
        bytes
            .iter()
            .all(|b| REFERENCE_ALPHABET.contains(b))
            .then_some(Self(bytes))
    }
}

impl fmt::Display for Reference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // invariant: the four bytes are letters of the ASCII alphabet.
        f.write_str(std::str::from_utf8(&self.0).unwrap_or("????"))
    }
}
