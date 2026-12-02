// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/elements/element.py` (`get_param`, `get_boolean_param`,
// `get_float_param`, `get_int_param`, `get_multiple_float_param`, `get_multiple_int_param`,
// `get_split_float_param`) and the `@param` defaults of `lib/elements/satin_column/
// satin_column.py`, `lib/elements/fill_stitch.py` and `lib/elements/stroke.py`
// (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! An element's `inkstitch:*` parameters, parsed as upstream parses them, with upstream's
//! defaults, in millimetres (upstream converts `_mm` values to pixels; this port keeps mm).

use std::collections::BTreeMap;

/// One SVG pixel in mm (upstream's minimums are in pixels).
const PX: f64 = 25.4 / 96.0;

/// An element's parameters by name, values as written.
#[derive(Debug, Clone, Copy)]
pub struct Params<'a>(pub &'a BTreeMap<String, String>);

impl Params<'_> {
    /// The trimmed value, `None` when absent or empty (upstream `get_param`).
    fn text(&self, id: &str) -> Option<&str> {
        self.0.get(id).map(|v| v.trim()).filter(|v| !v.is_empty())
    }

    /// `yes`, `y`, `true`, `t` or `1` in any case (upstream `get_boolean_param`).
    #[must_use]
    pub fn boolean(&self, id: &str, default: bool) -> bool {
        self.text(id).map_or(default, |v| {
            matches!(
                v.to_ascii_lowercase().as_str(),
                "yes" | "y" | "true" | "t" | "1"
            )
        })
    }

    /// A float, `default` when absent or not a number (upstream `get_float_param`).
    #[must_use]
    pub fn float(&self, id: &str, default: f64) -> f64 {
        self.text(id)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(default)
    }

    /// An integer, `default` when absent or not an integer (upstream `get_int_param`).
    #[must_use]
    pub fn int(&self, id: &str, default: i64) -> i64 {
        self.text(id)
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(default)
    }

    /// The first of a space-separated list of floats (upstream `get_multiple_float_param`,
    /// whose first value Curvyo uses).
    #[must_use]
    pub fn first_float(&self, id: &str, default: f64) -> f64 {
        self.text(id)
            .and_then(|v| v.split(' ').find(|p| !p.is_empty()))
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(default)
    }

    /// Two floats, one value standing for both (upstream `get_split_float_param`).
    #[must_use]
    pub fn split_float(&self, id: &str, default: (f64, f64)) -> (f64, f64) {
        let Some(text) = self.text(id) else {
            return default;
        };
        let values: Vec<f64> = text
            .split([' ', ','])
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.parse().ok())
            .filter(|v: &f64| v.is_finite())
            .collect();
        match values.as_slice() {
            [one] => (*one, *one),
            [a, b, ..] => (*a, *b),
            [] => default,
        }
    }
}

/// A satin column's numbers (upstream `SatinColumn`'s parameters).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SatinParams {
    /// `zigzag_spacing_mm`, default 0.4, at least 0.01.
    pub zigzag_spacing_mm: f64,
    /// `pull_compensation_mm`, the first side's value, default 0.
    pub pull_compensation_mm: f64,
    /// `short_stitch_inset` as a fraction, default 15 %, at most 0.5.
    pub short_stitch_inset: f64,
    /// `short_stitch_distance_mm`, default 0.25.
    pub short_stitch_distance_mm: f64,
    /// `center_walk_underlay`, with its stitch length (default 3) and repeats (default 2).
    pub centre_walk: Option<(f64, i64)>,
    /// `contour_underlay`, with its stitch length (default 3) and inset (default 0.4).
    pub contour: Option<(f64, f64)>,
    /// `zigzag_underlay`, with its spacing (default 3) and inset (default half the contour's).
    pub zigzag: Option<(f64, f64)>,
}

impl SatinParams {
    /// Reads `params`.
    #[must_use]
    pub fn read(params: Params<'_>) -> Self {
        let contour_inset = params
            .split_float("contour_underlay_inset_mm", (0.4, 0.4))
            .0;
        Self {
            zigzag_spacing_mm: params.float("zigzag_spacing_mm", 0.4).max(0.01),
            pull_compensation_mm: params.split_float("pull_compensation_mm", (0.0, 0.0)).0,
            short_stitch_inset: (params.first_float("short_stitch_inset", 15.0) / 100.0).min(0.5),
            short_stitch_distance_mm: params.float("short_stitch_distance_mm", 0.25),
            centre_walk: params.boolean("center_walk_underlay", false).then(|| {
                (
                    params
                        .float("center_walk_underlay_stitch_length_mm", 3.0)
                        .max(0.01),
                    params.int("center_walk_underlay_repeats", 2).max(1),
                )
            }),
            contour: params.boolean("contour_underlay", false).then(|| {
                (
                    params
                        .float("contour_underlay_stitch_length_mm", 3.0)
                        .max(0.01),
                    contour_inset,
                )
            }),
            zigzag: params.boolean("zigzag_underlay", false).then(|| {
                (
                    params.float("zigzag_underlay_spacing_mm", 3.0).max(0.01),
                    params
                        .split_float(
                            "zigzag_underlay_inset_mm",
                            (contour_inset / 2.0, contour_inset / 2.0),
                        )
                        .0,
                )
            }),
        }
    }
}

