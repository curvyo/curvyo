//! The device group's writes to the cloud's Recent (`specs/yccg-cloud` c3, ux-notes 21.4, 21.5).
//!
//! An opening is committed to the local devices list at once, then goes out through c1's
//! coalescer; Remove, Clear list or the switch go out at once; an entry found while the switch
//! is off is deleted.

use curvyo_document_core::{DevicesList, RecentEntry, UnixMillis};
use curvyo_sync_core::Millis;

use super::DeviceGroupGlue;

fn unix(now: Millis) -> UnixMillis {
    UnixMillis::new(i64::try_from(now.0).unwrap_or(i64::MAX))
}

impl DeviceGroupGlue {
    /// An opening of a cloud document (criterion 49 a, b): written into the local devices list
    /// at once by the rule of `DevicesList::record_opening` (nothing while off, the newest entry
    /// at most once per 60 s), sent at once after a quiet period, later ones at most once per
    /// 15 s, offline when the connection returns. `opening.at` is the binding's time; unset (0)
    /// or later than `now` it is `now` (openings the host took together keep their order, UX
    /// review of c2/c3, M3). Whether it wrote.
    pub fn record_recent_opening(&mut self, mut opening: RecentEntry, now: Millis) -> bool {
        if self.removed || self.deleted {
            return false;
        }
        if opening.at.get() <= 0 || opening.at > unix(now) {
            opening.at = unix(now);
        }
        self.write_coalesced(now, |list| {
            matches!(list.record_opening(&opening), Ok(true))
        })
    }

    /// Remove (criterion 50 a): the entry of `document` leaves the list here at once and goes
    /// out at once. Whether there was one.
    pub fn remove_recent(&mut self, document: [u8; 16], now: Millis) -> bool {
        self.write_at_once(now, |list| matches!(list.remove_recent(document), Ok(true)))
    }

    /// Clear list (criterion 50 b), at once.
    pub fn clear_recent(&mut self, now: Millis) -> bool {
        self.write_at_once(now, |list| matches!(list.clear_recent(unix(now)), Ok(true)))
    }

    /// "Keep a recent list" (criterion 50 c), at once; off also clears.
    pub fn set_keep_recent(&mut self, on: bool, now: Millis) -> bool {
        self.write_at_once(now, |list| {
            matches!(list.set_recent_on(on, unix(now)), Ok(true))
        })
    }

    /// Whether the group keeps a recent list.
    #[must_use]
    pub fn keep_recent(&self) -> bool {
        self.list.recent_on()
    }

    /// The group's shown entries, newest first (`DevicesList::recent`).
    #[must_use]
    pub fn recent(&self) -> Vec<RecentEntry> {
        self.list.recent()
    }

    /// After an import: an entry written by a device that had not seen Off is deleted
    /// (criterion 50 c, the race).
    pub(super) fn drop_recent_while_off(&mut self) {
        if matches!(self.list.drop_recent_while_off(), Ok(true)) {
            self.files_changed = true;
            self.bump();
        }
    }

    fn write_at_once(&mut self, now: Millis, write: impl FnOnce(&DevicesList) -> bool) -> bool {
        self.now = now;
        if self.removed || self.deleted || !write(&self.list) {
            return false;
        }
        self.files_changed = true;
        self.bump();
        self.export_list();
        self.pump();
        true
    }
}
