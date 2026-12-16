//! The recovery code of a device group, from its typed text to the keys it derives.
//!
//! ADR zway decision 4 and its note of 2026-12-15. The code is 16 random bytes the caller draws
//! (the page's `crypto.getRandomValues`), written as one unsigned 128-bit big-endian number in
//! Crockford base 32: exactly [`RECOVERY_CODE_CHARS`] symbols, the first `0` to `7`, no check
//! symbol. One HKDF-SHA-256 extract over the 16 bytes with salt [`RECOVERY_CODE_CONTEXT`] gives
//! the recovery identity (a group member) and the keys of the recovery record, which is backup
//! record v1 unchanged. No stretching: the input is 128 uniform bits, not a password, so the code
//! must never be shortened.

use core::fmt;

use hkdf::Hkdf;
use sha2::Sha256;
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::backup::expand;
use crate::crockford::{symbol, symbol_value};
use crate::{BackupContent, BackupId, BackupKeys, CryptoError, DocumentId, IdentityKeys};

/// The HKDF salt of the recovery code's derivation; differs from the passkey's
/// `"curvyo-backup-v1"`, so a PRF output and a code never give the same id or key.
pub const RECOVERY_CODE_CONTEXT: &[u8] = b"curvyo-recovery-v1";
/// The bytes of entropy in a code.
pub const RECOVERY_CODE_BYTES: usize = 16;
/// The symbols of a code's text.
pub const RECOVERY_CODE_CHARS: usize = 26;
/// The symbols per displayed group: `XXXXX-XXXXX-XXXXX-XXXXX-XXXXXX`.
pub const RECOVERY_CODE_GROUPS: [usize; 5] = [5, 5, 5, 5, 6];
/// The HKDF info of the recovery identity's 64 bytes of entropy (K1: Ed25519 seed ‖ X25519
/// secret).
pub const INFO_IDENTITY: &[u8] = b"identity";
/// The HKDF info of the recovery record's 32-byte XChaCha20-Poly1305 key.
pub const INFO_WRAP: &[u8] = b"wrap";
/// The HKDF info of the recovery record's 16-byte id.
pub const INFO_ID: &[u8] = b"id";
/// The HKDF info of the recovery record's 64 bytes of write-key entropy (only the Ed25519 half
/// signs).
pub const INFO_WRITE: &[u8] = b"write";
/// The label the recovery record and the devices list store for the recovery member; the UI
/// shows its own text.
pub const RECOVERY_CODE_LABEL: &str = "Recovery code";

/// The prefix of the HKDF info that gives each session of a restore its seeds; the room id and
/// the session's number follow (architect review b4a R1).
pub const RESTORE_SEEDS_LABEL: &[u8] = b"curvyo-restore-seeds-v1";

/// The separators a typed code may hold besides Unicode whitespace.
const SEPARATORS: [char; 3] = ['-', '.', '_'];

/// One recovery code: 16 secret bytes. Wiped on drop; never printed; compared in constant time
/// by [`RecoveryCode::ct_eq`] (`==` exists in this crate's unit tests only).
#[derive(Clone)]
#[cfg_attr(test, derive(PartialEq, Eq))]
pub struct RecoveryCode(Zeroizing<[u8; RECOVERY_CODE_BYTES]>);

impl fmt::Debug for RecoveryCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryCode(..)")
    }
}

impl RecoveryCode {
    /// The code of 16 bytes of passed-in entropy. Every value is a valid code.
    #[must_use]
    pub fn from_entropy(entropy: [u8; RECOVERY_CODE_BYTES]) -> Self {
        Self(Zeroizing::new(entropy))
    }

