//! The social platforms of a card's profile lines and the link each platform's name builds
//! (criteria 21 and 42 of `specs/0170-qr-studio`; slice 3's Social type reuses this table).

use curvyo_extension_core::ChoiceOption;

use super::uri::percent_encode;

const fn platform(id: &'static str, label: &'static str, host: &'static str) -> ChoiceOption {
    ChoiceOption {
        id,
        label,
        detail: Some(host),
        group: None,
    }
}

/// The platforms, the first one the default of a new profile (**Proposal**, criterion 42's list).
pub(crate) const PLATFORMS: &[ChoiceOption] = &[
    platform("instagram", "Instagram", "instagram.com"),
    platform("x", "X", "x.com"),
    platform("facebook", "Facebook", "facebook.com"),
    platform("linkedin", "LinkedIn", "linkedin.com"),
    platform("youtube", "YouTube", "youtube.com"),
    platform("tiktok", "TikTok", "tiktok.com"),
    platform("github", "GitHub", "github.com"),
    platform("mastodon", "Mastodon", "@name@host"),
    platform("telegram", "Telegram", "t.me"),
    platform("whatsapp", "WhatsApp", "wa.me"),
    platform("other", "Other", "link"),
];

/// The link of a profile: a full `http(s)` link is taken as typed, a name is put into the
/// platform's template (a leading `@` is dropped; `Mastodon`'s `@name@host` becomes
/// `https://host/@name`; `WhatsApp` takes the digits of a number), the profile of `other` as typed.
pub(crate) fn profile_url(platform: &str, profile: &str) -> String {
    let profile = profile.trim();
    let lower = profile.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") || platform == "other" {
        return profile.to_owned();
    }
    let name = profile.trim_start_matches('@').trim_end_matches('/');
    let name_encoded = percent_encode(name, "");
    match platform {
        "instagram" => format!("https://www.instagram.com/{name_encoded}"),
        "x" => format!("https://x.com/{name_encoded}"),
        "facebook" => format!("https://www.facebook.com/{name_encoded}"),
        "linkedin" => format!("https://www.linkedin.com/in/{name_encoded}"),
        "youtube" => format!("https://www.youtube.com/@{name_encoded}"),
        "tiktok" => format!("https://www.tiktok.com/@{name_encoded}"),
        "github" => format!("https://github.com/{name_encoded}"),
        "telegram" => format!("https://t.me/{name_encoded}"),
        "whatsapp" => format!(
            "https://wa.me/{}",
            name.chars()
                .filter(char::is_ascii_digit)
                .collect::<String>()
        ),
        "mastodon" => match name.split_once('@') {
            Some((user, host)) if !user.is_empty() && !host.is_empty() => format!(
                "https://{}/@{}",
                percent_encode(host, ""),
                percent_encode(user, "")
            ),
            _ => profile.to_owned(),
        },
        _ => profile.to_owned(),
    }
}
