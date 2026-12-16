//! The one-line summary of a picture's adjustments (`specs/cb8k-image-sharpen` criterion 32,
//! `ux-notes.md` §8.4), shown on its picture row, in the Style tab pointer and in their names.

use curvyo_laser_core::adjust::Preset;
use curvyo_laser_core::job::dither_short_name;
use curvyo_laser_core::settings::Dither;

/// Whose adjustments a clone's summary names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummaryOwner {
    /// An image: no prefix.
    Image,
    /// A clone that follows its original: "Original's · ".
    CloneFollowing,
    /// A clone with its own adjustments: "Own · ".
    CloneOwn,
}

/// What the summary is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SummaryFacts {
    /// The picture's Preset.
    pub preset: Preset,
    /// The dither it burns with.
    pub dither: Dither,
    /// Its manual steps, counted only under Expert.
    pub manual_steps: usize,
    /// Whose adjustments they are.
    pub owner: SummaryOwner,
    /// Remove background is on under Laser (auto).
    pub no_background: bool,
}

/// `"<Preset> · <dither>"`, Expert with `" · <n> steps"`, a clone's prefix, " · No background":
/// "Laser (auto) · Stucki", "Own · Expert · Floyd · 3 steps".
#[must_use]
pub fn picture_summary(facts: SummaryFacts) -> String {
    let prefix = match facts.owner {
        SummaryOwner::Image => "",
        SummaryOwner::CloneFollowing => "Original's \u{b7} ",
        SummaryOwner::CloneOwn => "Own \u{b7} ",
    };
    let mut text = format!(
        "{prefix}{} \u{b7} {}",
        facts.preset.cell(),
        dither_short_name(facts.dither)
    );
    match (facts.preset, facts.manual_steps) {
        (Preset::Expert, 0) => {}
        (Preset::Expert, 1) => text.push_str(" \u{b7} 1 step"),
        (Preset::Expert, n) => {
            text.push_str(" \u{b7} ");
            text.push_str(&n.to_string());
            text.push_str(" steps");
        }
        _ => {}
    }
    if facts.no_background && facts.preset == Preset::LaserAuto {
        text.push_str(" \u{b7} No background");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(preset: Preset, dither: Dither) -> SummaryFacts {
        SummaryFacts {
            preset,
            dither,
            manual_steps: 0,
            owner: SummaryOwner::Image,
            no_background: false,
        }
    }

    /// Criterion 32: the examples of `ux-notes.md` §8.4.
    #[test]
    fn c32_the_summary_names_preset_dither_steps_owner_and_background() {
        assert_eq!(
            picture_summary(facts(Preset::LaserAuto, Dither::Stucki)),
            "Laser (auto) \u{b7} Stucki"
        );
        assert_eq!(
            picture_summary(facts(Preset::Photo, Dither::Jarvis)),
            "Photo \u{b7} Jarvis"
        );
        let expert = SummaryFacts {
            manual_steps: 3,
            ..facts(Preset::Expert, Dither::FloydSteinberg)
        };
        assert_eq!(
            picture_summary(expert),
            "Expert \u{b7} Floyd \u{b7} 3 steps"
        );
        let own = SummaryFacts {
            owner: SummaryOwner::CloneOwn,
            ..facts(Preset::Photo, Dither::Jarvis)
        };
        assert_eq!(picture_summary(own), "Own \u{b7} Photo \u{b7} Jarvis");
        let following = SummaryFacts {
            owner: SummaryOwner::CloneFollowing,
            ..facts(Preset::Photo, Dither::Jarvis)
        };
        assert_eq!(
            picture_summary(following),
            "Original's \u{b7} Photo \u{b7} Jarvis"
        );
        let background = SummaryFacts {
            no_background: true,
            ..facts(Preset::LaserAuto, Dither::Stucki)
        };
        assert_eq!(
            picture_summary(background),
            "Laser (auto) \u{b7} Stucki \u{b7} No background"
        );
        let steps_under_photo = SummaryFacts {
            manual_steps: 2,
            no_background: true,
            ..facts(Preset::Photo, Dither::Grey)
        };
        assert_eq!(
            picture_summary(steps_under_photo),
            "Photo \u{b7} Grey",
            "steps count under Expert only, No background under Laser (auto) only"
        );
    }
}
