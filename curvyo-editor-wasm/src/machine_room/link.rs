//! An admin's link of a machine room to its account (`specs/yccg-cloud` adrs.md
//! §d.2.1, criteria 76, 77; UX review S1): a signed `Link{machine}` on a ticketed connection,
//! the founding connection's or a later session's.

use curvyo_crypto_core::keyring::Role;
use curvyo_sync_core::{ClientFrame, LinkKind, link_message};

use super::{MachineRoom, RoomEvent};

impl MachineRoom {
    /// Links the room to `account` as `machine` once this admin is admitted (the founding one at
    /// the `Welcome`, a later session when the keyring served after it shows the admin role): the caller sent
    /// that account's login ticket as the connection's first frame (the relay refuses
    /// the connection for a `Link` it does not accept, which ends it). The relay then names the owner to the
    /// connector (`Owner`), and the room counts to the account (`specs/yccg-cloud` adrs.md
    /// §d.2.1, criteria 76, 77; UX review S1).
    pub fn link_to_account(&mut self, account: [u8; 16]) {
        self.link_account = Some(account);
    }

    pub(super) fn send_link(&mut self, out: &mut Vec<RoomEvent>) {
        let (Some(account), Some(nonce)) = (self.link_account, self.nonce) else {
            return;
        };
        if self.link_sent || self.role() != Some(Role::Admin) {
            return;
        }
        self.link_sent = true;
        let signature =
            self.keys
                .sign(&link_message(self.room, account, LinkKind::Machine, &nonce));
        Self::send(
            out,
            &ClientFrame::Link {
                kind: LinkKind::Machine,
                signature,
            },
        );
    }
}
