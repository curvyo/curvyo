//! One output change of a job as typed data, and the lines that write it (`specs/bkdk-canonical-machine-interface`
//! S2-C3, S2-C4, ADR 57jb).

use super::config::{HookId, PinNo};
use crate::laser::marker_line;

/// The six output words of a job, in grblHAL's spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputWord {
    /// `M62 P<n>`: digital output on, queued with motion.
    On,
    /// `M63 P<n>`: digital output off, queued with motion.
    Off,
    /// `M64 P<n>`: digital output on at once.
    OnNow,
    /// `M65 P<n>`: digital output off at once.
    OffNow,
    /// `M67 E<n> Q<level>`: analog output, queued with motion.
    Analog,
    /// `M68 E<n> Q<level>`: analog output at once.
    AnalogNow,
}

impl OutputWord {
    /// The word's letters and number: `M62` to `M68`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::On => "M62",
            Self::Off => "M63",
            Self::OnNow => "M64",
            Self::OffNow => "M65",
            Self::Analog => "M67",
            Self::AnalogNow => "M68",
        }
    }

    /// Whether the word sets an analog output (`E` and `Q`), else a digital one (`P`).
    #[must_use]
    pub const fn is_analog(self) -> bool {
        matches!(self, Self::Analog | Self::AnalogNow)
    }

    /// The value in percent a hook gets for the word: 0 for off, 100 for on; an analog word
    /// carries its own level.
    #[must_use]
    pub const fn digital_value(self) -> u8 {
        match self {
            Self::On | Self::OnNow => 100,
            _ => 0,
        }
    }
}

/// One output change: on a pin of the controller, or on a connector hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Switch {
    /// The word written with the pin's own number (`M64 P3`, `M67 E1 Q50`).
    Pin {
        /// The word.
        word: OutputWord,
        /// The controller's pin number.
        pin: PinNo,
        /// `Q` in percent of an analog word; `None` for a digital one.
        level: Option<u8>,
    },
    /// `G4 P0` and the marker line; the connector runs the hook after the dwell's `ok`.
    Hook {
        /// The add-on.
        id: HookId,
        /// The value in percent.
        value: u8,
    },
}

impl Switch {
    /// The lines that write the change, the same on every dialect.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        match self {
            Self::Pin { word, pin, level } => {
                let code = word.code();
                let n = pin.get();
                match (word.is_analog(), level) {
                    // invariant: the parser needs a `Q` on an analog word, so `level` is `Some`
                    (true, level) => vec![format!("{code} E{n} Q{}", level.unwrap_or(0))],
                    (false, _) => vec![format!("{code} P{n}")],
                }
            }
            Self::Hook { id, value } => {
                vec!["G4 P0".to_owned(), marker_line(id.as_str(), *value)]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(word: OutputWord, n: u32, level: Option<u8>) -> Switch {
        Switch::Pin {
            word,
            pin: PinNo::new(n).unwrap(),
            level,
        }
    }

    #[test]
    fn a_pin_word_is_written_with_the_pins_own_number() {
        let words = [
            (OutputWord::On, "M62 P3"),
            (OutputWord::Off, "M63 P3"),
            (OutputWord::OnNow, "M64 P3"),
            (OutputWord::OffNow, "M65 P3"),
        ];
        for (word, line) in words {
            assert_eq!(pin(word, 3, None).lines(), [line]);
        }
        assert_eq!(pin(OutputWord::Analog, 1, Some(50)).lines(), ["M67 E1 Q50"]);
        assert_eq!(
            pin(OutputWord::AnalogNow, 0, Some(0)).lines(),
            ["M68 E0 Q0"]
        );
    }

    #[test]
    fn a_hook_is_a_dwell_and_a_marker() {
        let hook = Switch::Hook {
            id: HookId::new("relay").unwrap(),
            value: 100,
        };
        assert_eq!(hook.lines(), ["G4 P0", "(curvyo addon relay 100)"]);
    }

    #[test]
    fn the_digital_words_carry_0_or_100() {
        assert_eq!(OutputWord::On.digital_value(), 100);
        assert_eq!(OutputWord::OnNow.digital_value(), 100);
        assert_eq!(OutputWord::Off.digital_value(), 0);
        assert_eq!(OutputWord::OffNow.digital_value(), 0);
    }
}
