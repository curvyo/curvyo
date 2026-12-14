use serde_json::json;

use super::*;
use crate::test_param::ParamValue;
use crate::test_recipe::{Recipe, Side};

fn feed(n: u64) -> FeedRate {
    FeedRate::new(n).unwrap()
}

fn defaults() -> RecipeDefaults {
    RecipeDefaults {
        max_feed: feed(6000),
        set: None,
        spot: None,
    }
}

fn request() -> RampRequest {
    RampRequest {
        first_pct: 5.0,
        last_pct: 50.0,
        count: 10,
        speed: feed(3000),
        limit_pct: 100.0,
    }
}

fn texts(recipe: &TestRecipe) -> Vec<String> {
    let axis = recipe.axis(Side::Columns);
    (0..axis.count())
        .map(|i| axis.value(i).to_string())
        .collect()
}

#[test]
fn s12_c01_the_ramp_is_one_row_of_the_grid_with_a_fixed_speed() {
    let ramp = ramp_recipe(&request(), &defaults()).unwrap();
    let r = &ramp.recipe;
    assert!(r.is_ramp());
    assert_eq!(r.axis(Side::Columns).param(), Param::Power);
    assert_eq!(r.axis(Side::Rows).count(), 1);
    assert_eq!(r.axis(Side::Rows).min(), r.axis(Side::Rows).max());
    assert_eq!(r.cell_values(0, 0).settings.speed.get(), 3000);
    assert_eq!(r.cell_values(9, 0).settings.speed.get(), 3000);
    assert!(r.has_cell(9, 0) && !r.has_cell(0, 1));
    assert_eq!(
        texts(r),
        ["5", "10", "15", "20", "25", "30", "35", "40", "45", "50"]
    );
    assert_eq!(r.fixed_values(), [ParamValue::new(Param::Passes, 1)]);
    assert_eq!(ramp.clamped, None);
}

#[test]
fn s12_c01_three_to_twenty_squares_and_nothing_else() {
    for count in [2, 21, 0] {
        let req = RampRequest { count, ..request() };
        assert_eq!(ramp_recipe(&req, &defaults()), Err(RampError::Count));
    }
    for count in [3, 20] {
        let req = RampRequest { count, ..request() };
        let ramp = ramp_recipe(&req, &defaults()).unwrap();
        assert_eq!(ramp.recipe.axis(Side::Columns).count(), count);
    }
}

#[test]
fn s12_c01_the_ramp_round_trips_and_a_grid_of_two_rows_keeps_two_to_twelve() {
    let ramp = ramp_recipe(&request(), &defaults()).unwrap();
    let recipe = Recipe {
        id: crate::test_id::TestId::parse("K7Q2M").unwrap(),
        test: ramp.recipe,
        material: None,
    };
    let value = recipe.to_value();
    assert_eq!(value["rows"]["count"], 1);
    assert_eq!(value["columns"]["count"], 10);
    assert_eq!(Recipe::from_value(&value), Some(recipe));
    // Not a ramp: 13 columns on two rows, 1 column on a ramp's neighbour, 21 on a ramp.
    let mut grid = value.clone();
    grid["rows"] = json!({"param": "speed", "min": 600, "max": 6000, "count": 2});
    grid["columns"]["count"] = json!(13);
    assert_eq!(Recipe::from_value(&grid), None, "13 columns need a ramp");
    let mut many = value.clone();
    many["columns"]["count"] = json!(21);
    assert_eq!(Recipe::from_value(&many), None);
    let mut few = value;
    few["columns"]["count"] = json!(2);
    assert_eq!(Recipe::from_value(&few), None, "a ramp has 3 to 20");
}

#[test]
fn s12_c02_a_power_above_the_limit_is_clamped_with_its_reason() {
    let req = RampRequest {
        last_pct: 90.0,
        limit_pct: 80.0,
        ..request()
    };
    let ramp = ramp_recipe(&req, &defaults()).unwrap();
    let axis = ramp.recipe.axis(Side::Columns);
    assert_eq!(axis.max().to_string(), "80");
    assert_eq!(
        ramp.clamped.as_deref(),
        Some("Last power clamped to 80 %, the head's limit.")
    );
    let high = RampRequest {
        first_pct: 120.0,
        last_pct: 140.0,
        ..request()
    };
    let ramp = ramp_recipe(&high, &defaults()).unwrap();
    assert!(ramp.recipe.axis(Side::Columns).max().steps() <= 1000);
    assert!(ramp.recipe.axis(Side::Columns).min().steps() <= 1000);
    assert!(ramp.clamped.is_some());
}