    /// Reads a typed code: separators (`-`, `.`, `_`, whitespace) anywhere are ignored, case is
    /// folded, `O` reads as `0` and `I`, `L` as `1`.
    ///
    /// # Errors
    /// `Malformed` for anything but exactly 26 symbols of the alphabet with a first symbol of `0`
    /// to `7` (`U` and other characters are refused); the error never says where.
    pub fn parse(text: &str) -> Result<Self, CryptoError> {
        let mut value = Zeroizing::new(0u128);
        let mut count = 0;
        for character in text.chars() {
            if SEPARATORS.contains(&character) || character.is_whitespace() {
                continue;
            }
            let digit = symbol_value(character).ok_or(CryptoError::Malformed)?;
            if count == 0 && digit > 7 {
                return Err(CryptoError::Malformed);
            }
            count += 1;
            if count > RECOVERY_CODE_CHARS {
                return Err(CryptoError::Malformed);
            }
            *value = (*value << 5) | u128::from(digit);
        }
        if count != RECOVERY_CODE_CHARS {
            return Err(CryptoError::Malformed);
        }
        Ok(Self(Zeroizing::new(value.to_be_bytes())))
    }

    /// The code's 16 bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8; RECOVERY_CODE_BYTES] {
        &self.0
    }

    /// Whether `other` is the same code, in constant time.
    #[must_use]
    pub fn ct_eq(&self, other: &Self) -> bool {
        bool::from(self.0.as_slice().ct_eq(other.0.as_slice()))
    }

    /// The 26 symbols, most significant first, ungrouped.
    #[must_use]
    pub fn text(&self) -> Zeroizing<String> {
        let value = Zeroizing::new(u128::from_be_bytes(*self.0));
        let mut text = Zeroizing::new(String::with_capacity(RECOVERY_CODE_CHARS));
        for place in (0..RECOVERY_CODE_CHARS).rev() {
            text.push(symbol((*value >> (5 * place)).to_le_bytes()[0]));
        }
        text
    }

    /// The text as shown and saved: [`RECOVERY_CODE_GROUPS`] joined by `-`.
    #[must_use]
    pub fn grouped(&self) -> Zeroizing<String> {
        let text = self.text();
        let mut out = Zeroizing::new(String::with_capacity(RECOVERY_CODE_CHARS + 4));
        let mut at = 0;
        for (index, size) in RECOVERY_CODE_GROUPS.iter().enumerate() {
            if index > 0 {
                out.push('-');
            }
            out.push_str(&text[at..at + size]);
            at += size;
        }
        out
    }

    /// The keys this code derives.
    #[must_use]
    pub fn keys(&self) -> RecoveryCodeKeys {
        let hkdf = Hkdf::<Sha256>::new(Some(RECOVERY_CODE_CONTEXT), self.0.as_slice());
        let mut identity = Zeroizing::new([0; 64]);
        let mut wrap = Zeroizing::new([0; 32]);
        let mut id = [0; 16];
        let mut write = Zeroizing::new([0; 64]);
        expand(&hkdf, INFO_IDENTITY, identity.as_mut_slice());
        expand(&hkdf, INFO_WRAP, wrap.as_mut_slice());
        expand(&hkdf, INFO_ID, &mut id);
        expand(&hkdf, INFO_WRITE, write.as_mut_slice());
        RecoveryCodeKeys {
            identity: IdentityKeys::from_entropy(&identity),
            backup: BackupKeys::from_parts(wrap, BackupId(id), &write),
        }
    }
}

/// The seeds of the `session`th client session a restore builds for `room`: HKDF-SHA-256 with IKM
/// `pool` (64 fresh bytes of the page), no salt and info [`RESTORE_SEEDS_LABEL`] ‖ room ‖ session
/// (u32 big endian); the first 32 bytes seed the envelope nonces, the last 32 the session's
/// entropy. A caller counts the sessions up, so no two sessions of one pool share a seed.
#[must_use]
pub fn restore_session_seeds(
    pool: &[u8; 64],
    room: &[u8; 16],
    session: u32,
) -> Zeroizing<[u8; 64]> {
    let hkdf = Hkdf::<Sha256>::new(None, pool);
    let mut info = Vec::with_capacity(RESTORE_SEEDS_LABEL.len() + 20);
    info.extend_from_slice(RESTORE_SEEDS_LABEL);
    info.extend_from_slice(room);
    info.extend_from_slice(&session.to_be_bytes());
    let mut out = Zeroizing::new([0; 64]);
    expand(&hkdf, &info, out.as_mut_slice());
    out
}

