//! The connector's self-removal from its machine room before it moves to another owner
//! (`specs/yccg-cloud` adrs.md §d.2.6, criterion 77): `RemoveMember{itself}` signed on the
//! connector's heads, and the relay's answer that it took it.

use curvyo_crypto_core::keyring::{Entry, Payload};

use super::{MachineMember, MemberOutput, Stage};
use crate::frame::{ClientFrame, RefusalReason, RelayFrame};

impl MachineMember {
    /// Writes the self-removal into the room's keyring; `None` before the admission or when the
    /// entry cannot be signed. The relay's `Refused{removed}`, which closes this connection
    /// once the entry is in its keyring, ends the leave with [`MemberOutput::Left`]; a relay
    /// that did not take it answers the `Ping` sent after it and closes nothing.
    pub fn leave(&mut self) -> Option<Vec<MemberOutput>> {
        if self.stage != Stage::Admitted {
            return None;
        }
        let entry = Entry::sign(
            self.ring.heads(),
            &self.keys,
            Payload::RemoveMember {
                member: self.own_member(),
            },
        )
        .ok()?;
        let bytes = entry.encode().ok()?;
        self.leaving = true;
        Some(vec![
            MemberOutput::Send(ClientFrame::Keyring { entry: bytes }.encode()),
            MemberOutput::Send(ClientFrame::Ping.encode()),
        ])
    }

    /// While leaving: whether `frame` is the relay's word that it took the self-removal.
    pub(super) fn left_by(&mut self, frame: &RelayFrame) -> bool {
        if !self.leaving {
            return false;
        }
        let left = matches!(
            frame,
            RelayFrame::Refused {
                reason: RefusalReason::Removed | RefusalReason::NotAMember
            }
        );
        if left {
            self.leaving = false;
            self.stage = Stage::Over;
        }
        left
    }
}
