//! The watts an operation's power was set for, measured against the active head
//! (`specs/qg91-machine-heads` adrs H10, H11; criteria 14, 15, 18, 19): integer arithmetic only.

use crate::machine_profile_heads::OpticalPower;
use crate::material::{PickKind, PowerPercent};
use crate::material_record::Material;
use crate::operation_kind::OperationKind;
use crate::operation_settings::{Role, StoredSettings};
use crate::operation_settings_rule::main_set;

/// The watts a power set now remembers (criterion 15): the material set's watts when the number
/// comes from a set that has them, else the active head's; nothing while the active head has no
/// watts (criterion 14 holds over 15).
#[must_use]
pub fn remembered(
    set_w: Option<OpticalPower>,
    head_w: Option<OpticalPower>,
) -> Option<OpticalPower> {
    head_w.map(|head| set_w.unwrap_or(head))
}

/// The watts of the set `pick` of `material` that an operation of kind `kind` on the laser
/// `profile_id` takes its numbers from: the main set's (an Engrave + Outline's Engrave set wins
/// over its outline's, adrs H10); `None` when the set has none.
#[must_use]
pub fn set_watts(
    material: &Material,
    profile_id: &str,
    kind: OperationKind,
    pick: PickKind,
) -> Option<OpticalPower> {
    material
        .pick_set(profile_id, main_set(kind), pick)?
        .set_for_w
}

/// The remembered and the head's watts when both exist and differ (criterion 18; whole tenths
/// compare exactly, no tolerance).
#[must_use]
pub fn mismatch(
    set_for: Option<OpticalPower>,
    head: Option<OpticalPower>,
) -> Option<(OpticalPower, OpticalPower)> {
    let (set_for, head) = (set_for?, head?);
    (set_for != head).then_some((set_for, head))
}

/// `tenths x from / to` rounded half up.
fn scaled_tenths(tenths: u16, from: OpticalPower, to: OpticalPower) -> u64 {
    let numerator = u64::from(tenths) * u64::from(from.tenths()) * 2 + u64::from(to.tenths());
    numerator / (u64::from(to.tenths()) * 2)
}

/// Power `power` set for `from` watts, converted to a head of `to` watts (criterion 19):
/// `power x from / to`, rounded to 0.1 % half up and clamped to 1 to 100 % (a result below 1 %
/// becomes the field's minimum, adrs H11 finding).
#[must_use]
pub fn scale_power(power: PowerPercent, from: OpticalPower, to: OpticalPower) -> PowerPercent {
    let tenths = scaled_tenths(power.tenths(), from, to).clamp(
        u64::from(PowerPercent::MIN_TENTHS),
        u64::from(PowerPercent::MAX_TENTHS),
    );
    // invariant: clamped to 10 to 1000 tenths, inside u16 and the type's range
    u16::try_from(tenths)
        .ok()
        .and_then(PowerPercent::from_tenths)
        .unwrap_or(power)
}

/// An Image operation's Grey mode lowest power in tenths of a percent, converted with its power
/// (adrs H11): the same formula, clamped to 0 to 100 % and never above the scaled power `power`.
#[must_use]
pub fn scale_lowest(
    lowest_tenths: u16,
    power: PowerPercent,
    from: OpticalPower,
    to: OpticalPower,
) -> u16 {
    let tenths = scaled_tenths(lowest_tenths, from, to).min(u64::from(power.tenths()));
    // invariant: at most the power's tenths, which fit u16
    u16::try_from(tenths).unwrap_or(power.tenths())
}