/// What a recovery code derives: the recovery identity, a member of the device group, and the
/// keys of its recovery record. Wiped on drop; never printed.
pub struct RecoveryCodeKeys {
    identity: IdentityKeys,
    backup: BackupKeys,
}

impl fmt::Debug for RecoveryCodeKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryCodeKeys([secret])")
    }
}

impl RecoveryCodeKeys {
    /// The recovery identity.
    #[must_use]
    pub fn identity(&self) -> &IdentityKeys {
        &self.identity
    }

    /// The recovery record's keys.
    #[must_use]
    pub fn backup(&self) -> &BackupKeys {
        &self.backup
    }

    /// The recovery record's keys alone, the identity dropped.
    #[must_use]
    pub fn into_backup(self) -> BackupKeys {
        self.backup
    }

    /// The recovery record of the group `group_room` on `server`: backup record v1 holding the
    /// recovery identity and [`RECOVERY_CODE_LABEL`], sealed with `nonce` (24 fresh bytes).
    ///
    /// # Errors
    /// `Malformed` for a server address over its limit.
    pub fn seal_record(
        &self,
        group_room: DocumentId,
        server: &str,
        nonce: &[u8; 24],
    ) -> Result<Vec<u8>, CryptoError> {
        let content = BackupContent {
            identity: self.identity.to_entropy(),
            group_room,
            server: server.to_owned(),
            label: RECOVERY_CODE_LABEL.to_owned(),
        };
        self.backup.seal(&content, nonce)
    }

    /// Opens a recovery record and [`checks`](Self::check) it.
    ///
    /// # Errors
    /// As [`BackupKeys::open`]; `Unauthentic` when the record holds another identity.
    pub fn open_record(&self, record: &[u8]) -> Result<BackupContent, CryptoError> {
        let content = self.backup.open(record)?;
        self.check(&content)?;
        Ok(content)
    }

