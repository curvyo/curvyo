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

const CNC: Notice = Notice {
    heading: "CNC safety",
    version: 1,
    hazards: &[
        Hazard {
            word: "Spindle",
            text: "Never reach in while it turns.",
        },
        Hazard {
            word: "Tools",
            text: "Change tools only at standstill, with the drive secured.",
        },
        Hazard {
            word: "Clothing",
            text: "No gloves, loose sleeves or jewellery. Tie back long hair.",
        },
        Hazard {
            word: "Clamping",
            text: "Clamp work and tool firmly. Check zero, travel and feeds.",
        },
        Hazard {
            word: "Protection",
            text: "Safety glasses, hearing protection, cover closed.",
        },
        Hazard {
            word: "Dust",
            text: "Run extraction. Do not breathe the dust.",
        },
        Hazard {
            word: "Fire",
            text: "Never leave it running. Keep dust cleaned away.",
        },
        Hazard {
            word: "Materials",
            text: "Mill only what machine and tool are approved for.",
        },
    ],
    closing: CLOSING,
};

const PLOTTER: Notice = Notice {
    heading: "Plotter safety",
    version: 1,
    hazards: &[
        Hazard {
            word: "Blade",
            text: "Sharp. Never touch the blade or pen holder while it runs.",
        },
        Hazard {
            word: "Carriage",
            text: "Keep hands, hair and sleeves clear of the moving carriage.",
        },
        // The wording of `ux-notes.md` SUX15: "it" in the spec's draft named the material and the
        // machine on one line.
        Hazard {
            word: "Fixing",
            text: "Fix the material flat. Never pull or hold it while it runs.",
        },
        Hazard {
            word: "Tools",
            text: "Change blade, pen or tool only when the machine is idle.",
        },
        Hazard {
            word: "Supervision",
            text: "Never leave it running. Stop if material jams or lifts.",
        },
        Hazard {
            word: "Materials",
            text: "Cut only what machine and blade are approved for.",
        },
    ],
    closing: CLOSING,
};

/// The families with a checklist in the order the Machines tab lists them: fixed, not active-first
/// (`adrs.md` S8). A family has a notice exactly when it is here (the enumeration test).
pub const NOTICE_ORDER: [Family; 3] = [Family::Laser, Family::Cnc, Family::Cutter];

/// The checklist of `family`; `None` for a family without one (embroidery has no start press in
/// the app, Frage 9qv9).
#[must_use]
pub fn notice(family: Family) -> Option<&'static Notice> {
    match family {
        Family::Laser => Some(&LASER),
        Family::Cnc => Some(&CNC),
        Family::Cutter => Some(&PLOTTER),
        Family::Embroidery => None,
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
    fn criteria_7_27_34_a_tick_belongs_to_its_family_only() {
        // The tick is per family: the rule reads only its own family's value, in every direction.
        for ticked in NOTICE_ORDER {
            let version = notice(ticked).unwrap().version;
            for other in NOTICE_ORDER {
                let tick = (other == ticked).then_some(version);
                assert_eq!(shows(other, tick), other != ticked, "{ticked:?} {other:?}");
            }
        }
        assert!(!shows(Family::Embroidery, None), "no text, nothing to show");
    }

    #[test]
    fn criterion_11_an_older_tick_does_not_hide_the_text() {
        assert!(shows(Family::Laser, Some(0)));
        assert!(shows(Family::Laser, Some(LASER.version + 1)));
    }

    /// Criteria 11, 25, 32: changing the words without raising the version fails here. When this
    /// fails, raise `version` and pin the new hash.
    const PINS: [(Family, u32, &str); 3] = [
        (
            Family::Laser,
            1,
            "1e253fb8c8444bf88744faacd6f24c3065f4419e89e9973fe42f77deb6f1e9e5",
        ),
        (
            Family::Cnc,
            1,
            "cc9c82fba61196ddc51478bd312395d22369a35f3ebc116a2a0af5a95c064197",
        ),
        (
            Family::Cutter,
            1,
            "7881fc66b161b015c6d4f25d9190ecb673e7097b236b25c1b89d5bbe28bbd59c",
        ),
    ];

    #[test]
    fn criteria_11_25_32_the_words_and_the_version_change_together() {
        for (family, version, hash) in PINS {
            let notice = notice(family).unwrap();
            assert_eq!(
                (notice.version, sha256_hex(text(notice).as_bytes()).as_str()),
                (version, hash),
                "{family:?}"
            );
        }
    }

    /// The most hazard lines a checklist has.
    const MAX_HAZARDS: usize = 8;
    /// The most characters a hazard line has, its word included.
    const MAX_LINE_CHARS: usize = 70;

    #[test]
    fn criteria_9_25_32_37_every_text_has_the_shape_of_a_checklist() {
        // The enumeration: a family has a text exactly when it is listed, with its pin.
        for family in Family::ALL {
            assert_eq!(
                notice(family).is_some(),
                NOTICE_ORDER.contains(&family),
                "{family:?}"
            );
            assert_eq!(
                PINS.iter().any(|(pinned, ..)| *pinned == family),
                NOTICE_ORDER.contains(&family),
                "{family:?} needs its pin"
            );
        }
        assert_eq!(
            NOTICE_ORDER,
            [Family::Laser, Family::Cnc, Family::Cutter],
            "the Machines tab order"
        );
        let counts = [(Family::Laser, 8), (Family::Cnc, 8), (Family::Cutter, 6)];
        for (family, lines) in counts {
            let notice = notice(family).unwrap();
            assert!(notice.version > 0);
            assert_eq!(notice.hazards.len(), lines, "{family:?}");
            assert!(notice.hazards.len() <= MAX_HAZARDS);
            for hazard in notice.hazards {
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
            assert_eq!(notice.closing, CLOSING, "{family:?}");
            assert_eq!(notice.closing.len(), 2);
            assert!(notice.closing[0].starts_with("The Stop in the app"));
        }
        assert_eq!(notice(Family::Cnc).unwrap().heading, "CNC safety");
        assert_eq!(notice(Family::Cutter).unwrap().heading, "Plotter safety");
    }
}
