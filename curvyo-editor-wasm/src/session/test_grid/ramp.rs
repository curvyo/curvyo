//! The power ramp's seams in the session: Place a ramp arms the Test grid tool with Rows None
//! and Columns Power, and the Power step reads the newest placed ramp of a profile
//! (`specs/3q0n` S12-C1, C2, UX 16.1, 16.3).

use curvyo_laser_core::grids::{RampRequest, Side, TestRecipe, ramp_recipe};
use curvyo_laser_core::settings::SetKind;
use curvyo_laser_core::{FeedRate, grouped};

use super::super::{Session, Tool};

/// The highest power a ramp square may have, in percent of the profile's maximum. A head has a
/// feed limit but no power limit (`qg91`), so the profile's maximum is the only one today.
pub(in crate::session) const RAMP_LIMIT_PCT: f64 = 100.0;

/// The first power, last power and squares of a ramp the tool places (UX 16.3, Proposal).
const FIRST_PCT: f64 = 5.0;
const LAST_PCT: f64 = 50.0;
const SQUARES: u8 = 10;
/// The speed of a new ramp's squares, at most the machine's maximum feed.
const SPEED: u32 = 3_000;

/// A ramp placed on a page of a profile: its test id and its recipe.
pub(in crate::session) struct PlacedRamp {
    pub(in crate::session) id: String,
    pub(in crate::session) recipe: TestRecipe,
}

impl Session {
    /// Why the tool cannot place a ramp for profile `id` now, `None` when it can.
    pub(in crate::session) fn ramp_place_cause(&self, id: &str) -> Option<String> {
        if !self.test_grid_tool_available() {
            return Some("Not a laser page".to_owned());
        }
        (self.active_profile_id().as_deref() != Some(id))
            .then(|| "The page uses another machine".to_owned())
    }

    /// Place a ramp (UX 16.3): the Test grid tool becomes the current tool on the active page
    /// with Rows None, Columns Power, 5 to 50 % over 10 squares; no grid is selected, so the
    /// bar is the tool's. The refusal, empty when armed.
    pub fn machine_place_ramp(&mut self, id: &str) -> String {
        if let Some(cause) = self.ramp_place_cause(id) {
            return cause;
        }
        let defaults = self.recipe_defaults(None, SetKind::Cut);
        let max = self.active_max_feed();
        let speed = FeedRate::new(u64::from(max.get().min(SPEED))).unwrap_or(max);
        let request = RampRequest {
            first_pct: FIRST_PCT,
            last_pct: LAST_PCT,
            count: SQUARES,
            speed,
            limit_pct: RAMP_LIMIT_PCT,
        };
        match ramp_recipe(&request, &defaults) {
            Ok(ramp) => {
                self.remember_test_grid(&ramp.recipe);
                self.test_grid.invalid = None;
                self.test_grid.notice = None;
                self.selection.clear();
                self.set_tool(Tool::TestGrid);
                String::new()
            }
            Err(e) => e.to_string(),
        }
    }

    /// The newest ramp placed on a page of profile `id`: the last in document order.
    pub(in crate::session) fn placed_ramp(&self, id: &str) -> Option<PlacedRamp> {
        self.placed_test_grids()
            .into_iter()
            .filter(|grid| grid.profile.as_deref() == Some(id))
            .filter_map(|grid| self.grid_object(grid.group))
            .filter(|grid| grid.recipe.test.is_ramp())
            .last()
            .map(|grid| PlacedRamp {
                id: grid.recipe.id.to_string(),
                recipe: grid.recipe.test,
            })
    }

    /// Whether a ramp lies on the active page: its job is a power ramp (S12-C7).
    #[must_use]
    pub fn active_page_holds_ramp(&self) -> bool {
        self.placed_test_grids().into_iter().any(|grid| {
            grid.page_id == self.active_page().id
                && self
                    .grid_object(grid.group)
                    .is_some_and(|g| g.recipe.test.is_ramp())
        })
    }
}

/// The ramp line of the Power step: "Ramp T7K2 · 10 squares, 5 to 50 % at 3,000 mm/min", or
/// "No ramp placed yet." (UX 16.3).
pub(in crate::session) fn ramp_line(ramp: Option<&PlacedRamp>) -> String {
    let Some(ramp) = ramp else {
        return "No ramp placed yet.".to_owned();
    };
    let columns = ramp.recipe.axis(Side::Columns);
    let (first, last) = (columns.min().number(), columns.max().number());
    // invariant: a speed is a whole number of mm/min below a million.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let speed = ramp.recipe.axis(Side::Rows).min().number().round() as u64;
    format!(
        "Ramp {} · {} squares, {first} to {last} % at {} mm/min",
        ramp.id,
        columns.count(),
        grouped(speed)
    )
}

/// The powers of the ramp's squares in percent, for the two picks.
pub(in crate::session) fn ramp_squares(ramp: &PlacedRamp) -> Vec<f64> {
    let columns = ramp.recipe.axis(Side::Columns);
    (0..columns.count())
        .map(|i| columns.value(i).number())
        .collect()
}
