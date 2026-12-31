//! The answer to a call the hub refuses.

use curvyo_connector_core::Message;

/// A refused owner or setup call: the code and the sentence of its `Error`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The code.
    pub code: curvyo_connector_core::ErrorCode,
    /// The sentence.
    pub text: String,
}

impl Refused {
    /// The refusal in the access table's fixed words.
    #[must_use]
    pub fn fixed(code: curvyo_connector_core::ErrorCode) -> Self {
        match curvyo_connector_core::refusal(code) {
            Message::Error { code, message } => Self {
                code,
                text: message,
            },
            _ => Self {
                code,
                text: String::new(),
            },
        }
    }

    /// The `Error` message.
    #[must_use]
    pub fn message(self) -> Message {
        Message::Error {
            code: self.code,
            message: self.text,
        }
    }
}