#[test]
fn s12_c02_the_first_is_never_above_the_last_and_numbers_are_finite() {
    let req = RampRequest {
        first_pct: 60.0,
        last_pct: 20.0,
        ..request()
    };
    assert_eq!(
        ramp_recipe(&req, &defaults()),
        Err(RampError::FirstAboveLast)
    );
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -3.0, 0.05] {
        let first = RampRequest {
            first_pct: bad,
            ..request()
        };
        let last = RampRequest {
            last_pct: bad,
            ..request()
        };
        assert_eq!(
            ramp_recipe(&first, &defaults()),
            Err(RampError::Power),
            "{bad}"
        );
        assert_eq!(
            ramp_recipe(&last, &defaults()),
            Err(RampError::Power),
            "{bad}"
        );
    }
    let limit = RampRequest {
        limit_pct: f64::NAN,
        ..request()
    };
    assert!(ramp_recipe(&limit, &defaults()).is_ok());
}

fn grid() -> TestRecipe {
    TestRecipe::new(&defaults())
}

#[test]
fn s12_c01_rows_none_makes_a_ramp_and_any_other_pick_leaves_it() {
    let defaults = defaults();
    let ramp = grid().with_ramp(&defaults);
    assert!(ramp.is_ramp());
    assert_eq!(ramp.axis(Side::Columns).param(), Param::Power);
    assert_eq!(ramp.axis(Side::Rows).count(), 1);
    assert_eq!(ramp.with_ramp(&defaults), ramp, "a ramp stays as it is");
    let back = ramp.with_axis_param(Side::Rows, Param::Speed, &defaults);
    assert!(!back.is_ramp());
    assert_eq!(back.axis(Side::Rows).param(), Param::Speed);
    assert!(back.axis(Side::Rows).count() >= 2);
    let other = ramp.with_axis_param(Side::Columns, Param::Interval, &defaults);
    assert!(!other.is_ramp());
    assert_eq!(
        ramp.with_axis_param(Side::Columns, Param::Power, &defaults),
        ramp,
        "Power on the columns is the ramp"
    );
    // A grid with Speed on the columns becomes a ramp at 5 to 50 % over 10 squares.
    let sideways = grid().with_axis_param(Side::Columns, Param::Speed, &defaults);
    let made = sideways.with_ramp(&defaults);
    assert_eq!(made.axis(Side::Columns).param(), Param::Power);
    assert_eq!(made.axis(Side::Columns).count(), 10);
    assert_eq!(texts(&made)[0], "5");
}

#[test]
fn s12_c02_a_typed_power_above_the_limit_is_clamped_with_its_reason_and_first_above_last_is_refused()
 {
    let ramp = ramp_recipe(&request(), &defaults()).unwrap().recipe;
    let feed = feed(6000);
    let big = ramp
        .with_ramp_field(RecipeField::Max(Side::Columns), "120", feed, 100.0)
        .unwrap();
    assert_eq!(
        big.clamped.as_deref(),
        Some("Last power clamped to 100 %, the profile's maximum.")
    );
    assert_eq!(texts(&big.recipe).last().unwrap(), "100");
    let limited = ramp
        .with_ramp_field(RecipeField::Max(Side::Columns), "90", feed, 80.0)
        .unwrap();
    assert_eq!(
        limited.clamped.as_deref(),
        Some("Last power clamped to 80 %, the head's limit.")
    );
    let err = ramp
        .with_ramp_field(RecipeField::Min(Side::Columns), "60", feed, 100.0)
        .unwrap_err();
    assert_eq!(err, "The first power is above the last.");
    let err = ramp
        .with_ramp_field(RecipeField::Count(Side::Columns), "21", feed, 100.0)
        .unwrap_err();
    assert_eq!(err, "Between 3 and 20");
    let few = ramp
        .with_ramp_field(RecipeField::Count(Side::Columns), "4", feed, 100.0)
        .unwrap();
    assert_eq!(few.recipe.axis(Side::Columns).count(), 4);
}

#[test]
fn s12_c01_a_typed_speed_is_the_one_speed_of_the_row() {
    let ramp = ramp_recipe(&request(), &defaults()).unwrap().recipe;
    let fast = ramp
        .with_ramp_field(RecipeField::Fixed(Param::Speed), "4000", feed(6000), 100.0)
        .unwrap()
        .recipe;
    assert_eq!(fast.cell_values(3, 0).settings.speed.get(), 4000);
    assert!(fast.is_ramp());
}
