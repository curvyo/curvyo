//! The link types: Social, File, Media, Smart home and JSON.
//!
//! Sources, as known for slice 3 of `specs/0170-qr-studio` (none re-fetched): the platform templates of
//! `social.rs`; `https://open.spotify.com/<kind>/<id>` for a `spotify:<kind>:<id>` URI;
//! `https://www.youtube.com/watch?v=<id>` for a `youtu.be/<id>` short link; JSON syntax by
//! `serde_json`, used only to check it (never to rewrite it, so key order, numbers and escapes of
//! the text stay as typed; [`compact`] strips the white space outside strings by hand).

use super::social::profile_url;
use super::uri::{lf, percent_decode, split_scheme, url};
use super::{Built, FieldProblem, Payload};

fn fail(key: &'static str, id: &'static str) -> Built {
    Err(vec![FieldProblem::new(key, id)])
}

/// The host of an `http(s)` link, lower case, and whether it carries `user:password@`.
fn host_of(link: &str) -> Option<(String, bool)> {
    let lower = link.trim().to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let credentials = authority.contains('@');
    let host = authority.rsplit('@').next().unwrap_or("");
    Some((host.split(':').next().unwrap_or("").to_owned(), credentials))
}

/// The hosts a platform's profile links live on.
fn hosts(platform: &str) -> &'static [&'static str] {
    match platform {
        "instagram" => &["instagram.com"],
        "x" => &["x.com", "twitter.com"],
        "facebook" => &["facebook.com", "fb.com"],
        "linkedin" => &["linkedin.com"],
        "youtube" => &["youtube.com", "youtu.be"],
        "tiktok" => &["tiktok.com"],
        "github" => &["github.com"],
        "telegram" => &["t.me", "telegram.me"],
        "whatsapp" => &["wa.me"],
        _ => &[],
    }
}

/// Whether `name` uses only the characters the platform allows in a handle.
fn name_fits(platform: &str, name: &str) -> bool {
    let allowed = |c: char| match platform {
        "instagram" | "tiktok" => c.is_ascii_alphanumeric() || c == '.' || c == '_',
        "x" | "telegram" => c.is_ascii_alphanumeric() || c == '_',
        "github" | "linkedin" => c.is_ascii_alphanumeric() || c == '-',
        "facebook" => c.is_ascii_alphanumeric() || c == '.',
        "youtube" => c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'),
        _ => true,
    };
    !name.is_empty() && name.chars().all(allowed)
}

/// A social profile (criterion 42).
pub(crate) fn social(platform: &str, profile: &str) -> Built {
    const KEY: &str = "social_profile";
    let profile = profile.trim();
    if profile.is_empty() {
        return fail(KEY, "social_profile_empty");
    }
    let mut notes = Vec::new();
    if let Some((host, credentials)) = host_of(profile) {
        if credentials {
            return fail(KEY, "social_credentials");
        }
        let known = hosts(platform);
        let belongs = known
            .iter()
            .any(|known| host == *known || host.ends_with(&format!(".{known}")));
        if platform != "other" && !belongs {
            notes.push(FieldProblem::new(KEY, "social_host"));
        }
    } else {
        let name = profile.trim_start_matches('@');
        match platform {
            "whatsapp" if !name.chars().any(|c| c.is_ascii_digit()) => {
                return fail(KEY, "social_whatsapp_number");
            }
            "mastodon" if !matches!(name.split_once('@'), Some((user, host)) if !user.is_empty() && !host.is_empty()) =>
            {
                return fail(KEY, "social_mastodon");
            }
            "other" => return fail(KEY, "url_no_scheme"),
            "whatsapp" | "mastodon" => {}
            _ if !name_fits(platform, name) => {
                notes.push(FieldProblem::new(KEY, "social_name_chars"));
            }
            _ => {}
        }
    }
    let mut built = url(KEY, &profile_url(platform, profile))?;
    notes.append(&mut built.notes);
    Ok(Payload {
        text: built.text,
        notes,
    })
}

/// A File link (criterion 43): a web address; the label is not part of it.
pub(crate) fn file(address: &str) -> Built {
    url("file_url", address)
}

/// The provider a media link belongs to, for the hint beside the field.
#[must_use]
pub fn media_provider(address: &str) -> Option<&'static str> {
    let lower = address.trim().to_ascii_lowercase();
    let host = host_of(&lower).map_or_else(
        || lower.split(['/', '?', ':']).next().unwrap_or("").to_owned(),
        |(host, _)| host,
    );
    let ends = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    if lower.starts_with("spotify:") || ends("spotify.com") || ends("spoti.fi") {
        Some("Spotify")
    } else if ends("youtube.com") || ends("youtu.be") {
        Some("YouTube")
    } else if ends("vimeo.com") {
        Some("Vimeo")
    } else {
        None
    }
}

