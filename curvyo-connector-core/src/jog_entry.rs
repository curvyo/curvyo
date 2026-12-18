//! The typed step and speed of the jog pad turned into one jog: parsed, held to the controller's
//! rates and travel, with the clamp told in words (`specs/3q0n` S4-C5, ADR 3yy1 decision 3).

use serde::{Deserialize, Deserializer};

use crate::axis_values::AxisValues;
use crate::jog::{Feed, JogAxis};
use crate::message::ControllerSettings;
use crate::millimetres::Millimetres;
use crate::settings_table::SettingKey;

/// The longest jog a request may ask for, in millimetres.
pub const MAX_JOG_DISTANCE: f64 = 10_000.0;
/// The fastest jog a request may ask for, in millimetres a minute.
pub const MAX_JOG_FEED: f64 = 100_000.0;

/// Why a typed value is refused in its field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryError {
    /// Not a decimal number.
    NotANumber,
    /// Zero, below zero, or so small it rounds to no movement.
    NotPositive,
    /// Above [`MAX_JOG_DISTANCE`] or [`MAX_JOG_FEED`] with no controller value to clamp to.
    TooLarge,
}

impl EntryError {
    /// The refusal in the field: one phrase for a value that is not a positive number.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::NotANumber | Self::NotPositive => "A positive number",
            Self::TooLarge => "Too large",
        }
    }
}

/// Reads the distance of a `JogBy`: finite, above 0 and at most [`MAX_JOG_DISTANCE`].
///
/// # Errors
/// A custom error for any other number.
pub(crate) fn jog_distance<'de, D: Deserializer<'de>>(d: D) -> Result<Millimetres, D::Error> {
    let value = f64::deserialize(d)?;
    if value.is_finite() && value > 0.0 && value <= MAX_JOG_DISTANCE {
        Ok(Millimetres(value))
    } else {
        Err(serde::de::Error::custom("jog distance out of range"))
    }
}

/// Reads the feed of a `JogBy`: finite, above 0 and at most [`MAX_JOG_FEED`].
///
/// # Errors
/// A custom error for any other number.
pub(crate) fn jog_feed<'de, D: Deserializer<'de>>(d: D) -> Result<Feed, D::Error> {
    let value = f64::deserialize(d)?;
    if value.is_finite() && value > 0.0 && value <= MAX_JOG_FEED {
        Ok(Feed(value))
    } else {
        Err(serde::de::Error::custom("jog feed out of range"))
    }
}

/// What held a typed value back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JogClamp {
    /// The speed was held to the axis' rate (`$110` to `$112`).
    Speed {
        /// The axis the rate belongs to.
        axis: JogAxis,
        /// The setting.
        key: u16,
        /// Its value.
        max: Feed,
    },
    /// The step was held to the axis' travel (`$130` to `$132`).
    Distance {
        /// The axis the travel belongs to.
        axis: JogAxis,
        /// The setting.
        key: u16,
        /// Its value.
        max: Millimetres,
    },
}

impl JogClamp {
    /// The setting that clamped.
    #[must_use]
    pub fn key(&self) -> SettingKey {
        match *self {
            Self::Speed { key, .. } | Self::Distance { key, .. } => SettingKey::of(key),
        }
    }

    /// The clamp in words: "Speed clamped to $110 = 5,000 mm/min"; the Z axis says "Z speed" and
    /// "Z step".
    #[must_use]
    pub fn words(&self) -> String {
        let (axis, what, value, unit) = match *self {
            Self::Speed { axis, max, .. } => (axis, "Speed", max.0, "mm/min"),
            Self::Distance { axis, max, .. } => (axis, "Step", max.0, "mm"),
        };
        let prefix = if axis == JogAxis::Z { "Z " } else { "" };
        let what = if prefix.is_empty() {
            what.to_owned()
        } else {
            what.to_lowercase()
        };
        format!(
            "{prefix}{what} clamped to {} = {} {unit}",
            self.key(),
            grouped(value)
        )
    }
}

/// A typed jog after the clamp: what is sent, and what held it back.
#[derive(Debug, Clone, PartialEq)]
pub struct TypedJog {
    /// The distance of the jog, three decimals.
    pub distance: Millimetres,
    /// The feed, whole.
    pub feed: Feed,
    /// The clamps that applied, speed first.
    pub clamps: Vec<JogClamp>,
}

