//! The power ramp: a test grid of one row whose columns run the power at a fixed speed
//! (`specs/3q0n` S12-C1, C2, ADR p4a3 decision 9). It is the recipe of the existing test grid, so
//! squares, labels, tests kept by id and the material are the grid's own; no second test system.

use crate::machine_profile::FeedRate;
use crate::material::PowerPercent;
use crate::test_param::Param;
use crate::test_recipe::{
    Axis, MAX_COUNT, RecipeDefaults, RecipeField, Side, TestRecipe, typed_number, typed_steps,
    typed_whole,
};

/// The fewest squares of a ramp.
pub const MIN_RAMP: u8 = 3;
/// The most squares of a ramp.
pub const MAX_RAMP: u8 = 20;

/// What the maker asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RampRequest {
    /// The first square's power in percent of the profile's maximum.
    pub first_pct: f64,
    /// The last square's power in percent.
    pub last_pct: f64,
    /// The number of squares, 3 to 20.
    pub count: u8,
    /// The speed of every square.
    pub speed: FeedRate,
    /// The highest power a square may have in percent of the profile's maximum: 100, or the
    /// head's limit (`qg91`) when it is lower.
    pub limit_pct: f64,
}

/// Why no ramp is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RampError {
    /// The count is outside 3 to 20.
    #[error("Between 3 and 20")]
    Count,
    /// A power is not a finite number or is below 1 %.
    #[error("Power is 1 to 100 %.")]
    Power,
    /// The first power is above the last.
    #[error("The first power is above the last.")]
    FirstAboveLast,
}

/// The ramp: its recipe and the clamp it made.
#[derive(Debug, Clone, PartialEq)]
pub struct Ramp {
    /// The recipe of the one-row grid.
    pub recipe: TestRecipe,
    /// The sentence of a power that was clamped to the limit, for the field.
    pub clamped: Option<String>,
}

/// The tenths of a percent of `pct`, `None` when it is not a finite number of at least 1 %.
fn tenths(pct: f64) -> Option<u32> {
    let t = (pct * 10.0).round();
    // invariant: finite and at most 1,000 tenths after the clamp, so the cast is exact.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    (pct.is_finite() && t >= f64::from(PowerPercent::MIN_TENTHS)).then(|| t.min(1.0e6) as u32)
}

/// The ramp of `request` over `defaults`: no square above the limit, the first never above the
/// last typed step, a power above the limit clamped with its reason.
///
/// # Errors
/// [`RampError`] for a count outside 3 to 20, a power below 1 % or not a number, and a first
/// power above the last.
pub fn ramp_recipe(request: &RampRequest, defaults: &RecipeDefaults) -> Result<Ramp, RampError> {
    if !(MIN_RAMP..=MAX_RAMP).contains(&request.count) {
        return Err(RampError::Count);
    }
    let (first, last) = (
        tenths(request.first_pct).ok_or(RampError::Power)?,
        tenths(request.last_pct).ok_or(RampError::Power)?,
    );
    let mut recipe = TestRecipe::new(defaults);
    recipe.columns = Axis {
        param: Param::Power,
        min: first,
        max: last,
        count: request.count,
    };
    recipe.rows = Axis {
        param: Param::Speed,
        min: request.speed.get(),
        max: request.speed.get(),
        count: 1,
    };
    recipe.fill_fixed(defaults);
    clamp_ramp(&recipe, request.limit_pct)
}

/// `recipe`, a ramp, with its first and last power held to `limit_pct` of the profile's maximum:
/// a last power above it is clamped with the reason, the first never above the last.
///
/// # Errors
/// [`RampError::FirstAboveLast`] when the first power is above the last as typed.
pub fn clamp_ramp(recipe: &TestRecipe, limit_pct: f64) -> Result<Ramp, RampError> {
    let (first, last) = (recipe.columns.min, recipe.columns.max);
    if first > last {
        return Err(RampError::FirstAboveLast);
    }
    let limit_pct = if limit_pct.is_finite() {
        limit_pct.clamp(0.1, 100.0)
    } else {
        100.0
    };
    // invariant: between 1 and 1,000 after the clamp.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let limit = (limit_pct * 10.0).floor() as u32;
    let limit = limit.max(u32::from(PowerPercent::MIN_TENTHS));
    let clamped = (last > limit).then(|| {
        let shown = f64::from(limit) / 10.0;
        if limit >= 1000 {
            "Last power clamped to 100 %, the profile's maximum.".to_owned()
        } else {
            format!("Last power clamped to {shown} %, the head's limit.")
        }
    });
    let mut recipe = recipe.clone();
    recipe.columns.min = first.min(limit);
    recipe.columns.max = last.min(limit);
    Ok(Ramp { recipe, clamped })
}

