//! The relay protocol of cooperative editing (ADR 0031 decision 1): it defines the wire frames,
//! the client's session and the relay's room rules as pure state machines over bytes and
//! passed-in time.
//!
//! Pure and wasm-compatible (`CLAUDE.md` §6): no socket, clock, randomness, filesystem or thread.
//! The caller (the editor's wasm session, the relay server) feeds received bytes, the current
//! time and entropy in and carries the bytes and events that come out. Everything that leaves a
//! client is sealed by `curvyo-crypto-core`; there is no unsealed path (ADR 0008 §1).

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod backup;
pub mod channel;
mod client;
mod devices;
pub mod discovery;
mod entropy;
mod frame;
mod invite_link;
mod library_blob;
mod library_stream;
pub mod machine_member;
pub mod machine_record;
mod membership;
mod pairing;
mod recovery_code;
mod relay;
mod server_address;
mod stream_tag;
mod tagged_snapshots;
mod thumbnail;
mod time;
mod workspace_stream;

pub use backup::{BackupExchange, BackupOutcome};
pub use client::{
    ClientOutput, ClientSession, FULL_RETRY_MS, FetchProgress, FullCause, InviteSecret,
    NACK_RETRY_MS, PendingAct, PendingKind, ProbeError, ProbeVerdict, RoomProbe, SNAPSHOT_BYTES,
    SNAPSHOT_RECORDS, SessionConfig, SessionError, SessionEvent, SessionStart, ShareSnapshot,
    full_cause, stream_snapshot_due,
};
pub use devices::{
    DeviceAction, Plan, Target, WorkspaceInput, may_readmit, reconcile, reconcile_with_left,
};
pub use frame::{
    BLOB_ENVELOPE_MAX, BLOB_GET_MAX, CHANNEL_BODY_MAX, ChannelReason, ClientFrame, ConnectionId,
    FETCH_TAGS_MAX, FrameError, LinkKind, LinkOutcome, MAX_MESSAGE_LEN, NackReason,
    OLDEST_PROTOCOL_VERSION, OWNER_NAME_MAX, PROTOCOL_CLOUD, PROTOCOL_MACHINE, PROTOCOL_TAGS,
    PROTOCOL_VERSION, PairCloseReason, RecordKind, RefusalReason, RelayFrame, RoomId, TicketBytes,
};
pub use invite_link::{InviteKind, InviteLink, InviteLinkError};
pub use library_blob::{
    BLOB_HASH_BYTES, BLOB_STREAM_ID, BlobAssembler, BlobPart, MAX_BLOB_BYTES, decode_blob_entry,
    decode_blob_part, encode_blob_entry, encode_blob_parts,
};
pub use library_stream::{
    DEVICES_STREAM_ID, GroupRecord, LIBRARY_STREAM_ID, encode_group_snapshot,
    encode_group_snapshot_with_blobs, encode_library_record, group_snapshot_assembler,
    route_group_record,
};
pub use membership::{
    MembershipNotice, admin_remains, admin_set, left_by_own_hand, membership_notices,
};
pub use pairing::{
    CHECK_WORD_COUNT, PAIR_WRONG_TRIES, PairEvent, PairFailure, PairJoiner, PairOpener, PairOutput,
    PairingError, check_word,
};
pub use recovery_code::{
    RecoveryCodeError, RecoveryCodeRestore, RestoreDone, RestorePlans, RestoreRecord,
    may_make_recovery_code, recovery_code_admission, recovery_code_removals,
    recovery_codes_before_leave, restore_plans,
};
pub use relay::{
    ADMISSION_MS, BACKUP_RECORD_MAX, BACKUPS_PER_ACCOUNT_MAX, Backups, Bytes,
    CHANNEL_MESSAGE_BURST, CHANNEL_MESSAGES_PER_SECOND, CHANNEL_OPENS_PER_MINUTE,
    CHANNELS_PER_CONNECTION, ConnectorPresence, FAILED_PROOF_WINDOW_MS, FAILED_PROOFS, Gate,
    IndexEntry, LimitConfig, Limits, Login, MemoryStore, Owner, PAIR_JOINS_PER_SLOT,
    PAIR_MESSAGE_MAX, PAIR_SLOT_LIFETIME_MS, PAIR_SLOTS_PER_SERVER, PairSlots, Quotas,
    RECORD_BURST, RECORDS_PER_SECOND, REFUSAL_MS, REFUSED_HELLO_WAIT_MS, ROOM_QUOTA_DEFAULT, Relay,
    RelayOutput, RestoreError, RoomIndex, RoomLink, RoomLog, STAGED_BYTES_MAX, SnapshotIndex,
    Source, StoreOp, StoredBackup, StoredRead, StoredRecord, StoredRoom, StreamTag,
    UNAUTHENTICATED_PER_SOURCE, UNAUTHENTICATED_TOTAL, USAGE_INTERVAL_MS, link_message,
};
pub use server_address::{
    NOT_ENCRYPTED_TEXT, PlainAddress, check_encrypted, is_loopback_host, normalize_server_address,
};
pub use stream_tag::{stream_tag, thumbnail_tag};
pub use tagged_snapshots::{TaggedEntries, TaggedSnapshots};
pub use thumbnail::{
    THUMBNAIL_BLOB_MAX, decode_thumbnail, encode_thumbnail, is_thumbnail_png, thumbnail_hash,
};
pub use time::Millis;
pub use workspace_stream::{
    InnerHeader, PART_BYTES, PART_PADDING, SNAPSHOT_STREAM_VERSION, SnapshotAssembler, StreamEntry,
    StreamError, decode_inner_record, encode_inner_record, encode_snapshot_stream, snapshot_due,
    split_snapshot,
};