/// `5000` as "5,000", `0.5` as "0.5": whole thousands grouped, at most three decimals.
fn grouped(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    let (whole, fraction) = text
        .split_once('.')
        .map_or((text, None), |(w, f)| (w, Some(f)));
    let digits: Vec<char> = whole.chars().collect();
    let mut out = String::new();
    for (i, c) in digits.iter().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*c);
    }
    if let Some(fraction) = fraction {
        out.push('.');
        out.push_str(fraction);
    }
    out
}

/// A positive decimal number: digits with at most one point, a leading `-` only to be refused.
fn number(text: &str) -> Result<f64, EntryError> {
    let text = text.trim();
    let (negative, digits) = text
        .strip_prefix('-')
        .map_or((false, text), |rest| (true, rest));
    let points = digits.chars().filter(|c| *c == '.').count();
    let plain = digits.chars().all(|c| c.is_ascii_digit() || c == '.');
    if digits.is_empty() || !plain || points > 1 || digits == "." {
        return Err(EntryError::NotANumber);
    }
    let value: f64 = digits.parse().map_err(|_| EntryError::NotANumber)?;
    if !value.is_finite() {
        return Err(EntryError::NotANumber);
    }
    if negative || value <= 0.0 {
        return Err(EntryError::NotPositive);
    }
    Ok(value)
}

/// The typed step in millimetres, three decimals.
///
/// # Errors
/// [`EntryError`] for text that is not a positive number, one that rounds to nothing, or one
/// above [`MAX_JOG_DISTANCE`] (the travel clamp comes later, in [`typed_jog`]).
pub fn parse_step(text: &str) -> Result<f64, EntryError> {
    let value = number(text)?;
    let rounded = (value * 1000.0).round() / 1000.0;
    if rounded <= 0.0 {
        return Err(EntryError::NotPositive);
    }
    Ok(rounded)
}

/// The typed speed in millimetres a minute, whole.
///
/// # Errors
/// [`EntryError`] for text that is not a positive number or one that rounds to nothing.
pub fn parse_speed(text: &str) -> Result<f64, EntryError> {
    let value = number(text)?.round();
    if value < 1.0 {
        return Err(EntryError::NotPositive);
    }
    Ok(value)
}

fn rate(rapid: Option<&AxisValues<Feed>>, axis: JogAxis) -> Option<(u16, f64)> {
    let rapid = rapid?;
    let (key, value) = match axis {
        JogAxis::X => (110, rapid.x?),
        JogAxis::Y => (111, rapid.y?),
        JogAxis::Z => (112, rapid.z?),
    };
    (value.0.is_finite() && value.0 > 0.0).then_some((key, value.0))
}

fn travel(settings: &ControllerSettings, axis: JogAxis) -> Option<(u16, f64)> {
    let (key, value) = match axis {
        JogAxis::X => (130, settings.travel?[0].0),
        JogAxis::Y => (131, settings.travel?[1].0),
        JogAxis::Z => (132, settings.travel_z?.0),
    };
    (value.is_finite() && value > 0.0).then_some((key, value))
}

/// The typed `step` and `speed` for `axis`, held to the controller's rate and travel in
/// `settings`; an unknown setting clamps nothing and adds no clamp. The value sent is the
/// clamped one.
///
/// # Errors
/// [`EntryError`] when a field is not a positive number, or is above the largest request and has
/// no controller value to clamp to.
pub fn typed_jog(
    step: &str,
    speed: &str,
    axis: JogAxis,
    settings: &ControllerSettings,
) -> Result<TypedJog, EntryError> {
    clamped(parse_step(step)?, parse_speed(speed)?, axis, settings)
}

/// The Ctrl press of the pad (`specs/3q0n` S5-C15, Frage w9ng A): ten times the typed `step` at
/// `axis`' rapid rate (`$110` to `$112`), never above it. With no rate read the typed `speed`
/// stays; the ten-fold step applies either way. Travel and request limits clamp as in
/// [`typed_jog`]; the ten-fold step is held to [`MAX_JOG_DISTANCE`] without an error. The pad
/// has no diagonal jog, so one axis' rate is all there is to pick.
///
/// # Errors
/// As [`typed_jog`]: both fields must still be positive numbers.
pub fn rapid_jog(
    step: &str,
    speed: &str,
    axis: JogAxis,
    settings: &ControllerSettings,
) -> Result<TypedJog, EntryError> {
    let distance = (parse_step(step)? * 10.0 * 1000.0).round() / 1000.0;
    let typed = parse_speed(speed)?;
    let feed = rate(settings.rapid.as_ref(), axis)
        .map_or(typed, |(_, max)| max.round().clamp(1.0, MAX_JOG_FEED));
    clamped(distance.min(MAX_JOG_DISTANCE), feed, axis, settings)
}