/// The settings `stored` of an operation of kind `kind` after Scale power from `from` to `to`
/// watts (criterion 19): every power the operation runs at is converted, its own numbers in
/// place, a linked operation's as typed powers over the link (the link stays, as a typed power
/// does); it then remembers `to`. Speed, passes and the interval stay.
#[must_use]
pub fn scale_settings(
    stored: &StoredSettings,
    kind: OperationKind,
    from: OpticalPower,
    to: OpticalPower,
) -> StoredSettings {
    let mut next = stored.clone();
    for role in [Role::Main, Role::Outline] {
        let Some(set) = stored.stored_set(kind, role) else {
            continue;
        };
        let running = stored.overrides.of(role).power.unwrap_or(set.power);
        let scaled = scale_power(running, from, to);
        if stored.material.is_some() {
            next.overrides.of_mut(role).power = Some(scaled);
        } else {
            match role {
                Role::Main => next.main.power = scaled,
                Role::Outline => {
                    if let Some(outline) = next.outline.as_mut() {
                        outline.power = scaled;
                    }
                }
            }
        }
    }
    next.set_for_w = Some(to);
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine_profile::FeedRate;
    use crate::material::{Passes, Settings};
    use crate::operation_settings::MaterialLink;

    fn w(tenths: u32) -> OpticalPower {
        OpticalPower::from_tenths(tenths).unwrap()
    }

    fn pct(tenths: u16) -> PowerPercent {
        PowerPercent::from_tenths(tenths).unwrap()
    }

    fn set(power: u16) -> Settings {
        Settings {
            power: pct(power),
            speed: FeedRate::new(3000).unwrap(),
            passes: Passes::ONE,
        }
    }

    /// Criteria 14, 15: the set's watts, else the head's, nothing without head watts.
    #[test]
    fn a_number_remembers_the_sets_watts_else_the_heads_and_nothing_without_a_head() {
        assert_eq!(remembered(Some(w(100)), Some(w(400))), Some(w(100)));
        assert_eq!(remembered(None, Some(w(400))), Some(w(400)));
        assert_eq!(remembered(Some(w(100)), None), None);
        assert_eq!(remembered(None, None), None);
    }

    /// Criterion 18: tenths compare exactly; a side without watts is no mismatch.
    #[test]
    fn a_mismatch_needs_both_watts_and_different_tenths() {
        assert_eq!(mismatch(Some(w(100)), Some(w(400))), Some((w(100), w(400))));
        assert_eq!(mismatch(Some(w(400)), Some(w(400))), None);
        assert_eq!(mismatch(Some(w(401)), Some(w(400))), Some((w(401), w(400))));
        assert_eq!(mismatch(None, Some(w(400))), None);
        assert_eq!(mismatch(Some(w(100)), None), None);
    }

    /// Criterion 19's cases, half-up rounding and the clamp at 1 %.
    #[test]
    fn scale_power_converts_by_the_watts_and_clamps_to_one_to_a_hundred() {
        assert_eq!(scale_power(pct(100), w(100), w(400)), pct(25));
        assert_eq!(scale_power(pct(400), w(400), w(100)), pct(1000));
        assert_eq!(scale_power(pct(400), w(400), w(200)), pct(800));
        // 33.3 % x 10 / 30 = 11.1 %: 333 x 100 / 300 = 111
        assert_eq!(scale_power(pct(333), w(100), w(300)), pct(111));
        // 10.5 % x 10 / 20 = 5.25 % rounds half up to 5.3 %
        assert_eq!(scale_power(pct(105), w(100), w(200)), pct(53));
        assert_eq!(scale_power(pct(10), w(100), w(10_000)), pct(10));
    }

    #[test]
    fn the_lowest_power_scales_and_never_passes_the_scaled_power() {
        assert_eq!(scale_lowest(200, pct(25), w(100), w(400)), 25, "capped");
        assert_eq!(scale_lowest(80, pct(25), w(100), w(400)), 20);
        assert_eq!(scale_lowest(0, pct(25), w(100), w(400)), 0);
        assert_eq!(scale_lowest(600, pct(1000), w(400), w(100)), 1000);
    }

    #[test]
    fn scaling_own_numbers_changes_both_powers_and_remembers_the_head() {
        let mut stored =
            StoredSettings::own(OperationKind::EngraveOutline, set(400), Some(set(800)));
        stored.set_for_w = Some(w(400));
        let next = scale_settings(&stored, OperationKind::EngraveOutline, w(400), w(100));
        assert_eq!(next.main.power, pct(1000));
        assert_eq!(next.outline.unwrap().power, pct(1000));
        assert_eq!(next.main.speed, stored.main.speed, "speed stays");
        assert_eq!(next.set_for_w, Some(w(100)));
        assert!(next.material.is_none());
    }

    #[test]
    fn scaling_a_linked_operation_types_the_power_over_the_link() {
        let mut stored = StoredSettings::own(OperationKind::Cut, set(600), None);
        stored.material = Some(MaterialLink {
            id: "m".to_owned(),
            name: "Birch".to_owned(),
            outline_from: None,
            modified: 1,
            pick: crate::material::PickKind::Best,
        });
        stored.overrides.main.speed = FeedRate::new(900);
        let next = scale_settings(&stored, OperationKind::Cut, w(100), w(200));
        assert_eq!(
            next.main, stored.main,
            "the material's numbers stay as seen"
        );
        assert_eq!(next.overrides.main.power, Some(pct(300)));
        assert_eq!(next.overrides.main.speed, FeedRate::new(900));
        assert_eq!(next.overrides.outline.power, None, "a Cut has no outline");
        assert_eq!(next.material, stored.material);
        assert_eq!(next.set_for_w, Some(w(200)));
    }
}
