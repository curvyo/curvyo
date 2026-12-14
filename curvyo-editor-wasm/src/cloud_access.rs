//! What one link or group knows of the cloud's login rule: who it is to the cloud, what the cloud
//! refused and the grace line, from the relay session's events (`specs/yccg-cloud/ux-notes.md`
//! 15.0, 15.3 to 15.5).

use curvyo_sync_core::{ClientSession, LinkKind, LinkOutcome, RefusalReason, RoomId, SessionEvent};
use curvyo_ui_core::cloud_access_text::{self as texts, Access, Who};
use curvyo_ui_core::share_text::server_shown;
use serde_json::{Value, json};

/// The login side of one relay session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CloudAccess {
    /// The device group room this device names on every connection.
    group: Option<RoomId>,
    /// Who the device is to the cloud: it decides the words.
    who: Who,
    /// What the cloud refused, if it did.
    access: Option<Access>,
    /// The first second the cloud refuses this device (0: no grace runs).
    grace_end: u64,
    /// The relay's last answer to this device's `Link`, until the host takes it.
    link_outcome: Option<LinkOutcome>,
}

impl Default for CloudAccess {
    fn default() -> Self {
        Self {
            group: None,
            who: Who::Browser,
            access: None,
            grace_end: 0,
            link_outcome: None,
        }
    }
}

impl CloudAccess {
    /// Hands the session what its next connection presents: the device group it names, who the
    /// device is, and a login `ticket` with the account it stands for (and what to link as) when
    /// the browser has a session. Call it before the connection opens.
    pub(crate) fn prepare(
        &mut self,
        client: &mut ClientSession,
        group: Option<RoomId>,
        who: Who,
        ticket: Option<([u8; 16], [u8; 32])>,
        link: Option<LinkKind>,
    ) {
        self.group = group;
        self.who = who;
        if let Some(room) = group {
            client.name_device_group(room);
        }
        if let Some((account, ticket)) = ticket {
            client.present_ticket(account, ticket, link);
        }
    }

    /// Reads a session event: what the cloud refused, the grace and the `Link` answer. `true`
    /// when something the views show changed.
    pub(crate) fn event(&mut self, event: &SessionEvent) -> bool {
        match event {
            SessionEvent::Refused(reason) => {
                let access = match reason {
                    RefusalReason::LoginRequired => Access::LoginRequired,
                    RefusalReason::AccountDisabled => Access::AccountDisabled,
                    // A current app's own frames are never malformed by design (goldens): the
                    // cloud speaks a newer protocol (criterion 41).
                    RefusalReason::Protocol => Access::NeedsNewer,
                    _ => return false,
                };
                self.access = Some(access);
                self.grace_end = 0;
                true
            }
            SessionEvent::Grace { end } => {
                let changed = self.grace_end != *end;
                self.grace_end = *end;
                changed
            }
            SessionEvent::LinkDone(outcome) => {
                self.link_outcome = Some(*outcome);
                true
            }
            _ => false,
        }
    }

    /// The state a successor link starts with: the same device group and who the device is, and
    /// nothing refused yet.
    pub(crate) fn successor(&self) -> Self {
        Self {
            group: self.group,
            who: self.who,
            ..Self::default()
        }
    }

    /// The device group room this device names on every connection.
    pub(crate) fn group(&self) -> Option<RoomId> {
        self.group
    }

    /// What the cloud refused.
    pub(crate) fn access(&self) -> Option<Access> {
        self.access
    }

    /// Who the device is to the cloud.
    pub(crate) fn who(&self) -> Who {
        self.who
    }

