//! The words and rules of the Maintenance section for the front end
//! (`specs/zxzg-machine-maintenance` criteria 2, 15, 18, 19, 29, 30 and 35): the prepared tasks,
//! the units and the line of a family, and the check of a typed name and interval, on the
//! connector's own rules so the field marking and the connector agree.

use curvyo_connector_core::{
    DayCount, MAX_SERVICE_NAME, MAX_TENTHS, MIN_TENTHS, MetreCount, ServiceError, ServiceUnit,
    check_service_name,
};
use serde::Serialize;

/// One prepared task: its name, its unit and its interval in the unit's step. The numbers are the
/// product owner's guesses, shown as editable defaults, never as manufacturer data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
struct Pick {
    name: &'static str,
    unit: ServiceUnit,
    interval: u32,
}

const fn hours(name: &'static str, tenths: u32) -> Pick {
    Pick {
        name,
        unit: ServiceUnit::JobHours,
        interval: tenths,
    }
}

const LASER: [Pick; 4] = [
    hours("Clean lens", 100),
    hours("Clean mirrors", 500),
    hours("Check belts and rails", 1000),
    hours("Clean the fan and exhaust", 500),
];

/// Criterion 30: "Check collet and spindle" counts the spindle's own hours (UX notes MU19).
const CNC: [Pick; 3] = [
    hours("Lubricate rails", 500),
    Pick {
        name: "Check collet and spindle",
        unit: ServiceUnit::SpindleHours,
        interval: 1000,
    },
    hours("Vacuum the machine", 100),
];

const PLOTTER: [Pick; 2] = [
    hours("Clean the blade holder", 200),
    hours("Replace the blade", 500),
];

/// The units a new task of the laser may count in (criterion 18), Job hours first.
const LASER_UNITS: [ServiceUnit; 2] = [ServiceUnit::JobHours, ServiceUnit::Days];
/// Criterion 29: the CNC's own unit after Job hours, Days last.
const CNC_UNITS: [ServiceUnit; 3] = [
    ServiceUnit::JobHours,
    ServiceUnit::SpindleHours,
    ServiceUnit::Days,
];
const PLOTTER_UNITS: [ServiceUnit; 3] = [
    ServiceUnit::JobHours,
    ServiceUnit::CutMetres,
    ServiceUnit::Days,
];
/// Frage 1dyh B: embroidery jobs do not pass the connector, so only Days count.
const EMBROIDERY_UNITS: [ServiceUnit; 1] = [ServiceUnit::Days];

/// The line under the Maintenance heading of an embroidery machine (Frage 1dyh B).
const EMBROIDERY_NOTE: &str = "Counts days only: embroidery jobs do not pass the connector.";

fn units(family: &str) -> &'static [ServiceUnit] {
    match family {
        "laser" => &LASER_UNITS,
        "cnc" => &CNC_UNITS,
        "plotter" => &PLOTTER_UNITS,
        "embroidery" => &EMBROIDERY_UNITS,
        _ => &[],
    }
}

fn picks(family: &str) -> &'static [Pick] {
    match family {
        "laser" => &LASER,
        "cnc" => &CNC,
        "plotter" => &PLOTTER,
        _ => &[],
    }
}

