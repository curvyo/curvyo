//! The mapping from an ID token's claims to an identity: the e-mail domain and group filters and
//! the display name.

use crate::refused::Reason;

/// The most characters of a display name.
pub const NAME_CHARS_MAX: usize = 64;
/// The most UTF-8 bytes of a display name.
pub const NAME_BYTES_MAX: usize = 255;

/// The claims read from a verified ID token; nothing else is looked at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Claims {
    /// `sub`, already checked by `callback::subject_ok`.
    pub subject: String,
    /// `preferred_username`.
    pub preferred_username: Option<String>,
    /// `email`.
    pub email: Option<String>,
    /// `email_verified`; a string is not accepted, so it is `None`.
    pub email_verified: Option<bool>,
    /// The values of the configured group claim.
    pub groups: Vec<String>,
}

/// A provider's filters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filters {
    /// Only a verified e-mail of this domain signs in (compared without case).
    pub email_domain: Option<String>,
    /// Only a member of this group signs in.
    pub allow_group: Option<String>,
}

/// Who signed in, as far as the cloud keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// `sub`.
    pub subject: String,
    /// The name shown.
    pub display_name: String,
    /// The group values, for the admin names; never stored.
    pub groups: Vec<String>,
}

/// The identity of `claims` when they pass `filters`: the e-mail domain first, then the group.
///
/// # Errors
/// [`Reason::EmailDomain`] without a verified e-mail of the domain; [`Reason::Group`] without the
/// allowed group.
pub fn identity(claims: &Claims, filters: &Filters) -> Result<Identity, Reason> {
    if let Some(domain) = &filters.email_domain {
        let verified = claims.email_verified == Some(true);
        let matches = claims
            .email
            .as_deref()
            .and_then(|email| email.rsplit_once('@'))
            .is_some_and(|(_, host)| host.eq_ignore_ascii_case(domain));
        if !(verified && matches) {
            return Err(Reason::EmailDomain);
        }
    }
    if let Some(group) = &filters.allow_group
        && !claims.groups.iter().any(|g| g == group)
    {
        return Err(Reason::Group);
    }
    Ok(Identity {
        subject: claims.subject.clone(),
        display_name: display_name(claims.preferred_username.as_deref(), &claims.subject),
        groups: claims.groups.clone(),
    })
}

/// Whether `c` is dropped from a display name: a control character or a bidirectional
/// formatting character.
fn dropped(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// `text` without dropped characters, cut to 64 characters and 255 bytes at a character
/// boundary.
fn cut(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().filter(|c| !dropped(*c)) {
        if out.chars().count() == NAME_CHARS_MAX || out.len() + c.len_utf8() > NAME_BYTES_MAX {
            break;
        }
        out.push(c);
    }
    out
}

/// The display name: `preferred_username` cut, else the subject cut the same way.
#[must_use]
pub fn display_name(preferred: Option<&str>, subject: &str) -> String {
    let name = preferred.map(cut).unwrap_or_default();
    if name.is_empty() { cut(subject) } else { name }
}
