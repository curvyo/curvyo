//! How one device of the devices list is stored as a Loro map of optional fields.
//!
//! A device is `{label, browser?}`; the recovery member of ADR zway decision 4 (note 2026-12-15)
//! adds `recovery: true` and the optional `made`, `used` (Unix seconds), `used_for` (64 hex),
//! `backup_id` (32 hex) and `backup_write` (128 hex). Every one of them is optional and ignored by
//! readers that predate it, so `format_version` stays 1 (ADR 0040 decision 1); a field of another
//! shape reads as absent.

use std::collections::HashMap;
use std::fmt;

use loro::LoroValue;

const KEY_LABEL: &str = "label";
const KEY_BROWSER: &str = "browser";
const KEY_RECOVERY: &str = "recovery";
const KEY_MADE: &str = "made";
const KEY_USED: &str = "used";
const KEY_USED_FOR: &str = "used_for";
const KEY_BACKUP_ID: &str = "backup_id";
const KEY_BACKUP_WRITE: &str = "backup_write";

/// One listed device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceEntry {
    /// The device's member id (its ed25519 public key).
    pub member: [u8; 32],
    /// The name the maker gave it.
    pub label: String,
    /// Whether it is the app in a browser (it marks itself, ADR 0040 decision 1).
    pub browser: bool,
    /// The recovery member's fields: this row is the group's recovery code, not a device
    /// (stored as `recovery: true`).
    pub recovery_code: Option<RecoveryCodeEntry>,
}

/// What the devices list keeps about the recovery member, all optional. The server learns none of
/// it (the list is sealed in the group room); on every device the list is cleartext at rest, so
/// the record's write key lies there in clear (security document 5.2, 5.3).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct RecoveryCodeEntry {
    /// When the code was made, Unix seconds of the making device's clock.
    pub made: Option<u64>,
    /// When a restore last used it, Unix seconds of the restoring browser's clock.
    pub used: Option<u64>,
    /// The member id of the device the last restore added.
    pub used_for: Option<[u8; 32]>,
    /// The recovery record's id.
    pub backup_id: Option<[u8; 16]>,
    /// The recovery record's write entropy, so any group device can link or delete the record.
    pub backup_write: Option<[u8; 64]>,
}

impl fmt::Debug for RecoveryCodeEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecoveryCodeEntry")
            .field("made", &self.made)
            .field("used", &self.used)
            .field("used_for", &self.used_for.as_ref().map(|m| hex(m)))
            .field("backup_id", &self.backup_id.as_ref().map(|id| hex(id)))
            .field(
                "backup_write",
                &self.backup_write.as_ref().map(|_| "[secret]"),
            )
            .finish()
    }
}

/// The map a device is stored as; `None` for a time that does not fit a Loro integer.
pub(crate) fn device_value(entry: &DeviceEntry) -> Option<HashMap<String, LoroValue>> {
    let mut value = HashMap::new();
    value.insert(KEY_LABEL.to_owned(), LoroValue::from(entry.label.as_str()));
    if entry.browser {
        value.insert(KEY_BROWSER.to_owned(), LoroValue::from(true));
    }
    if let Some(code) = &entry.recovery_code {
        value.insert(KEY_RECOVERY.to_owned(), LoroValue::from(true));
        for (key, time) in [(KEY_MADE, code.made), (KEY_USED, code.used)] {
            if let Some(time) = time {
                value.insert(key.to_owned(), LoroValue::from(i64::try_from(time).ok()?));
            }
        }
        let texts = [
            (KEY_USED_FOR, code.used_for.as_ref().map(|m| hex(m))),
            (KEY_BACKUP_ID, code.backup_id.as_ref().map(|id| hex(id))),
            (KEY_BACKUP_WRITE, code.backup_write.as_ref().map(|w| hex(w))),
        ];
        for (key, text) in texts {
            if let Some(text) = text {
                value.insert(key.to_owned(), LoroValue::from(text));
            }
        }
    }
    Some(value)
}

/// The device a map under the key `key` holds; `None` when its key or label has another shape.
pub(crate) fn device_entry(key: &str, fields: &HashMap<String, LoroValue>) -> Option<DeviceEntry> {
    let recovery_code = flag(fields, KEY_RECOVERY).then(|| RecoveryCodeEntry {
        made: time_field(fields, KEY_MADE),
        used: time_field(fields, KEY_USED),
        used_for: string_field(fields, KEY_USED_FOR).and_then(|t| unhex(&t)),
        backup_id: string_field(fields, KEY_BACKUP_ID).and_then(|t| unhex(&t)),
        backup_write: string_field(fields, KEY_BACKUP_WRITE).and_then(|t| unhex(&t)),
    });
    Some(DeviceEntry {
        member: unhex(key)?,
        label: string_field(fields, KEY_LABEL)?,
        browser: flag(fields, KEY_BROWSER),
        recovery_code,
    })
}

/// Whether the field `key` is `true`; absent or of another shape is `false`.
pub(crate) fn flag(fields: &HashMap<String, LoroValue>, key: &str) -> bool {
    matches!(fields.get(key), Some(LoroValue::Bool(true)))
}

fn time_field(fields: &HashMap<String, LoroValue>, key: &str) -> Option<u64> {
    match fields.get(key) {
        Some(LoroValue::I64(seconds)) => u64::try_from(*seconds).ok(),
        _ => None,
    }
}

pub(crate) fn string_field(fields: &HashMap<String, LoroValue>, key: &str) -> Option<String> {
    match fields.get(key) {
        Some(LoroValue::String(text)) => Some(text.to_string()),
        _ => None,
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut out, byte| {
        // Writing to a `String` never fails.
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// The bytes of lower-case hex text of exactly `N` bytes; `None` for any other text.
pub(crate) fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != 2 * N {
        return None;
    }
    let mut out = [0; N];
    let digit = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    let (pairs, _) = text.as_bytes().as_chunks::<2>();
    for (place, [high, low]) in out.iter_mut().zip(pairs) {
        *place = (digit(*high)? << 4) | digit(*low)?;
    }
    Some(out)
}
