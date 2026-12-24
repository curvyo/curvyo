//! The sealing and keyring layer of cooperative editing (ADR 0008, ADR 0010, ADR 0031): every
//! byte that leaves a device for the relay passes through here.
//!
//! Pure and wasm-compatible (`CLAUDE.md` §6): no randomness, clock, filesystem or network.
//! Callers pass in every byte of entropy (identity keys, epoch keys, wrap ephemerals, invite
//! seeds, the nonce seed) and the current time where an expiry is checked. There is no
//! unsealed path and no flag that disables sealing (ADR 0008 §1).

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod aead;
mod agreement;
mod backup;
mod codec;
mod crockford;
mod envelope;
mod error;
mod identity;
mod invite;
pub mod keyring;
mod keys;
pub mod noise;
mod nonce;
mod pair_channel;
mod pair_code;
mod pake;
pub mod recovery_code;
mod wrap;

pub use backup::{
    BACKUP_LABEL_MAX, BACKUP_RECORD_VERSION, BACKUP_SERVER_MAX, BackupContent, BackupId,
    BackupKeys, BackupOp, BackupWriteKey, backup_prf_input, verify_backup_link,
    verify_backup_write,
};
pub use envelope::{
    ENVELOPE_VERSION, EnvelopeHeader, EnvelopeKind, HEADER_LEN, NONCE_LEN, Opened, Sealing, open,
    seal,
};
pub use error::CryptoError;
pub use identity::{Identity, IdentityKeys, MemberId, verify};
pub use invite::{InviteId, InviteKey, verify_claim_proof};
pub use keys::{DocumentId, EpochKey, KeyId};
pub use nonce::NonceStream;
pub use pair_channel::{
    ENROL_MACHINE_CONTEXT, PAIR_CONTEXT, PAIR_MESSAGE_VERSION, PairChannel, PairContext, PairHello,
    PairMessage, PairRole, PairStart,
};
pub use pair_code::{PAIR_SLOTS, PairCode, PairSecret};
pub use recovery_code::{
    RECOVERY_CODE_LABEL, RESTORE_SEEDS_LABEL, RecoveryCode, RecoveryCodeKeys, restore_session_seeds,
};
pub use wrap::{WRAP_LEN, Wrap, unwrap_epoch_key, wrap_epoch_key};
