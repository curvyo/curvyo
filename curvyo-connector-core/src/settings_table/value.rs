//! The read text and the written value of a setting row, the two value shapes of the table.

use super::{
    Deserialize, MAX_TEXT_BYTES, MAX_VALUE_BYTES, SETTING_TOLERANCE, Serialize, SettingError, fmt,
};

/// The controller's own text of a value, as read: printable, at most 255 bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SettingText(String);

impl SettingText {
    /// The text, or why it is not one.
    ///
    /// # Errors
    /// [`SettingError::Text`] for a control character or more than 255 bytes.
    pub fn new(text: &str) -> Result<Self, SettingError> {
        let text = text.trim();
        if text.len() > MAX_TEXT_BYTES || text.chars().any(char::is_control) {
            return Err(SettingError::Text);
        }
        Ok(Self(text.to_owned()))
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The text as a finite number, `None` for other text.
    #[must_use]
    pub fn number(&self) -> Option<f64> {
        self.0.parse::<f64>().ok().filter(|v| v.is_finite())
    }
}

impl TryFrom<String> for SettingText {
    type Error = SettingError;

    fn try_from(text: String) -> Result<Self, SettingError> {
        Self::new(&text)
    }
}

impl From<SettingText> for String {
    fn from(text: SettingText) -> Self {
        text.0
    }
}

impl fmt::Display for SettingText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether two read values are one value: numbers within [`SETTING_TOLERANCE`], other text exactly.
#[must_use]
pub fn same(a: &SettingText, b: &SettingText) -> bool {
    match (a.number(), b.number()) {
        (Some(x), Some(y)) => (x - y).abs() < SETTING_TOLERANCE,
        _ => a == b,
    }
}

/// The only value a write carries: `-?[0-9]+(\.[0-9]+)?`, at most 32 bytes, so no space, line
/// break, `$`, `=` or realtime byte can reach the controller.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct WriteValue(String);

impl WriteValue {
    /// The value of `text`.
    ///
    /// # Errors
    /// [`SettingError::Value`] for anything but a plain decimal number.
    pub fn new(text: &str) -> Result<Self, SettingError> {
        let bad = || SettingError::Value(text.chars().take(40).collect());
        let body = text.strip_prefix('-').unwrap_or(text);
        let (int, frac) = match body.split_once('.') {
            Some((i, f)) => (i, Some(f)),
            None => (body, None),
        };
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if text.len() > MAX_VALUE_BYTES || !digits(int) || frac.is_some_and(|f| !digits(f)) {
            return Err(bad());
        }
        Ok(Self(text.to_owned()))
    }

    /// The text that goes after `=`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The value as read text, for comparing with a read.
    #[must_use]
    pub fn as_text(&self) -> SettingText {
        SettingText(self.0.clone())
    }
}

impl TryFrom<String> for WriteValue {
    type Error = SettingError;

    fn try_from(text: String) -> Result<Self, SettingError> {
        Self::new(&text)
    }
}

impl From<WriteValue> for String {
    fn from(value: WriteValue) -> Self {
        value.0
    }
}