/// The https link a pasted `spotify:` URI or `youtu.be` short link means, `None` for any other text.
fn media_link(address: &str) -> Option<String> {
    let address = address.trim();
    if let Some(rest) = address.strip_prefix("spotify:") {
        let (kind, id) = rest.split_once(':')?;
        let known = ["track", "album", "playlist", "episode", "show", "artist"];
        let id_ok = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric());
        return (known.contains(&kind) && id_ok)
            .then(|| format!("https://open.spotify.com/{kind}/{id}"));
    }
    let lower = address.to_ascii_lowercase();
    let bare = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    if bare.starts_with("youtu.be/") {
        let tail = &address[address.len() - (bare.len() - "youtu.be/".len())..];
        let (id, query) = tail.split_once('?').unwrap_or((tail, ""));
        if id.is_empty() {
            return None;
        }
        let extra = if query.is_empty() {
            String::new()
        } else {
            format!("&{query}")
        };
        return Some(format!("https://www.youtube.com/watch?v={id}{extra}"));
    }
    None
}

/// A media link (criterion 44).
pub(crate) fn media(address: &str) -> Built {
    url(
        "media_url",
        &media_link(address).unwrap_or_else(|| address.to_owned()),
    )
}

/// The words of the query names a secret hides in (criterion 46).
const SECRET_WORDS: [&str; 6] = ["token", "key", "secret", "password", "access_token", "auth"];

fn names_a_secret(link: &str) -> bool {
    let query = link
        .split_once('?')
        .map_or("", |(_, query)| query.split('#').next().unwrap_or(""));
    query.split('&').any(|pair| {
        let name = percent_decode(pair.split('=').next().unwrap_or("")).to_ascii_lowercase();
        SECRET_WORDS.iter().any(|word| {
            name == *word
                || name.ends_with(&format!("_{word}"))
                || name.ends_with(&format!("-{word}"))
                || name.starts_with(&format!("{word}_"))
                || (name.ends_with(word) && *word != "auth")
        })
    })
}

/// A Smart home link (criterion 46): an https endpoint or a deep link.
pub(crate) fn smart_home(deep: bool, address: &str) -> Built {
    const KEY: &str = "smart_home_address";
    let address = address.trim();
    if address.is_empty() {
        return fail(KEY, "smart_home_empty");
    }
    let mut built = url(KEY, address)?;
    let scheme = split_scheme(address).map_or(String::new(), |(s, _)| s.to_ascii_lowercase());
    if deep {
        if built.notes.iter().any(|n| n.id == "url_script_scheme") {
            return fail(KEY, "smart_home_script");
        }
    } else if scheme != "https" && scheme != "http" {
        return fail(KEY, "smart_home_https");
    }
    if names_a_secret(address) {
        built
            .notes
            .push(FieldProblem::new(KEY, "smart_home_secret"));
    }
    Ok(built)
}

/// The line and column (1 based) of the first syntax error of `text` as JSON, `None` when it parses.
#[must_use]
pub fn json_error(text: &str) -> Option<(usize, usize)> {
    serde_json::from_str::<serde_json::Value>(text)
        .err()
        .map(|error| (error.line(), error.column()))
}

/// The JSON type (criterion 47): the text as typed, line breaks as LF; with `validate` a syntax
/// error is a note.
pub(crate) fn json(text: &str, validate: bool) -> Built {
    if text.trim().is_empty() {
        return fail("json_text", "json_empty");
    }
    let text = lf(text);
    let mut notes = Vec::new();
    if validate && let Some((line, column)) = json_error(&text) {
        let mut note = FieldProblem::new("json_text", "json_invalid");
        note.entry = u32::try_from(line).ok();
        note.limit = u32::try_from(column).ok();
        notes.push(note);
    }
    Ok(Payload { text, notes })
}

/// `text` without the white space outside its strings; `None` when it is no JSON. Nothing inside a
/// string, no number, no key order and no escape changes.
#[must_use]
pub fn compact(text: &str) -> Option<String> {
    json_error(text).is_none().then_some(())?;
    let mut out = String::with_capacity(text.len());
    let (mut in_string, mut escaped) = (false, false);
    for c in text.chars() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if !matches!(c, ' ' | '\t' | '\n' | '\r') {
            out.push(c);
        }
    }
    Some(out)
}
