//! Independent acceptance tests of `specs/0174` criterion 19 (Acceleration X and Y default 2000,
//! a read or entered value is the one used) and criterion 10's rapid fallback, on the profile
//! values only. Black box: the public types of `curvyo_laser_core`.
#![allow(clippy::unwrap_used)]

use curvyo_laser_core::{Acceleration, FeedRate, ProfileValues};

/// Criterion 19: with nothing read or entered both accelerations are 2000 mm/s2.
#[test]
fn accelerations_default_to_2000_when_nothing_was_read_or_entered() {
    let values = ProfileValues::default();
    assert_eq!(values.acceleration_x, None);
    assert_eq!(values.acceleration_y, None);
    assert_eq!(
        values.acceleration_x_or_default(),
        Acceleration::new(2000).unwrap()
    );
    assert_eq!(
        values.acceleration_y_or_default(),
        Acceleration::new(2000).unwrap()
    );
}

/// Criterion 19 and 25: the Ortur's read values (X 2000, Y 1800) are the ones the job uses; an
/// axis left unread keeps the default.
#[test]
fn a_read_acceleration_is_the_one_the_job_uses() {
    let values = ProfileValues {
        acceleration_y: Acceleration::new(1800),
        ..ProfileValues::default()
    };
    assert_eq!(
        values.acceleration_y_or_default(),
        Acceleration::new(1800).unwrap()
    );
    assert_eq!(
        values.acceleration_x_or_default(),
        Acceleration::new(2000).unwrap()
    );
    let values = ProfileValues {
        acceleration_x: Acceleration::new(2000),
        ..values
    };
    assert_eq!(
        values.acceleration_x_or_default(),
        Acceleration::new(2000).unwrap()
    );
}

/// Criterion 10: the estimate uses the profile's Rapid fields when they are set and the max feed
/// otherwise; the Ortur's $110 of 20040 mm/min must fit the feed type.
#[test]
fn rapid_fields_fall_back_to_the_max_feed_and_fit_the_ortur_value() {
    let plain = ProfileValues::default();
    assert_eq!(plain.rapid_x_or_max(), plain.max_feed);
    assert_eq!(plain.rapid_y_or_max(), plain.max_feed);
    let rapid = FeedRate::new(20040);
    assert!(rapid.is_some(), "20040 mm/min is a valid rapid rate");
    let values = ProfileValues {
        rapid_x: rapid,
        rapid_y: rapid,
        ..ProfileValues::default()
    };
    assert_eq!(values.rapid_x_or_max(), FeedRate::new(20040).unwrap());
    assert_eq!(values.rapid_y_or_max(), FeedRate::new(20040).unwrap());
}