    /// The identity an opened record holds must be the one this code derives (constant time).
    ///
    /// # Errors
    /// `Unauthentic` otherwise.
    pub fn check(&self, content: &BackupContent) -> Result<(), CryptoError> {
        let derived = self.identity.to_entropy();
        if bool::from(derived.as_slice().ct_eq(content.identity.as_slice())) {
            Ok(())
        } else {
            Err(CryptoError::Unauthentic)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Architect follow-up b4a F1: the state an `Hkdf` holds (keyed by the code's PRK or a
    /// restore's pool) wipes itself on drop with `sha2`'s `zeroize` feature. `Hkdf` is its
    /// `Hmac`, and `Hmac` (no drop of its own) is two SHA-256 cores and a block buffer: each of
    /// those wipes itself.
    #[test]
    fn the_hash_state_under_the_derivations_is_wiped_on_drop() {
        use sha2::digest::block_api::{Buffer, CoreProxy};
        fn wiped_on_drop<T: zeroize::ZeroizeOnDrop>() {}
        wiped_on_drop::<sha2::Sha256>();
        wiped_on_drop::<<sha2::Sha256 as CoreProxy>::Core>();
        wiped_on_drop::<Buffer<hkdf::hmac::block_api::HmacCore<sha2::Sha256>>>();
    }

    fn counting() -> [u8; 16] {
        core::array::from_fn(|i| u8::try_from(i).unwrap())
    }

    #[test]
    fn the_text_is_the_number_in_26_symbols() {
        assert_eq!(
            RecoveryCode::from_entropy([0; 16]).text().as_str(),
            "00000000000000000000000000"
        );
        assert_eq!(
            RecoveryCode::from_entropy([0xff; 16]).text().as_str(),
            "7ZZZZZZZZZZZZZZZZZZZZZZZZZ"
        );
        let code = RecoveryCode::from_entropy(counting());
        assert_eq!(code.text().as_str(), "00041061050R3GG28A1C60T3GF");
        assert_eq!(code.grouped().as_str(), "00041-06105-0R3GG-28A1C-60T3GF");
    }

    #[test]
    fn any_grouping_case_and_look_alike_reads() {
        let code = RecoveryCode::from_entropy(counting());
        for typed in [
            "00041061050R3GG28A1C60T3GF",
            "00041-06105-0R3GG-28A1C-60T3GF",
            "00041 06105 0r3gg 28a1c 60t3gf",
            "o0o41.061o5_0r3gg\t28aIc\u{a0}60t3gf",
            " 0004 1061 050R 3GG2 8A1C 60T3 GF ",
            "000410610 50R3GG28AlC60T3GF\n",
        ] {
            assert_eq!(RecoveryCode::parse(typed).as_ref(), Ok(&code), "{typed:?}");
        }
    }

    #[test]
    fn malformed_codes_are_refused() {
        for typed in [
            "",
            "0004106105 0R3GG28A1C60T3G",
            "00041061050R3GG28A1C60T3GF0",
            "00041061050R3GG28A1C60T3GU",
            "80041061050R3GG28A1C60T3GF",
            "Z0041061050R3GG28A1C60T3GF",
            "00041061050R3GG28A1C60T3GÄ",
            "00041061050R3GG28A1C60T3G!",
            "00041061050R3GG28A1C60T3G*",
        ] {
            assert_eq!(
                RecoveryCode::parse(typed),
                Err(CryptoError::Malformed),
                "{typed:?}"
            );
        }
    }

    #[test]
    fn every_code_reads_back_from_its_text() {
        for seed in 0..=255u8 {
            let entropy: [u8; 16] =
                core::array::from_fn(|i| seed.wrapping_mul(37) ^ u8::try_from(i * 11).unwrap());
            let code = RecoveryCode::from_entropy(entropy);
            assert_eq!(RecoveryCode::parse(&code.text()).unwrap(), code);
            assert_eq!(RecoveryCode::parse(&code.grouped()).unwrap(), code);
        }
    }

    #[test]
    fn a_record_opens_with_its_code_only_and_must_hold_its_identity() {
        let keys = RecoveryCode::from_entropy(counting()).keys();
        let record = keys
            .seal_record(DocumentId([6; 16]), "wss://sync.example.org", &[0; 24])
            .unwrap();
        let content = keys.open_record(&record).unwrap();
        assert_eq!(content.label, RECOVERY_CODE_LABEL);
        let other = RecoveryCode::from_entropy([9; 16]).keys();
        assert_eq!(other.open_record(&record), Err(CryptoError::Unauthentic));
        let mut foreign = content.clone();
        foreign.identity = Zeroizing::new([1; 64]);
        assert_eq!(keys.check(&foreign), Err(CryptoError::Unauthentic));
        // A record sealed by these keys around another identity does not pass.
        let record = keys.backup().seal(&foreign, &[0; 24]).unwrap();
        assert_eq!(keys.open_record(&record), Err(CryptoError::Unauthentic));
    }

    #[test]
    fn codes_compare_in_constant_time() {
        let code = RecoveryCode::from_entropy(counting());
        assert!(code.ct_eq(&RecoveryCode::parse(&code.grouped()).unwrap()));
        assert!(!code.ct_eq(&RecoveryCode::from_entropy([0; 16])));
    }

    #[test]
    fn restore_seeds_differ_by_room_and_session() {
        let pool = [5; 64];
        let one = restore_session_seeds(&pool, &[1; 16], 0);
        assert_ne!(*one, *restore_session_seeds(&pool, &[1; 16], 1));
        assert_ne!(*one, *restore_session_seeds(&pool, &[2; 16], 0));
        assert_ne!(*one, *restore_session_seeds(&[6; 64], &[1; 16], 0));
        assert_eq!(*one, *restore_session_seeds(&pool, &[1; 16], 0));
    }

    #[test]
    fn nothing_secret_is_printed() {
        let code = RecoveryCode::from_entropy(counting());
        let keys = code.keys();
        for printed in [format!("{code:?}"), format!("{keys:?}")] {
            assert!(!printed.contains("0004"), "{printed}");
            assert!(!printed.contains("[0, 1, 2"), "{printed}");
        }
    }
}
