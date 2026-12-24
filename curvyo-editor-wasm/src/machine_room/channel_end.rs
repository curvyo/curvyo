//! How the app words the end of its channel to the connector (ux-notes 22.4, 22.6).

use curvyo_sync_core::ChannelReason;

/// Why the channel to the connector ended, as the app's states need it (ux-notes 22.4, 22.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelEndWord {
    /// The relay answered `offline`: the connector is not connected (criterion 84).
    Offline,
    /// The handshake or a message failed to verify (criterion 71).
    NotVerified,
    /// A channel that was open ended otherwise: the connector or its link went away
    /// ("Connection lost", criterion 82).
    Lost,
    /// The relay's limits ended it (`limit`, `rate`, `too-large`); the app opens again later.
    Limited,
}

impl ChannelEndWord {
    /// The word the frontend reads.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Offline => "offline",
            Self::NotVerified => "not-verified",
            Self::Lost => "lost",
            Self::Limited => "limited",
        }
    }
}

/// The app's word for the relay's end of a channel that was `ready` or not.
pub(super) fn end_word(reason: ChannelReason, ready: bool) -> ChannelEndWord {
    match reason {
        ChannelReason::Offline | ChannelReason::Gone if !ready => ChannelEndWord::Offline,
        ChannelReason::Limit | ChannelReason::Rate | ChannelReason::TooLarge => {
            ChannelEndWord::Limited
        }
        ChannelReason::Protocol if !ready => ChannelEndWord::NotVerified,
        _ => ChannelEndWord::Lost,
    }
}
