//! The power test's stored results and the curve of its ten readings (`specs/3q0n` S12-C4, C9 to
//! C11, ADR p4a3 decisions 11 and 12): the lowest marking power, the saturation power and the
//! power meter's readings at 10 steps of `S`, kept on the laser profile record; and the linearity
//! error of the readings by one pure function.

use curvyo_library_core::Watts;

/// The steps of the curve: `S` at 10 %, 20 % ... 100 % of the profile's maximum.
pub const CURVE_STEPS: usize = 10;

/// The percent of the profile's maximum power of step `index` (0 based): 10, 20 ... 100.
#[must_use]
pub fn step_percent(index: usize) -> u32 {
    u32::try_from(index).map_or(100, |i| (i + 1).min(10) * 10)
}

/// The largest reading the record keeps, in watts.
pub const MAX_READING_W: f64 = 1_000_000.0;

/// Why a typed reading is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("A number, 0 or more")]
pub struct ReadingError;

/// The reading of typed `text`: an empty field is a gap (`None`), a number of 0 or more is a
/// reading, anything else is refused (never NaN, infinity or negative).
///
/// # Errors
/// [`ReadingError`] for a negative, non-numeric or non-finite text.
pub fn reading(text: &str) -> Result<Option<Watts>, ReadingError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let value: f64 = text.replace(',', ".").parse().map_err(|_| ReadingError)?;
    if value.is_finite() && (0.0..=MAX_READING_W).contains(&value) {
        Ok(Some(Watts(value)))
    } else {
        Err(ReadingError)
    }
}

/// How straight the curve is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Linearity {
    /// The readings that were typed.
    pub readings: usize,
    /// The largest deviation from the straight line through the first and the last reading, in
    /// percent of the last reading; `None` with fewer than two readings or a last reading of 0.
    pub error_percent: Option<f64>,
    /// The step (0 based) of the largest deviation; the first when two are equal.
    pub worst_step: Option<usize>,
}

/// The linearity of `readings` (S12-C9): a gap is skipped, the line runs through the first and the
/// last reading that exist, the error is the largest distance of a reading from it in percent of
/// the last reading.
#[must_use]
pub fn linearity(readings: &[Option<Watts>; CURVE_STEPS]) -> Linearity {
    let typed: Vec<(usize, f64)> = readings
        .iter()
        .enumerate()
        .filter_map(|(i, r)| r.map(|w| (i, w.0)))
        .collect();
    let none = Linearity {
        readings: typed.len(),
        error_percent: None,
        worst_step: None,
    };
    let (Some(&(first_i, first)), Some(&(last_i, last))) = (typed.first(), typed.last()) else {
        return none;
    };
    if typed.len() < 2 || last <= 0.0 || !last.is_finite() {
        return none;
    }
    let span = f64::from(step_percent(last_i) - step_percent(first_i));
    let line = |i: usize| {
        first + (last - first) * f64::from(step_percent(i) - step_percent(first_i)) / span
    };
    let mut worst = (first_i, 0.0_f64);
    for &(i, value) in &typed {
        let deviation = (value - line(i)).abs();
        if deviation > worst.1 + 1e-12 {
            worst = (i, deviation);
        }
    }
    Linearity {
        readings: typed.len(),
        error_percent: Some(worst.1 / last * 100.0),
        worst_step: Some(worst.0),
    }
}

/// The reading at the full `S` when at least two readings exist: the measured scale of the head's
/// optical power (S12-C10); `None` otherwise, and nothing is guessed from the other steps.
#[must_use]
pub fn full_power_reading(readings: &[Option<Watts>; CURVE_STEPS]) -> Option<Watts> {
    let typed = readings.iter().flatten().count();
    readings[CURVE_STEPS - 1].filter(|w| typed >= 2 && w.0 > 0.0)
}

/// What a power test left on a laser profile record (record format 15): never sent anywhere.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PowerTest {
    /// The lowest power that marks, in percent of the profile's maximum.
    pub floor: Option<f64>,
    /// The first power that gets no darker, in percent.
    pub saturation: Option<f64>,
    /// The power meter's readings in watts at 10 % to 100 %.
    pub curve: [Option<f64>; CURVE_STEPS],
}

impl PowerTest {
    /// Whether nothing is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.floor.is_none() && self.saturation.is_none() && self.curve.iter().all(Option::is_none)
    }

    /// Whether every stored number is finite and within its range.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let percent =
            |p: Option<f64>| p.is_none_or(|v| v.is_finite() && (0.0..=100.0).contains(&v));
        let ordered = match (self.floor, self.saturation) {
            (Some(floor), Some(saturation)) => floor < saturation,
            _ => true,
        };
        percent(self.floor)
            && percent(self.saturation)
            && ordered
            && self
                .curve
                .iter()
                .all(|w| w.is_none_or(|v| v.is_finite() && (0.0..=MAX_READING_W).contains(&v)))
    }

    /// "Marks from 12 % · no darker from 70 %" and, with the head's watts and both picks,
    /// " · 4.8 W to 28.0 W" (UX 16.3); `None` when neither pick is stored.
    #[must_use]
    pub fn picks_line(&self, head_watts: Option<f64>) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(floor) = self.floor {
            parts.push(format!("Marks from {floor} %"));
        }
        if let Some(saturation) = self.saturation {
            let word = if self.floor.is_some() { "no" } else { "No" };
            parts.push(format!("{word} darker from {saturation} %"));
        }
        if parts.is_empty() {
            return None;
        }
        if let (Some(floor), Some(saturation), Some(watts)) =
            (self.floor, self.saturation, head_watts)
        {
            parts.push(format!(
                "{:.1} W to {:.1} W",
                watts * floor / 100.0,
                watts * saturation / 100.0
            ));
        }
        Some(parts.join(" · "))
    }

    /// The stored results as the Machines tab's Heads group reads them (UX 16.8): the picks and
    /// "measured curve, linearity 7.4 %"; `None` when nothing is stored.
    #[must_use]
    pub fn results_line(&self) -> Option<String> {
        let mut parts: Vec<String> = self.picks_line(None).into_iter().collect();
        let lin = linearity(&self.readings());
        if lin.readings > 0 {
            parts.push(lin.error_percent.map_or_else(
                || "measured curve".to_owned(),
                |e| format!("measured curve, linearity {e:.1} %"),
            ));
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }

    /// The curve as readings.
    #[must_use]
    pub fn readings(&self) -> [Option<Watts>; CURVE_STEPS] {
        self.curve.map(|w| w.map(Watts))
    }
}

#[cfg(test)]
#[path = "power_curve_tests.rs"]
mod tests;
