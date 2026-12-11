//! The safety checklist of a machine family and the rule that decides whether it shows
//! (`specs/bjx3-safety-notices`, `adrs.md` S1).

use crate::record_kind::Family;

/// One line of a checklist: a hazard word and the imperatives that follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hazard {
    /// The hazard word without its period, shown in bold ("Beam").
    pub word: &'static str,
    /// One or two short imperatives ("Never look into the beam or its reflections.").
    pub text: &'static str,
}

impl Hazard {
    /// The whole line as plain text: the word, its period, a space and the imperatives.
    #[must_use]
    pub fn line(&self) -> String {
        format!("{}. {}", self.word, self.text)
    }
}

/// The checklist of one family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notice {
    /// The heading ("Laser safety").
    pub heading: &'static str,
    /// Raised whenever a word of the text changes; a tick is valid for one version only.
    pub version: u32,
    /// The hazard lines, at most 8 (the shape test holds them to it).
    pub hazards: &'static [Hazard],
    /// The fixed lines below the divider: the emergency stop and the responsibility line.
    pub closing: &'static [&'static str],
}

const CLOSING: &[&str] = &[
    "The Stop in the app does not replace the emergency stop on the machine.",
    "You operate the machine at your own responsibility. These notices are a reminder, not a \
     complete safety instruction; follow the manufacturer's manual and the rules that apply to you.",
];

const LASER: Notice = Notice {
    heading: "Laser safety",
    version: 1,
    hazards: &[
        Hazard {
            word: "Beam",
            text: "Never look into the beam or its reflections.",
        },
        Hazard {
            word: "Glasses",
            text: "Wear glasses rated for your laser, also when framing.",
        },
        Hazard {
            word: "Lid",
            text: "Keep covers and the lid closed while it runs.",
        },
        Hazard {
            word: "Fire",
            text: "Never leave it running. Stop at the first flame.",
        },
        Hazard {
            word: "Extinguisher",
            text: "Keep an extinguisher or fire blanket within reach.",
        },
        Hazard {
            word: "Fumes",
            text: "Run extraction for the whole job. Do not breathe the fumes.",
        },
        Hazard {
            word: "Materials",
            text: "Never cut PVC, vinyl or PTFE. If unsure, do not cut.",
        },
        Hazard {
            word: "Plastics",
            text: "ABS, PC, foam, CFRP only if approved for your machine.",
        },
    ],
    closing: CLOSING,
};

/// The checklist of `family`; `None` for a family without one (the cutter and embroidery, and
/// the CNC until its slice).
#[must_use]
pub fn notice(family: Family) -> Option<&'static Notice> {
    match family {
        Family::Laser => Some(&LASER),
        Family::Cutter | Family::Embroidery | Family::Cnc => None,
    }
}

/// Whether the checklist of `family` shows, given the version the maker ticked away (`None`:
/// never). A family without a checklist shows nothing; a tick for an older version does not hide
/// a newer text.
#[must_use]
pub fn shows(family: Family, ticked: Option<u32>) -> bool {
    notice(family).is_some_and(|notice| ticked != Some(notice.version))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verify::sha256_hex;

    /// The text of a notice as one string, the thing the pinned hash covers.
    fn text(notice: &Notice) -> String {
        let mut text = format!("{}\n", notice.heading);
        for hazard in notice.hazards {
            text.push_str(&hazard.line());
            text.push('\n');
        }
        text.push_str(&notice.closing.join("\n"));
        text
    }

    #[test]
    fn criterion_5_a_tick_for_the_current_version_hides_the_notice() {
        assert!(shows(Family::Laser, None));
        assert!(!shows(Family::Laser, Some(LASER.version)));
    }

    #[test]
    fn criterion_7_a_laser_tick_leaves_the_other_families_alone() {
        // The tick is per family: the rule never reads another family's value.
        assert!(!shows(Family::Cnc, None), "no text, nothing to show");
        assert!(shows(Family::Laser, None));
    }

    #[test]
    fn criterion_11_an_older_tick_does_not_hide_the_text() {
        assert!(shows(Family::Laser, Some(0)));
        assert!(shows(Family::Laser, Some(LASER.version + 1)));
    }

    /// Criterion 11: changing the words without raising the version fails here. When this fails,
    /// raise `version` and pin the new hash.
    #[test]
    fn criterion_11_the_words_and_the_version_change_together() {
        let laser = notice(Family::Laser).unwrap();
        assert_eq!(
            (laser.version, sha256_hex(text(laser).as_bytes()).as_str()),
            (
                1,
                "1e253fb8c8444bf88744faacd6f24c3065f4419e89e9973fe42f77deb6f1e9e5"
            ),
        );
    }

    /// The most hazard lines a checklist has.
    const MAX_HAZARDS: usize = 8;
    /// The most characters a hazard line has, its word included.
    const MAX_LINE_CHARS: usize = 70;

    #[test]
    fn criterion_9_the_laser_list_has_the_shape_of_a_checklist() {
        let laser = notice(Family::Laser).unwrap();
        assert_eq!(laser.hazards.len(), 8);
        assert!(laser.hazards.len() <= MAX_HAZARDS);
        for hazard in laser.hazards {
            let line = hazard.line();
            assert!(line.chars().count() <= MAX_LINE_CHARS, "{line}");
            assert!(line.is_ascii(), "{line}");
            assert!(
                hazard.word.chars().next().unwrap().is_ascii_uppercase(),
                "{line}"
            );
            assert!(
                !hazard.word.contains(' ') && !hazard.word.ends_with('.'),
                "{line}"
            );
            assert!(hazard.text.ends_with('.'), "{line}");
        }
        assert_eq!(laser.closing.len(), 2);
        assert!(laser.closing[0].starts_with("The Stop in the app"));
    }
}
