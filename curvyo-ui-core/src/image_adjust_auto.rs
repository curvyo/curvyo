//! The Laser (auto) start a picture is set to (`specs/cb8k-image-sharpen` criteria 48 to 50):
//! what a picture at default adjustments gets when it enters an Image operation, and what
//! Restore original writes.

use curvyo_document_core::{
    AdjustmentsWrite, DEFAULT_IMAGE_STRENGTH, EXPERT_PRESET, ImageAdjustments,
};
use curvyo_image_core::Analysis;
use curvyo_laser_core::adjust::{DitherSettings, Preset};

use crate::image_adjust_edit::{PICK_INTERVAL_UM, pick_preset_for};

/// Whether `adjustments` are **default adjustments** (criterion 50): Preset Expert or absent, no
/// stored dither, an empty stack (so no Crop and no stored AI result); Strength is not part of
/// it. A register that is stored but does not read is not default: it reads as Expert or empty,
/// but nothing may overwrite it (Proposal P27).
#[must_use]
pub fn is_default_adjustments(adjustments: &ImageAdjustments) -> bool {
    adjustments
        .preset
        .as_deref()
        .is_none_or(|p| p == EXPERT_PRESET)
        && adjustments.dither.is_none()
        && adjustments.steps.is_empty()
        && !adjustments.damage.preset
        && !adjustments.damage.stack
        && !adjustments.damage.dither
}

/// The Laser (auto) start (criteria 48, 49): Preset Laser (auto), Strength 50, an empty stack
/// and the dither of the detected kind written as by a pick from the Floyd-Steinberg defaults
/// (criterion 19). The kinds Laser (auto) resolves to have no mm field, so the Interval does not
/// matter (Proposal P23). Without an `analysis` (the bytes cannot be read) the dither is the
/// Floyd-Steinberg defaults (Proposal P25).
#[must_use]
pub fn laser_auto_start(analysis: Option<&Analysis>) -> AdjustmentsWrite {
    let pick = analysis.map(|a| {
        pick_preset_for(
            Preset::LaserAuto,
            a,
            DitherSettings::DEFAULT,
            PICK_INTERVAL_UM,
        )
    });
    AdjustmentsWrite {
        preset: Some(Preset::LaserAuto.key().to_owned()),
        strength: Some(DEFAULT_IMAGE_STRENGTH),
        steps: Some(Vec::new()),
        dither: Some(
            pick.and_then(|p| p.dither)
                .unwrap_or_else(|| DitherSettings::DEFAULT.stored()),
        ),
    }
}

/// Whether `adjustments` already are exactly the start `start` (Restore original greyed,
/// criterion 49): every register `start` names, nothing damaged.
#[must_use]
pub fn is_at_start(adjustments: &ImageAdjustments, start: &AdjustmentsWrite) -> bool {
    start.preset.as_ref() == adjustments.preset.as_ref()
        && start.strength == Some(adjustments.strength)
        && start.steps.as_ref() == Some(&adjustments.steps)
        && start.dither.as_ref() == adjustments.dither.as_ref()
        && adjustments.damage.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::AdjustDamage;
    use curvyo_image_core::GreyPlane;

    fn adjusted(edit: impl FnOnce(&mut ImageAdjustments)) -> ImageAdjustments {
        let mut a = ImageAdjustments::default();
        edit(&mut a);
        a
    }

    #[test]
    fn default_adjustments_are_expert_no_dither_no_steps_and_ignore_strength() {
        assert!(is_default_adjustments(&ImageAdjustments::default()));
        assert!(is_default_adjustments(&adjusted(|a| a.strength = 80)));
        assert!(is_default_adjustments(&adjusted(|a| {
            a.preset = Some(EXPERT_PRESET.to_owned());
        })));
        assert!(!is_default_adjustments(&adjusted(|a| {
            a.preset = Some("photo".to_owned());
        })));
        assert!(!is_default_adjustments(&adjusted(|a| {
            a.dither = Some(DitherSettings::DEFAULT.stored());
        })));
        for damage in [
            AdjustDamage {
                preset: true,
                ..AdjustDamage::default()
            },
            AdjustDamage {
                stack: true,
                ..AdjustDamage::default()
            },
            AdjustDamage {
                dither: true,
                ..AdjustDamage::default()
            },
        ] {
            assert!(!is_default_adjustments(&adjusted(|a| a.damage = damage)));
        }
    }

    #[test]
    fn the_start_is_laser_auto_strength_50_no_steps_and_the_kinds_dither() {
        let white = Analysis::of_plane(&GreyPlane::white(8, 8));
        let start = laser_auto_start(Some(&white));
        assert_eq!(start.preset.as_deref(), Some("laser_auto"));
        assert_eq!(start.strength, Some(50));
        assert_eq!(start.steps, Some(Vec::new()));
        let kind = Preset::LaserAuto.resolve(&white);
        let picked = crate::pick_preset(kind, DitherSettings::DEFAULT, PICK_INTERVAL_UM);
        assert_eq!(start.dither, picked.dither);
        let unread = laser_auto_start(None);
        assert_eq!(unread.dither, Some(DitherSettings::DEFAULT.stored()));
    }

    #[test]
    fn is_at_start_reads_every_register() {
        let start = laser_auto_start(None);
        let at = adjusted(|a| {
            a.preset.clone_from(&start.preset);
            a.dither.clone_from(&start.dither);
        });
        assert!(is_at_start(&at, &start));
        let mut off = at.clone();
        off.strength = 51;
        assert!(!is_at_start(&off, &start));
        let mut damaged = at;
        damaged.damage.strength = true;
        assert!(!is_at_start(&damaged, &start));
    }
}
