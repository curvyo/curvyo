//! Who is an admin: the `[[admin]]` entries of the config file matched against a sign-in.

use crate::ids::ProviderId;

/// One `[[admin]]` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdminName {
    /// A person by the provider's `sub`.
    Subject {
        /// The `[[oidc]]` id.
        provider: ProviderId,
        /// The `sub`.
        subject: String,
    },
    /// Every member of a group of the provider's group claim.
    Group {
        /// The `[[oidc]]` id.
        provider: ProviderId,
        /// The group value.
        group: String,
    },
}

/// The admin entries of the config file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdminNames(pub Vec<AdminName>);

impl AdminNames {
    /// Whether no admin is named.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether a sign-in with `provider`, `subject` and `groups` is named by an entry of either
    /// form: this decides the account's creation and the session's admin window.
    #[must_use]
    pub fn names(&self, provider: &ProviderId, subject: &str, groups: &[String]) -> bool {
        self.0.iter().any(|entry| match entry {
            AdminName::Subject {
                provider: p,
                subject: s,
            } => p == provider && s == subject,
            AdminName::Group { provider: p, group } => {
                p == provider && groups.iter().any(|g| g == group)
            }
        })
    }

    /// Whether an entry names this subject (the group form cannot be told from the account alone).
    #[must_use]
    pub fn names_subject(&self, provider: &ProviderId, subject: &str) -> bool {
        self.names(provider, subject, &[])
    }
}
