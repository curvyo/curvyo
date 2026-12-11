//! The words and rules of the Maintenance section for the front end
//! (`specs/zxzg-machine-maintenance` criteria 2 and 15): the prepared tasks of a family and the
//! check of a typed name and interval, on the connector's own rules so the field marking and the
//! connector agree.

use curvyo_connector_core::{
    MAX_SERVICE_NAME, MAX_TENTHS, MIN_TENTHS, ServiceError, check_service_name,
};
use serde::Serialize;

/// One prepared task: its name and its interval in tenths of an hour. The numbers are the
/// product owner's guesses, shown as editable defaults, never as manufacturer data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
struct Pick {
    name: &'static str,
    tenths: u32,
}

const LASER: [Pick; 4] = [
    Pick {
        name: "Clean lens",
        tenths: 100,
    },
    Pick {
        name: "Clean mirrors",
        tenths: 500,
    },
    Pick {
        name: "Check belts and rails",
        tenths: 1000,
    },
    Pick {
        name: "Clean the fan and exhaust",
        tenths: 500,
    },
];

fn picks(family: &str) -> &'static [Pick] {
    match family {
        "laser" => &LASER,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    tenths: Option<u32>,
    #[serde(rename = "nameError", skip_serializing_if = "Option::is_none")]
    name_error: Option<String>,
    #[serde(rename = "intervalError", skip_serializing_if = "Option::is_none")]
    interval_error: Option<String>,
}

fn check(name: &str, interval: &str) -> Checked {
    let name = check_service_name(name);
    let tenths = tenths_of(interval)
        .and_then(|t| u32::try_from(t).ok())
        .filter(|t| (MIN_TENTHS..=MAX_TENTHS).contains(t));
    Checked {
        name: name.as_ref().ok().cloned(),
        tenths,
        name_error: name.err().map(|e: ServiceError| e.to_string()),
        interval_error: tenths.is_none().then(|| ServiceError::Interval.to_string()),
    }
}

/// The prepared tasks of the section key `family` (`laser`, `plotter`, ...) as a JSON array of
/// `{ name, tenths }`; empty for a family without any yet.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
#[must_use]
pub fn service_picks_json(family: &str) -> String {
    serde_json::to_string(picks(family)).unwrap_or_else(|_| "[]".to_owned())
}

/// Checks a typed name and interval (hours): `{ name, tenths }` when both are valid, otherwise
/// `nameError` and `intervalError` with the words of the chips.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
#[must_use]
pub fn service_check_json(name: &str, interval: &str) -> String {
    serde_json::to_string(&check(name, interval)).unwrap_or_default()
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
    fn the_laser_picks_are_the_specs_in_its_order_and_other_families_have_none() {
        let names: Vec<_> = picks("laser").iter().map(|p| (p.name, p.tenths)).collect();
        assert_eq!(
            names,
            [
                ("Clean lens", 100),
                ("Clean mirrors", 500),
                ("Check belts and rails", 1000),
                ("Clean the fan and exhaust", 500),
            ]
        );
        assert_eq!(picks("plotter").len(), 0);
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
        let ok = check("  Clean lens ", "10");
        assert_eq!(
            (ok.name.as_deref(), ok.tenths),
            (Some("Clean lens"), Some(100))
        );
        let bad = check("", "0");
        assert_eq!(
            bad.name_error.as_deref(),
            Some("Enter a name of 1 to 60 characters.")
        );
        assert_eq!(
            bad.interval_error.as_deref(),
            Some("Interval is 0.1 to 100,000 h.")
        );
        assert!(check("x", "100000").tenths.is_some());
        assert!(check("x", "100000.1").tenths.is_none());
        assert!(check(&"x".repeat(61), "1").name_error.is_some());
    }
}