/// A fill's numbers (upstream `FillStitch`'s tatami parameters).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FillParams {
    /// `angle` in degrees, default 0.
    pub angle_deg: f64,
    /// `row_spacing_mm`, default 0.25, at least 0.1 px.
    pub row_spacing_mm: f64,
    /// `max_stitch_length_mm`, default 4, at least 0.1 px.
    pub max_stitch_length_mm: f64,
    /// `staggers`, default 4.
    pub staggers: i64,
    /// `fill_underlay` (default on) with its angle in degrees (default the fill's plus 90),
    /// row spacing (default three rows) and longest stitch (default the fill's).
    pub underlay: Option<(f64, f64, f64)>,
}

impl FillParams {
    /// Reads `params`.
    #[must_use]
    pub fn read(params: Params<'_>) -> Self {
        let angle_deg = params.float("angle", 0.0);
        let row_spacing_mm = params.float("row_spacing_mm", 0.25).max(0.1 * PX);
        let max_stitch_length_mm = params.float("max_stitch_length_mm", 4.0).max(0.1 * PX);
        let underlay = params.boolean("fill_underlay", true).then(|| {
            let spacing = params.float("fill_underlay_row_spacing_mm", 0.0);
            let longest = params.float("fill_underlay_max_stitch_length_mm", 0.0);
            (
                params.first_float("fill_underlay_angle", angle_deg + 90.0),
                if spacing > 0.0 {
                    spacing
                } else {
                    row_spacing_mm * 3.0
                },
                if longest > 0.0 {
                    longest
                } else {
                    max_stitch_length_mm
                },
            )
        });
        Self {
            angle_deg,
            row_spacing_mm,
            max_stitch_length_mm,
            staggers: params.int("staggers", 4),
            underlay,
        }
    }
}

/// A running stitch's numbers (upstream `Stroke`'s parameters).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunParams {
    /// `running_stitch_length_mm`, its first value, default 2.5, at least 0.01.
    pub stitch_length_mm: f64,
    /// `repeats`, default 1, at least 1.
    pub repeats: i64,
    /// `bean_stitch_repeats`, its first value, default 0.
    pub bean_repeats: i64,
}

impl RunParams {
    /// Reads `params`.
    #[must_use]
    pub fn read(params: Params<'_>) -> Self {
        #[allow(clippy::cast_possible_truncation)]
        // invariant: a finite float read as a whole number of repeats, clamped by the caller
        let bean = params.first_float("bean_stitch_repeats", 0.0).trunc() as i64;
        Self {
            stitch_length_mm: params
                .first_float("running_stitch_length_mm", 2.5)
                .max(0.01),
            repeats: params.int("repeats", 1).max(1),
            bean_repeats: bean.max(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn absent_and_bad_values_take_upstream_defaults() {
        let empty = map(&[]);
        let satin = SatinParams::read(Params(&empty));
        assert_eq!(satin.zigzag_spacing_mm, 0.4);
        assert_eq!(satin.centre_walk, None);
        let fill = FillParams::read(Params(&empty));
        assert_eq!(fill.row_spacing_mm, 0.25);
        assert_eq!(fill.underlay, Some((90.0, 0.75, 4.0)));
        let run = RunParams::read(Params(&map(&[
            ("repeats", "x"),
            ("running_stitch_length_mm", " "),
        ])));
        assert_eq!((run.stitch_length_mm, run.repeats), (2.5, 1));
    }

    #[test]
    fn written_values_parse_as_upstream() {
        let p = map(&[
            ("center_walk_underlay", "True"),
            ("zigzag_spacing_mm", "0.35"),
            ("pull_compensation_mm", "0.2 0.1"),
            ("fill_underlay", "false"),
            ("running_stitch_length_mm", "1.5 2"),
            ("repeats", "3"),
        ]);
        let satin = SatinParams::read(Params(&p));
        assert_eq!(satin.zigzag_spacing_mm, 0.35);
        assert_eq!(satin.pull_compensation_mm, 0.2);
        assert_eq!(satin.centre_walk, Some((3.0, 2)));
        assert_eq!(FillParams::read(Params(&p)).underlay, None);
        let run = RunParams::read(Params(&p));
        assert_eq!((run.stitch_length_mm, run.repeats), (1.5, 3));
    }
}
