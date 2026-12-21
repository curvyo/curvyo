//! The controller's reported settings as the read input of each machine family.

use curvyo_cnc_core::machine_read::CncRead;
use curvyo_cnc_core::{AccelMmS2, FeedMmMin, Rpm};
use curvyo_connector_core::{Acceleration, ControllerSettings, Feed, Millimetres};
use curvyo_document_core::Length;
use curvyo_laser_core::ReadValues;

/// The settings the controller reported, `None` for none, unreadable ones and a report without
/// any value this app uses (a controller that sends no settings shows nothing).
pub(in crate::session) fn reported(json: &str) -> Option<ControllerSettings> {
    let settings: ControllerSettings = serde_json::from_str(json).ok()?;
    let any = settings.laser_mode.is_some()
        || settings.s_max.is_some()
        || settings.travel.is_some()
        || settings.rapid.is_some()
        || settings.acceleration.is_some()
        || settings.travel_z.is_some();
    any.then_some(settings)
}

/// The laser's read input of `settings`.
pub(in crate::session) fn laser_read(settings: &ControllerSettings) -> ReadValues {
    let rapid = settings.rapid;
    let acceleration = settings.acceleration;
    ReadValues {
        rapid_x: rapid.and_then(|r| r.x).map(|Feed(v)| v),
        rapid_y: rapid.and_then(|r| r.y).map(|Feed(v)| v),
        acceleration_x: acceleration.and_then(|a| a.x).map(|Acceleration(v)| v),
        acceleration_y: acceleration.and_then(|a| a.y).map(|Acceleration(v)| v),
        laser_mode: settings.laser_mode,
        s_max: settings.s_max,
        travel: settings
            .travel
            .map(|[Millimetres(x), Millimetres(y)]| [x, y]),
    }
}

/// A rapid rate as whole mm/min, `None` outside what a mill's profile holds.
fn rate(feed: Option<Feed>) -> Option<FeedMmMin> {
    feed.and_then(|Feed(v)| FeedMmMin::new(v.round()))
}

/// An acceleration as whole mm/s², `None` outside what a mill's profile holds.
fn accel(a: Option<Acceleration>) -> Option<AccelMmS2> {
    a.and_then(|Acceleration(v)| AccelMmS2::new(v.round()))
}

/// The mill's read input of `settings`: what no profile value can hold is not reported.
pub(in crate::session) fn cnc_read(settings: &ControllerSettings) -> CncRead {
    let rapid = settings.rapid;
    let acceleration = settings.acceleration;
    let mm = |Millimetres(v)| Length::from_mm(v);
    CncRead {
        rapid: [
            rate(rapid.and_then(|r| r.x)),
            rate(rapid.and_then(|r| r.y)),
            rate(rapid.and_then(|r| r.z)),
        ],
        acceleration: [
            accel(acceleration.and_then(|a| a.x)),
            accel(acceleration.and_then(|a| a.y)),
            accel(acceleration.and_then(|a| a.z)),
        ],
        s_max: settings.s_max.and_then(|s| Rpm::new(u64::from(s))),
        travel: settings.travel.map(|[x, y]| [mm(x), mm(y)]),
        travel_z: settings.travel_z.map(mm),
    }
}