    /// The answer to the last `Link`, taken: the word the host reads (`done`, `linked-room`,
    /// `linked-account`, `store`), empty when none came.
    pub(crate) fn take_link_outcome(&mut self) -> &'static str {
        match self.link_outcome.take() {
            None => "",
            Some(LinkOutcome::Done) => "done",
            Some(LinkOutcome::LinkedRoom) => "linked-room",
            Some(LinkOutcome::LinkedAccount) => "linked-account",
            Some(LinkOutcome::Store) => "store",
        }
    }

    /// `{kind, word, state, line, signInAgain}` of what the cloud refused, else `null`. `room` is
    /// the workspace's name, `None` for the device group; `waiting` the changes that wait.
    pub(crate) fn access_json(&self, room: Option<&str>, server: &str, waiting: usize) -> Value {
        let Some(access) = self.access else {
            return Value::Null;
        };
        let cloud = server_shown(server);
        json!({
            "kind": access.name(),
            "word": access.word(self.who),
            "state": texts::state_text(access, self.who, waiting),
            "line": texts::access_line(access, self.who, room, cloud),
            "signInAgain": access == Access::LoginRequired && self.who == Who::SessionEnded,
        })
    }

    /// `{end, line}` while a grace runs on a device the cloud has not refused yet, else `null`.
    /// A browser's line is the Account block's (the page asks `grace_account_line`), so only
    /// the desktop's `line` is filled.
    pub(crate) fn grace_json(&self, server: &str) -> Value {
        if self.grace_end == 0 || self.access.is_some() {
            return Value::Null;
        }
        let line = if self.who == Who::Desktop {
            texts::grace_devices_line(self.grace_end, server_shown(server))
        } else {
            String::new()
        };
        json!({"end": self.grace_end, "line": line})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_login_refusal_is_a_state_with_its_words() {
        let mut cloud = CloudAccess::default();
        assert!(cloud.event(&SessionEvent::Refused(RefusalReason::LoginRequired)));
        let json = cloud.access_json(None, "wss://cloud.lan:443", 3);
        assert_eq!(json["kind"], "login-required");
        assert_eq!(json["word"], "Login required");
        assert_eq!(json["state"], "Login required, 3 changes waiting");
        assert_eq!(json["signInAgain"], false);
        assert!(
            json["line"]
                .as_str()
                .unwrap()
                .starts_with("This cloud requires a login.")
        );
    }

    #[test]
    fn a_session_that_ended_says_sign_in_again_with_its_button() {
        let mut cloud = CloudAccess {
            who: Who::SessionEnded,
            ..CloudAccess::default()
        };
        cloud.event(&SessionEvent::Refused(RefusalReason::LoginRequired));
        let json = cloud.access_json(None, "wss://cloud.lan:443", 0);
        assert_eq!(json["word"], "Sign in again");
        assert_eq!(json["signInAgain"], true);
        assert_eq!(
            json["line"],
            "Your sign-in has ended. Changes wait on this device until you sign in again."
        );
    }

    #[test]
    fn a_desktop_group_line_names_the_cloud_and_the_way_out() {
        let mut cloud = CloudAccess {
            who: Who::Desktop,
            ..CloudAccess::default()
        };
        cloud.event(&SessionEvent::Refused(RefusalReason::LoginRequired));
        let line = cloud.access_json(None, "wss://cloud.lan:443", 0)["line"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(line.contains("Add a browser at cloud.lan as a device"));
        let room = cloud.access_json(Some("Box job"), "wss://cloud.lan:443", 0)["line"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(
            room,
            "This cloud requires a login to keep syncing Box job. Your work stays on this device."
        );
    }

    #[test]
    fn a_disabled_account_and_a_newer_cloud_have_their_states() {
        let mut cloud = CloudAccess::default();
        cloud.event(&SessionEvent::Refused(RefusalReason::AccountDisabled));
        assert_eq!(
            cloud.access_json(None, "wss://cloud.lan:443", 0)["word"],
            "Account disabled"
        );
        let mut cloud = CloudAccess::default();
        cloud.event(&SessionEvent::Refused(RefusalReason::Protocol));
        let json = cloud.access_json(Some("Box job"), "wss://cloud.lan:443", 0);
        assert_eq!(json["word"], "Needs a newer Curvyo");
        assert_eq!(json["line"], "");
    }

    #[test]
    fn other_refusals_are_no_cloud_state() {
        let mut cloud = CloudAccess::default();
        assert!(!cloud.event(&SessionEvent::Refused(RefusalReason::NotAMember)));
        assert!(!cloud.event(&SessionEvent::Refused(RefusalReason::Removed)));
        assert_eq!(cloud.access(), None);
        assert!(cloud.access_json(None, "wss://cloud.lan:443", 0).is_null());
    }

    #[test]
    fn the_grace_line_comes_and_goes_with_the_relays_frames() {
        let mut cloud = CloudAccess {
            who: Who::Desktop,
            ..CloudAccess::default()
        };
        assert!(cloud.grace_json("wss://cloud.lan:443").is_null());
        assert!(cloud.event(&SessionEvent::Grace { end: 1_799_798_400 }));
        let grace = cloud.grace_json("wss://cloud.lan:443");
        assert_eq!(grace["end"], 1_799_798_400_u64);
        assert_eq!(
            grace["line"],
            "Your devices need an account on this cloud from 13 Jan 2027. Link them in the web app at cloud.lan."
        );
        assert!(!cloud.event(&SessionEvent::Grace { end: 1_799_798_400 }));
        assert!(cloud.event(&SessionEvent::Grace { end: 0 }));
        assert!(cloud.grace_json("wss://cloud.lan:443").is_null());
    }

    #[test]
    fn a_browser_gets_the_end_and_no_line_of_its_own() {
        let mut cloud = CloudAccess::default();
        cloud.event(&SessionEvent::Grace { end: 1_799_798_400 });
        let grace = cloud.grace_json("wss://cloud.lan:443");
        assert_eq!(grace["end"], 1_799_798_400_u64);
        assert_eq!(grace["line"], "");
    }

    #[test]
    fn the_grace_ends_with_the_refusal() {
        let mut cloud = CloudAccess::default();
        cloud.event(&SessionEvent::Grace { end: 5 });
        cloud.event(&SessionEvent::Refused(RefusalReason::LoginRequired));
        assert!(cloud.grace_json("wss://cloud.lan:443").is_null());
    }

    #[test]
    fn the_link_answer_is_taken_once_in_its_word() {
        let mut cloud = CloudAccess::default();
        assert_eq!(cloud.take_link_outcome(), "");
        for (outcome, word) in [
            (LinkOutcome::Done, "done"),
            (LinkOutcome::LinkedRoom, "linked-room"),
            (LinkOutcome::LinkedAccount, "linked-account"),
            (LinkOutcome::Store, "store"),
        ] {
            assert!(cloud.event(&SessionEvent::LinkDone(outcome)));
            assert_eq!(cloud.take_link_outcome(), word);
            assert_eq!(cloud.take_link_outcome(), "");
        }
    }
}