/// The first power of a new ramp in tenths of a percent (5 %).
const NEW_FIRST: u32 = 50;
/// The last power of a new ramp (50 %).
const NEW_LAST: u32 = 500;
/// The squares of a new ramp.
const NEW_COUNT: u8 = 10;

impl TestRecipe {
    /// The recipe as a ramp, the Rows "None" choice (UX 16.1): one row at a fixed speed, the
    /// columns Power. Columns that already run Power keep their range; others start at 5 to 50 %
    /// over 10 squares. A ramp stays as it is.
    #[must_use]
    pub fn with_ramp(&self, defaults: &RecipeDefaults) -> Self {
        if self.is_ramp() {
            return self.clone();
        }
        let speed = match (self.rows.param, self.fixed.get(&Param::Speed)) {
            (Param::Speed, _) => self.rows.min,
            (_, Some(fixed)) => *fixed,
            _ => Param::Speed.fixed_default(defaults.max_feed, defaults.set.as_ref()),
        };
        let mut next = self.clone();
        if self.columns.param == Param::Power {
            next.columns.count = self.columns.count.clamp(MIN_RAMP, MAX_RAMP);
        } else {
            next.columns = Axis {
                param: Param::Power,
                min: NEW_FIRST,
                max: NEW_LAST,
                count: NEW_COUNT,
            };
        }
        next.rows = Axis {
            param: Param::Speed,
            min: speed,
            max: speed,
            count: 1,
        };
        next.fill_fixed(defaults);
        next
    }

    /// The recipe as a grid again: rows run Speed over their default range, at most 12 columns.
    #[must_use]
    pub fn without_ramp(&self, defaults: &RecipeDefaults) -> Self {
        if !self.is_ramp() {
            return self.clone();
        }
        let mut next = self.clone();
        next.columns.count = next.columns.count.min(MAX_COUNT);
        next.rows = Axis::defaulted(Param::Speed, next.columns.count.max(2), defaults);
        next.fill_fixed(defaults);
        next
    }

    /// A typed field of a ramp (UX 16.1): Count is 3 to 20, a power above the limit is clamped
    /// with its reason, the speed is the one fixed speed of the row.
    ///
    /// # Errors
    /// The cause of the field: a count outside 3 to 20, a power below 1 %, a first power above
    /// the last, a speed out of range, or a field a ramp does not have.
    pub fn with_ramp_field(
        &self,
        field: RecipeField,
        typed: &str,
        max_feed: FeedRate,
        limit_pct: f64,
    ) -> Result<Ramp, String> {
        let mut next = self.clone();
        match field {
            RecipeField::Count(Side::Columns) => {
                next.columns.count = u8::try_from(typed_whole(typed)?)
                    .ok()
                    .filter(|c| (MIN_RAMP..=MAX_RAMP).contains(c))
                    .ok_or_else(|| RampError::Count.to_string())?;
            }
            RecipeField::Min(Side::Columns) | RecipeField::Max(Side::Columns) => {
                let pct = typed_number(typed)?;
                let tenths = tenths(pct).ok_or_else(|| RampError::Power.to_string())?;
                if matches!(field, RecipeField::Min(_)) {
                    next.columns.min = tenths;
                } else {
                    next.columns.max = tenths;
                }
            }
            RecipeField::Fixed(Param::Speed) => {
                let steps = typed_steps(Param::Speed, typed, max_feed)?;
                next.rows.min = steps;
                next.rows.max = steps;
            }
            RecipeField::Count(Side::Rows)
            | RecipeField::Min(Side::Rows)
            | RecipeField::Max(Side::Rows) => {
                return Err("A ramp has one row.".to_owned());
            }
            other => next = self.with_field(other, typed, max_feed)?,
        }
        clamp_ramp(&next, limit_pct).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
#[path = "test_ramp_tests.rs"]
mod tests;