fn clamped(
    mut distance: f64,
    mut feed: f64,
    axis: JogAxis,
    settings: &ControllerSettings,
) -> Result<TypedJog, EntryError> {
    let mut clamps = Vec::new();
    match rate(settings.rapid.as_ref(), axis) {
        Some((key, max)) if feed > max => {
            feed = max.round().max(1.0);
            clamps.push(JogClamp::Speed {
                axis,
                key,
                max: Feed(max),
            });
        }
        None if feed > MAX_JOG_FEED => return Err(EntryError::TooLarge),
        _ => {}
    }
    match travel(settings, axis) {
        Some((key, max)) if distance > max => {
            distance = max;
            clamps.push(JogClamp::Distance {
                axis,
                key,
                max: Millimetres(max),
            });
        }
        None if distance > MAX_JOG_DISTANCE => return Err(EntryError::TooLarge),
        _ => {}
    }
    Ok(TypedJog {
        distance: Millimetres(distance),
        feed: Feed(feed),
        clamps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis_values::AxisValues;

    fn settings() -> ControllerSettings {
        ControllerSettings {
            laser_mode: None,
            s_max: None,
            travel: Some([Millimetres(300.0), Millimetres(200.0)]),
            rapid: Some(AxisValues {
                x: Some(Feed(5_000.0)),
                y: Some(Feed(4_000.0)),
                z: Some(Feed(1_000.0)),
            }),
            acceleration: None,
            travel_z: Some(Millimetres(40.0)),
            homing: None,
        }
    }

    fn bare() -> ControllerSettings {
        ControllerSettings {
            laser_mode: None,
            s_max: None,
            travel: None,
            rapid: None,
            acceleration: None,
            travel_z: None,
            homing: None,
        }
    }

    /// Step, speed, axis, the distance and feed sent, the clamp words.
    type Row<'a> = (&'a str, &'a str, JogAxis, f64, f64, &'a [&'a str]);

    #[test]
    fn s4_c05_golden_table_of_typed_values() {
        let table: &[Row] = &[
            ("1", "1000", JogAxis::X, 1.0, 1_000.0, &[]),
            ("0.25", "300", JogAxis::Y, 0.25, 300.0, &[]),
            (" 5 ", " 2000 ", JogAxis::X, 5.0, 2_000.0, &[]),
            ("10.0004", "999.6", JogAxis::X, 10.0, 1_000.0, &[]),
            (
                "1",
                "9000",
                JogAxis::X,
                1.0,
                5_000.0,
                &["Speed clamped to $110 = 5,000 mm/min"],
            ),
            (
                "1",
                "9000",
                JogAxis::Y,
                1.0,
                4_000.0,
                &["Speed clamped to $111 = 4,000 mm/min"],
            ),
            (
                "1",
                "9000",
                JogAxis::Z,
                1.0,
                1_000.0,
                &["Z speed clamped to $112 = 1,000 mm/min"],
            ),
            (
                "500",
                "1000",
                JogAxis::X,
                300.0,
                1_000.0,
                &["Step clamped to $130 = 300 mm"],
            ),
            (
                "500",
                "1000",
                JogAxis::Y,
                200.0,
                1_000.0,
                &["Step clamped to $131 = 200 mm"],
            ),
            (
                "90",
                "1000",
                JogAxis::Z,
                40.0,
                1_000.0,
                &["Z step clamped to $132 = 40 mm"],
            ),
            (
                "500",
                "9000",
                JogAxis::X,
                300.0,
                5_000.0,
                &[
                    "Speed clamped to $110 = 5,000 mm/min",
                    "Step clamped to $130 = 300 mm",
                ],
            ),
            ("300", "5000", JogAxis::X, 300.0, 5_000.0, &[]),
        ];
        for (step, speed, axis, distance, feed, words) in table {
            let typed = typed_jog(step, speed, *axis, &settings()).unwrap();
            assert!(
                (typed.distance.0 - distance).abs() < 1e-9,
                "{step} {speed} {axis:?}"
            );
            assert!(
                (typed.feed.0 - feed).abs() < 1e-9,
                "{step} {speed} {axis:?}"
            );
            let said: Vec<String> = typed.clamps.iter().map(JogClamp::words).collect();
            assert_eq!(said, *words, "{step} {speed} {axis:?}");
        }
    }

    #[test]
    fn s4_c05_a_value_that_is_not_a_positive_number_is_refused() {
        for bad in [
            "", " ", "abc", "1,5", "1e3", "inf", "NaN", "--1", "1.2.3", ".",
        ] {
            assert_eq!(
                typed_jog(bad, "1000", JogAxis::X, &settings()),
                Err(EntryError::NotANumber),
                "{bad:?}"
            );
            assert_eq!(
                typed_jog("1", bad, JogAxis::X, &settings()),
                Err(EntryError::NotANumber),
                "{bad:?}"
            );
        }
        for bad in ["0", "0.0", "-1", "-0.5", "0.0004"] {
            assert_eq!(
                typed_jog(bad, "1000", JogAxis::X, &settings()),
                Err(EntryError::NotPositive),
                "{bad:?}"
            );
        }
        for bad in ["0", "-300", "0.4"] {
            assert_eq!(
                typed_jog("1", bad, JogAxis::X, &settings()),
                Err(EntryError::NotPositive),
                "{bad:?}"
            );
        }
        assert_eq!(EntryError::NotANumber.words(), "A positive number");
    }

    #[test]
    fn s4_c05_an_unknown_setting_clamps_nothing_but_the_largest_request_still_holds() {
        let typed = typed_jog("500", "9000", JogAxis::X, &bare()).unwrap();
        assert_eq!((typed.distance.0, typed.feed.0), (500.0, 9_000.0));
        assert_eq!(typed.clamps, Vec::new());
        assert_eq!(
            typed_jog("10001", "1000", JogAxis::X, &bare()),
            Err(EntryError::TooLarge)
        );
        assert_eq!(
            typed_jog("1", "100001", JogAxis::X, &bare()),
            Err(EntryError::TooLarge)
        );
        // With a travel the clamp decides, not the largest request.
        assert!(typed_jog("10001", "1000", JogAxis::X, &settings()).is_ok());
    }

    #[test]
    fn s5_c15_rapid_is_ten_times_the_step_at_the_axis_rate() {
        // The speed typed is below the rate: the rate is sent. Z uses Z's rate, Y Y's.
        let x = rapid_jog("1", "300", JogAxis::X, &settings()).unwrap();
        assert_eq!((x.distance.0, x.feed.0), (10.0, 5_000.0));
        let y = rapid_jog("2.5", "300", JogAxis::Y, &settings()).unwrap();
        assert_eq!((y.distance.0, y.feed.0), (25.0, 4_000.0));
        let z = rapid_jog("1", "300", JogAxis::Z, &settings()).unwrap();
        assert_eq!((z.distance.0, z.feed.0), (10.0, 1_000.0));
        assert_eq!(x.clamps, Vec::new());
    }

    #[test]
    fn s5_c15_rapid_with_no_rate_keeps_the_typed_speed() {
        let typed = rapid_jog("1", "700", JogAxis::X, &bare()).unwrap();
        assert_eq!((typed.distance.0, typed.feed.0), (10.0, 700.0));
        // Only the other axes' rates known: this axis keeps the typed speed.
        let mut some = bare();
        some.rapid = Some(AxisValues {
            x: None,
            y: Some(Feed(4_000.0)),
            z: None,
        });
        assert_eq!(
            rapid_jog("1", "700", JogAxis::X, &some).unwrap().feed.0,
            700.0
        );
    }

    #[test]
    fn s5_c15_rapid_never_exceeds_the_rate_or_the_travel() {
        let typed = rapid_jog("1", "99999", JogAxis::Z, &settings()).unwrap();
        assert_eq!(typed.feed.0, 1_000.0);
        // 10 x 9 = 90 mm is held to the travel with the usual clamp line.
        let far = rapid_jog("9", "300", JogAxis::Z, &settings()).unwrap();
        assert_eq!(far.distance.0, 40.0);
        assert_eq!(far.clamps.len(), 1);
        // No travel known: the ten-fold step is held to the largest request, not refused.
        let huge = rapid_jog("5000", "300", JogAxis::X, &bare()).unwrap();
        assert_eq!(huge.distance.0, MAX_JOG_DISTANCE);
    }

    #[test]
    fn s5_c15_rapid_refuses_a_bad_field_like_a_normal_jog() {
        assert_eq!(
            rapid_jog("abc", "300", JogAxis::X, &settings()),
            Err(EntryError::NotANumber)
        );
        assert_eq!(
            rapid_jog("1", "0", JogAxis::X, &settings()),
            Err(EntryError::NotPositive)
        );
    }

    #[test]
    fn the_words_group_thousands_and_keep_fractions() {
        assert_eq!(grouped(5_000.0), "5,000");
        assert_eq!(grouped(1_234_567.0), "1,234,567");
        assert_eq!(grouped(0.5), "0.5");
        assert_eq!(grouped(299.5), "299.5");
        assert_eq!(grouped(300.0), "300");
    }
}
