//! A setting's key, the controller's own name of one row.

use super::{
    DUET_PREFIX, Deserialize, FromStr, INI_PREFIX, KeyKind, Ordering, SMOOTHIE_PREFIX, Serialize,
    SettingError, fmt, is_duet_code, is_ini_word, is_smoothie_key,
};

/// The lock key of the active work system (`Make active` on a locked system).
const ACTIVE_SYSTEM: &str = "active-system";

/// A setting's key, `$110`: GRBL family settings are `$` and a number from 0 to 65535. A string,
/// so a later controller can key `G28` or `G54` in the same table.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SettingKey(String);

impl SettingKey {
    /// The key of `$<number>`.
    #[must_use]
    pub fn of(number: u16) -> Self {
        Self(format!("${number}"))
    }

    /// The lock key of a point row (`G28`, `G54`, ...), a name and not a number (ADR sznq 3).
    #[must_use]
    pub fn of_point(key: crate::points::PointKey) -> Self {
        Self(key.name().to_owned())
    }

    /// The lock key of the active work system.
    #[must_use]
    pub fn active_system() -> Self {
        Self(ACTIVE_SYSTEM.to_owned())
    }

    /// The key of the INI key `name` in `section` (both upper case): `ini:AXIS_X.MAX_VELOCITY`.
    /// Anything else than upper case, digits and `_` is not a key; use [`SettingKey::from_str`].
    #[must_use]
    pub fn of_ini(section: &str, name: &str) -> Self {
        Self(format!("{INI_PREFIX}{section}.{name}"))
    }

    /// The key of the Smoothieware config key `name`: `smoothie:alpha_steps_per_mm`.
    #[must_use]
    pub fn of_smoothie(name: &str) -> Self {
        Self(format!("{SMOOTHIE_PREFIX}{name}"))
    }

    /// The key of parameter `letter` of the Duet code `code`: `duet:M92.X`.
    #[must_use]
    pub fn of_duet(code: &str, letter: char) -> Self {
        Self(format!("{DUET_PREFIX}{code}.{letter}"))
    }

    /// What the key names, from its text alone.
    #[must_use]
    pub fn kind(&self) -> KeyKind {
        if let Some(rest) = self.0.strip_prefix(SMOOTHIE_PREFIX) {
            return KeyKind::Smoothie(rest.to_owned());
        }
        if let Some(rest) = self.0.strip_prefix(DUET_PREFIX) {
            let (code, letter) = rest.rsplit_once('.').unwrap_or((rest, "?"));
            return KeyKind::Duet {
                code: code.to_owned(),
                letter: letter.chars().next().unwrap_or('?'),
            };
        }
        if let Some(rest) = self.0.strip_prefix(INI_PREFIX) {
            let (section, name) = rest.split_once('.').unwrap_or((rest, ""));
            return KeyKind::Ini {
                section: section.to_owned(),
                name: name.to_owned(),
            };
        }
        if self.0 == ACTIVE_SYSTEM {
            return KeyKind::ActiveSystem;
        }
        if let Some(n) = self.number() {
            return KeyKind::Dollar(n);
        }
        // invariant: a key is built only by `FromStr` or the constructors, so a text that is
        // neither of the above is a point name.
        self.0
            .parse::<crate::points::PointKey>()
            .map_or(KeyKind::ActiveSystem, KeyKind::Point)
    }

    /// Whether this is a point lock key (a stored position or the active system), not a setting.
    #[must_use]
    pub fn is_point(&self) -> bool {
        matches!(self.kind(), KeyKind::Point(_) | KeyKind::ActiveSystem)
    }

    /// The number of a `$<n>` key.
    #[must_use]
    pub fn number(&self) -> Option<u16> {
        self.0.strip_prefix('$')?.parse().ok()
    }

    /// The key as text, `$110`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for SettingKey {
    type Err = SettingError;

    fn from_str(text: &str) -> Result<Self, SettingError> {
        let name = text.trim();
        if let Some(rest) = name.strip_prefix(INI_PREFIX) {
            return match rest.split_once('.') {
                Some((section, key)) if is_ini_word(section) && is_ini_word(key) => {
                    Ok(Self::of_ini(section, key))
                }
                _ => Err(SettingError::Key(text.to_owned())),
            };
        }
        if let Some(rest) = name.strip_prefix(SMOOTHIE_PREFIX) {
            return if is_smoothie_key(rest) {
                Ok(Self::of_smoothie(rest))
            } else {
                Err(SettingError::Key(text.to_owned()))
            };
        }
        if let Some(rest) = name.strip_prefix(DUET_PREFIX) {
            return match rest.rsplit_once('.') {
                Some((code, letter))
                    if is_duet_code(code)
                        && letter.len() == 1
                        && letter.bytes().all(|b| b.is_ascii_uppercase()) =>
                {
                    Ok(Self::of_duet(code, letter.chars().next().unwrap_or('X')))
                }
                _ => Err(SettingError::Key(text.to_owned())),
            };
        }
        if name == ACTIVE_SYSTEM {
            return Ok(Self::active_system());
        }
        if let Ok(point) = name.parse::<crate::points::PointKey>() {
            return Ok(Self::of_point(point));
        }
        let digits = text.trim().strip_prefix('$').unwrap_or_else(|| text.trim());
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(SettingError::Key(text.to_owned()));
        }
        digits
            .parse::<u16>()
            .map(Self::of)
            .map_err(|_| SettingError::Key(text.to_owned()))
    }
}

impl TryFrom<String> for SettingKey {
    type Error = SettingError;

    fn try_from(text: String) -> Result<Self, SettingError> {
        text.parse()
    }
}

impl From<SettingKey> for String {
    fn from(key: SettingKey) -> Self {
        key.0
    }
}

impl fmt::Display for SettingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Ord for SettingKey {
    /// By number: `$11` comes before `$100`.
    fn cmp(&self, other: &Self) -> Ordering {
        let rank = |k: &Self| k.number().map_or(u32::MAX, u32::from);
        rank(self)
            .cmp(&rank(other))
            .then_with(|| self.0.cmp(&other.0))
    }
}

impl PartialOrd for SettingKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