/// The interval typed as hours ("10", "0.5", "1,000", "0,5") in tenths of an hour; `None` when it
/// is not a number with at most one decimal. A lone comma without a dot that is not followed by
/// exactly three digits is a decimal comma (permit over refuse).
fn tenths_of(text: &str) -> Option<u64> {
    let mut clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let decimal_comma = !clean.contains('.')
        && clean.matches(',').count() == 1
        && clean
            .split_once(',')
            .is_some_and(|(_, after)| after.len() != 3);
    clean = if decimal_comma {
        clean.replace(',', ".")
    } else {
        clean.replace(',', "")
    };
    let (whole, fraction) = clean.split_once('.').unwrap_or((clean.as_str(), ""));
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    if whole.is_empty() && fraction.is_empty()
        || !digits(whole)
        || !digits(fraction)
        || fraction.len() > 1
        || whole.len() > 7
    {
        return None;
    }
    let whole: u64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let fraction: u64 = if fraction.is_empty() {
        0
    } else {
        fraction.parse().ok()?
    };
    Some(whole * 10 + fraction)
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Checked {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// The interval in the unit's step: tenths of an hour, days, metres.
    #[serde(skip_serializing_if = "Option::is_none")]
    interval: Option<u32>,
    #[serde(rename = "nameError", skip_serializing_if = "Option::is_none")]
    name_error: Option<String>,
    #[serde(rename = "intervalError", skip_serializing_if = "Option::is_none")]
    interval_error: Option<String>,
}

/// The typed interval in the unit's step, or the words of its chip.
fn interval_of(text: &str, unit: ServiceUnit) -> Result<u32, ServiceError> {
    let tenths = tenths_of(text).and_then(|t| u32::try_from(t).ok());
    match unit {
        ServiceUnit::JobHours | ServiceUnit::SpindleHours => tenths
            .filter(|t| (MIN_TENTHS..=MAX_TENTHS).contains(t))
            .ok_or(ServiceError::Interval),
        // Whole metres only, as Days.
        ServiceUnit::CutMetres => tenths
            .filter(|t| t % 10 == 0)
            .ok_or(ServiceError::Metres)
            .and_then(|t| MetreCount::new(t / 10))
            .map(MetreCount::metres),
        // Whole days only: "1.5" is refused, never rounded.
        ServiceUnit::Days => tenths
            .filter(|t| t % 10 == 0)
            .ok_or(ServiceError::Days)
            .and_then(|t| DayCount::new(t / 10))
            .map(|d| u32::from(d.days())),
        ServiceUnit::Unknown => Err(ServiceError::Unit),
    }
}

fn check(name: &str, interval: &str, unit: ServiceUnit) -> Checked {
    let name = check_service_name(name);
    let interval = interval_of(interval, unit);
    Checked {
        name: name.as_ref().ok().cloned(),
        interval: interval.as_ref().ok().copied(),
        name_error: name.err().map(|e: ServiceError| e.to_string()),
        interval_error: interval.err().map(|e| e.to_string()),
    }
}

fn unit_of(word: &str) -> ServiceUnit {
    serde_json::from_value(serde_json::Value::String(word.to_owned()))
        .unwrap_or(ServiceUnit::Unknown)
}

/// The prepared tasks of the section key `family` (`laser`, `plotter`, ...) as a JSON array of
/// `{ name, unit, interval }`; empty for a family without any yet.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
#[must_use]
pub fn service_picks_json(family: &str) -> String {
    serde_json::to_string(picks(family)).unwrap_or_else(|_| "[]".to_owned())
}

/// The units a new task of `family` may count in, as a JSON array of their wire words, Job hours
/// first; empty for a family without the Maintenance section.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
#[must_use]
pub fn service_units_json(family: &str) -> String {
    serde_json::to_string(units(family)).unwrap_or_else(|_| "[]".to_owned())
}

/// Checks a typed name and an interval typed in `unit` (its wire word: `job-hours`,
/// `spindle-hours`, `days` or `cut-metres`):
/// `{ name, interval }` (in the unit's step) when both are valid, otherwise `nameError` and
/// `intervalError` with the words of the chips.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
#[must_use]
pub fn service_check_json(name: &str, interval: &str, unit: &str) -> String {
    serde_json::to_string(&check(name, interval, unit_of(unit))).unwrap_or_default()
}

/// The line under the Maintenance heading of the section key `family`; empty for none.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
#[must_use]
pub fn service_note(family: &str) -> String {
    match family {
        "embroidery" => EMBROIDERY_NOTE.to_owned(),
        _ => String::new(),
    }
}

/// The longest task name, for the field's `maxlength`.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
#[must_use]
pub fn service_name_limit() -> usize {
    MAX_SERVICE_NAME
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_laser_picks_are_the_specs_in_its_order() {
        let names: Vec<_> = picks("laser")
            .iter()
            .map(|p| (p.name, p.interval))
            .collect();
        assert!(
            picks("laser")
                .iter()
                .all(|p| p.unit == ServiceUnit::JobHours)
        );
        assert_eq!(
            names,
            [
                ("Clean lens", 100),
                ("Clean mirrors", 500),
                ("Check belts and rails", 1000),
                ("Clean the fan and exhaust", 500),
            ]
        );
        assert_eq!(picks("embroidery").len(), 0);
    }

    #[test]
    fn ac30_cnc_and_plotter_picks_with_their_units_and_embroidery_none() {
        let of = |family| -> Vec<_> {
            picks(family)
                .iter()
                .map(|p| (p.name, p.unit, p.interval))
                .collect()
        };
        assert_eq!(
            of("cnc"),
            [
                ("Lubricate rails", ServiceUnit::JobHours, 500),
                ("Check collet and spindle", ServiceUnit::SpindleHours, 1000),
                ("Vacuum the machine", ServiceUnit::JobHours, 100),
            ]
        );
        assert_eq!(
            of("plotter"),
            [
                ("Clean the blade holder", ServiceUnit::JobHours, 200),
                ("Replace the blade", ServiceUnit::JobHours, 500),
            ]
        );
        assert_eq!(service_picks_json("embroidery"), "[]");
    }

    #[test]
    fn ac29_the_units_per_family_and_the_embroidery_line() {
        assert_eq!(
            service_units_json("cnc"),
            r#"["job-hours","spindle-hours","days"]"#
        );
        assert_eq!(
            service_units_json("plotter"),
            r#"["job-hours","cut-metres","days"]"#
        );
        assert_eq!(service_units_json("embroidery"), r#"["days"]"#);
        assert_eq!(
            service_note("embroidery"),
            "Counts days only: embroidery jobs do not pass the connector."
        );
        assert_eq!(service_note("plotter"), "");
    }

    #[test]
    fn ac35_cut_metres_are_whole_1_to_a_million_with_their_chip_and_spindle_reads_hours() {
        let metres = |text| check("x", text, unit_of("cut-metres"));
        assert_eq!(metres("100").interval, Some(100));
        assert_eq!(metres("1,000,000").interval, Some(1_000_000));
        for bad in ["0", "1000001", "1.5", "", "x"] {
            assert_eq!(
                metres(bad).interval_error.as_deref(),
                Some("Interval is 1 to 1,000,000 m."),
                "{bad}"
            );
        }
        assert_eq!(
            check("x", "10", unit_of("spindle-hours")).interval,
            Some(100)
        );
    }

    #[test]
    fn hours_are_read_with_one_decimal_and_thousands_separators() {
        assert_eq!(tenths_of("10"), Some(100));
        assert_eq!(tenths_of("0.1"), Some(1));
        assert_eq!(tenths_of(" 1,000.5 "), Some(10_005));
        assert_eq!(tenths_of(".5"), Some(5));
        assert_eq!(tenths_of("0.05"), None);
        assert_eq!(tenths_of("abc"), None);
        assert_eq!(tenths_of(""), None);
        assert_eq!(tenths_of("-3"), None);
        // A decimal comma reads as a decimal, never as 5 h.
        assert_eq!(tenths_of("0,5"), Some(5));
        assert_eq!(tenths_of("1,5"), Some(15));
        assert_eq!(tenths_of("1,000"), Some(10_000));
        assert_eq!(tenths_of("0,05"), None);
    }

    #[test]
    fn the_chips_use_the_connectors_rules_and_words() {
        let ok = check("  Clean lens ", "10", ServiceUnit::JobHours);
        assert_eq!(
            (ok.name.as_deref(), ok.interval),
            (Some("Clean lens"), Some(100))
        );
        let bad = check("", "0", ServiceUnit::JobHours);
        assert_eq!(
            bad.name_error.as_deref(),
            Some("Enter a name of 1 to 60 characters.")
        );
        assert_eq!(
            bad.interval_error.as_deref(),
            Some("Interval is 0.1 to 100,000 h.")
        );
        assert!(
            check("x", "100000", ServiceUnit::JobHours)
                .interval
                .is_some()
        );
        assert!(
            check("x", "100000.1", ServiceUnit::JobHours)
                .interval
                .is_none()
        );
        assert!(
            check(&"x".repeat(61), "1", ServiceUnit::JobHours)
                .name_error
                .is_some()
        );
    }

    #[test]
    fn ac19_days_are_whole_1_to_3650_with_their_own_chip() {
        let days = |text| check("x", text, unit_of("days"));
        assert_eq!(days("30").interval, Some(30));
        assert_eq!(days("3,650").interval, Some(3_650));
        for bad in ["0", "3651", "1.5", "0,5", "", "x"] {
            assert_eq!(
                days(bad).interval_error.as_deref(),
                Some("Interval is 1 to 3,650 days."),
                "{bad}"
            );
        }
    }

    #[test]
    fn ac18_the_laser_offers_job_hours_then_days() {
        assert_eq!(service_units_json("laser"), r#"["job-hours","days"]"#);
        assert_eq!(service_units_json("another"), "[]");
        assert_eq!(unit_of("job-hours"), ServiceUnit::JobHours);
        assert_eq!(unit_of("stitches"), ServiceUnit::Unknown);
    }
}
