//! A head's spot size and the defaults it gives new hatching (`specs/qg91-machine-heads` adrs H12;
//! criteria 26 to 29): never guessed, read only when a new operation or grid is made.

use crate::machine_profile_heads::{Head, HeadError};
use crate::material::Interval;

/// A head's spot size in whole hundredths of a millimetre, 0.01 to 2.00 mm: the step and range of
/// [`Interval`], so a spot is always a valid interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpotSize(u16);

impl SpotSize {
    /// The smallest spot, 0.01 mm, in hundredths.
    pub const MIN_HUNDREDTHS: u16 = Interval::MIN_HUNDREDTHS;
    /// The largest spot, 2 mm, in hundredths.
    pub const MAX_HUNDREDTHS: u16 = Interval::MAX_HUNDREDTHS;

    /// The spot of `hundredths` hundredths of a millimetre, `None` outside 0.01 to 2 mm.
    #[must_use]
    pub fn from_hundredths(hundredths: u16) -> Option<Self> {
        (Self::MIN_HUNDREDTHS..=Self::MAX_HUNDREDTHS)
            .contains(&hundredths)
            .then_some(Self(hundredths))
    }

    /// A typed spot in mm rounded to 0.01 mm, `None` for a number that is not finite or lies
    /// outside the range once rounded.
    #[must_use]
    pub fn from_mm(mm: f64) -> Option<Self> {
        let hundredths = (mm * 100.0).round();
        if !hundredths.is_finite() || hundredths < 0.0 {
            return None;
        }
        if hundredths > f64::from(Self::MAX_HUNDREDTHS) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0 to 200
        Self::from_hundredths(hundredths as u16)
    }

    /// A stored spot: a number that already is a whole number of hundredths.
    pub(crate) fn from_stored(mm: f64) -> Option<Self> {
        Self::from_hundredths(u16::try_from(crate::steps::exact_steps(mm, 100.0)?).ok()?)
    }

    /// The spot in hundredths of a millimetre.
    #[must_use]
    pub const fn hundredths(self) -> u16 {
        self.0
    }

    /// The spot in mm.
    #[must_use]
    pub fn mm(self) -> f64 {
        f64::from(self.0) / 100.0
    }

    /// The spot as a line interval: the same hundredths (criterion 27).
    #[must_use]
    pub fn interval(self) -> Interval {
        // invariant: the spot's range is the interval's, so the default never stands in
        Interval::from_hundredths(i64::from(self.0)).unwrap_or(Interval::DEFAULT)
    }
}

impl Head {
    /// The Spot size field: `None` (an empty field) stores "none", never guessed (criterion 26).
    ///
    /// # Errors
    /// [`HeadError::Spot`]; the head is unchanged.
    pub fn set_spot(&mut self, typed: Option<f64>) -> Result<(), HeadError> {
        self.spot = typed
            .map(|mm| SpotSize::from_mm(mm).ok_or(HeadError::Spot))
            .transpose()?;
        Ok(())
    }
}

/// The interval a new Engrave, Engrave + Outline or Image operation starts with (criterion 27):
/// the material set's when it has one, else the active head's spot, else `None` (today's
/// default).
#[must_use]
pub fn new_interval(set: Option<Interval>, spot: Option<SpotSize>) -> Option<Interval> {
    set.or_else(|| spot.map(SpotSize::interval))
}

/// The Min and Max in hundredths of a millimetre a new Test grid's Interval axis takes from the
/// active head's spot (criterion 29): spot / 2 rounded half up and 2 x spot, both inside 0.01 to
/// 2 mm.
#[must_use]
pub fn grid_interval_range(spot: SpotSize) -> (u32, u32) {
    let clamp = |h: u32| {
        h.clamp(
            u32::from(SpotSize::MIN_HUNDREDTHS),
            u32::from(SpotSize::MAX_HUNDREDTHS),
        )
    };
    let s = u32::from(spot.hundredths());
    (clamp(s.div_ceil(2)), clamp(s * 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(h: u16) -> SpotSize {
        SpotSize::from_hundredths(h).unwrap()
    }

    /// Criterion 26: 0.01 to 2 mm, two decimals, empty is none.
    #[test]
    fn a_spot_is_a_hundredth_to_two_millimetres_and_empty_is_none() {
        let mut head = Head {
            id: crate::record_envelope::new_record_id([1; 16]),
            name: "Laser 10 W".to_owned(),
            optical_power: None,
            max_feed: None,
            spot: None,
        };
        for (typed, hundredths) in [(0.01, 1), (0.08, 8), (0.084, 8), (2.0, 200)] {
            assert_eq!(head.set_spot(Some(typed)), Ok(()), "{typed}");
            assert_eq!(head.spot.map(SpotSize::hundredths), Some(hundredths));
        }
        for bad in [0.0, 0.004, 2.01, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(head.set_spot(Some(bad)), Err(HeadError::Spot), "{bad}");
        }
        assert_eq!(head.spot, Some(spot(200)), "a refusal changes nothing");
        assert_eq!(HeadError::Spot.to_string(), "Spot size is 0.01 to 2 mm.");
        assert_eq!(head.set_spot(None), Ok(()));
        assert_eq!(head.spot, None);
        assert_eq!(SpotSize::from_stored(0.08), Some(spot(8)));
        assert_eq!(SpotSize::from_stored(0.085), None, "not a whole hundredth");
    }

    /// Criterion 27: the set's interval wins, else the spot, else none.
    #[test]
    fn a_new_operation_takes_the_sets_interval_else_the_spot() {
        let set = Interval::from_hundredths(25);
        assert_eq!(new_interval(set, Some(spot(8))), set);
        assert_eq!(
            new_interval(None, Some(spot(8))),
            Interval::from_hundredths(8)
        );
        assert_eq!(new_interval(None, None), None);
    }

    /// Criterion 29: s / 2 half up to 2 s, inside the interval's range.
    #[test]
    fn the_grid_range_is_half_to_twice_the_spot_clamped() {
        assert_eq!(grid_interval_range(spot(8)), (4, 16));
        assert_eq!(grid_interval_range(spot(15)), (8, 30));
        assert_eq!(grid_interval_range(spot(1)), (1, 2));
        assert_eq!(grid_interval_range(spot(150)), (75, 200));
    }
}
