//! The numbers a CNC material gives a cutter (`specs/hhhm-cnc-materials` criteria 11, 13 to 15,
//! 17, 18, `adrs.md` MR3 to MR5): the feed-per-tooth window of the cutter's diameter, the pick of
//! the safe range, spindle speed, feed and plunge, the limits of the machine and the reasons.
//! Integers throughout; the only floating point step is the spindle speed, which needs pi.

use std::f64::consts::PI;

use crate::cutter_checks::grouped;
use crate::material::CncMaterial;
use crate::profile::CncValues;
use crate::tools::{Tool, ToolKind};
use crate::units::{FeedMmMin, FeedPerTooth, Rpm, SafeRange, Span, StepDown, ToolDiameter};

/// The low end of a cutter's feed-per-tooth window in thousandths of its diameter: 1.5 % (the
/// lowest that still makes a chip, Frage ak9h A).
pub const FZ_BAND_LOW_PER_MILLE: i64 = 15;
/// The high end in thousandths of the diameter: 3 % (what a small cutter takes without
/// breaking, Frage ak9h A).
pub const FZ_BAND_HIGH_PER_MILLE: i64 = 30;
/// The plunge in percent of the cutting feed (criterion 11 step 5).
pub const PLUNGE_PCT: u64 = 40;
/// A depth per pass of one half of the diameter, in percent (criterion 18, Frage 0twa A).
const STEP_DOWN_PCT: i64 = 50;

/// The feed-per-tooth window of one cutter in one material (criterion 17), in whole nanometres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FzWindow {
    /// The low end: the larger of the material's minimum and 1.5 % of the diameter.
    pub low_nm: i64,
    /// The high end: the smaller of the material's maximum and 3 % of the diameter.
    pub high_nm: i64,
    /// Whether the window differs from the material's range.
    pub by_diameter: bool,
}

/// The window of a cutter of diameter `d` in a material of feed range `fz` (criterion 17): both
/// ends are cut to the band of 1.5 % to 3 % of the diameter; where the low end would lie above
/// the high end the window is the single value at the high end.
#[must_use]
pub fn fz_window(fz: Span<FeedPerTooth>, d: ToolDiameter) -> FzWindow {
    // 1.5 % and 3 % of d in whole nm: d in um x 15 and x 30 (a um is 1 000 nm, 15 per mille).
    let d_um = d.um();
    let high = fz.max().nm().min(d_um * FZ_BAND_HIGH_PER_MILLE);
    let low = fz.min().nm().max(d_um * FZ_BAND_LOW_PER_MILLE).min(high);
    FzWindow {
        low_nm: low,
        high_nm: high,
        by_diameter: low != fz.min().nm() || high != fz.max().nm(),
    }
}

/// What the machine allows a calculated number (criteria 13, 14, finding 9).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MachineLimits {
    /// The lowest spindle speed.
    pub spindle_min: Rpm,
    /// The highest spindle speed; 0 means no spindle range is known and nothing is calculated.
    pub spindle_max: Rpm,
    /// The cutting feed limit: the lowest maximum rate of the axes the move uses.
    pub feed: FeedMmMin,
    /// The plunge limit: Z's maximum rate.
    pub plunge: FeedMmMin,
}

impl MachineLimits {
    /// The limits of a machine of `values`; `moves_z` says the operation moves Z while it cuts
    /// (a V-carve), so its feed is limited by Z as well.
    #[must_use]
    pub fn of(values: &CncValues, moves_z: bool) -> Self {
        let axes = if moves_z { 3 } else { 2 };
        let feed = values.max_rate[..axes]
            .iter()
            .copied()
            .fold(values.max_rate[0], |a, b| if b < a { b } else { a });
        Self {
            spindle_min: values.spindle_min,
            spindle_max: values.spindle_max,
            feed,
            plunge: values.max_rate[2],
        }
    }
}

/// Why a calculated number is not the plain pick (criteria 13, 14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// The spindle's range moved n and the cutting speed left the material's range.
    SpindleLimited {
        /// The cutting speed it really cuts at, whole m/min.
        actual_vc: u32,
        /// Whether it is above the range (the minimum raised n), else below.
        above: bool,
    },
    /// The machine's feed limit cut the feed.
    FeedLimited {
        /// The limit in whole mm/min.
        limit: u32,
    },
    /// The machine's Z rate cut the plunge.
    PlungeLimited {
        /// The limit in whole mm/min.
        limit: u32,
    },
    /// The feed limit left the feed per tooth under the window: rubbing and burning risk.
    Rubbing {
        /// The feed per tooth it really cuts at, hundredths of a nanometre.
        actual_fz_centi_nm: i64,
    },
}

/// The numbers a material gives one cutter on one machine at one safe-range position.
#[derive(Debug, Clone, PartialEq)]
pub struct Calculated {
    /// The picked cutting speed in hundredths of m/min.
    pub vc_centi: u32,
    /// The picked feed per tooth in hundredths of a nanometre.
    pub fz_centi_nm: i64,
    /// The window the pick lies in.
    pub window: FzWindow,
    /// The spindle speed, the S word, limited to the machine's range.
    pub rpm: Rpm,
    /// The cutting feed, limited to the machine's.
    pub feed: FeedMmMin,
    /// The plunge feed.
    pub plunge: FeedMmMin,
    /// The cutting speed it really cuts at, hundredths of m/min.
    pub actual_vc_centi: u32,
    /// The feed per tooth it really cuts at, hundredths of a nanometre.
    pub actual_fz_centi_nm: i64,
    /// Why the numbers are not the plain pick, in the order spindle, feed, plunge, rubbing.
    pub reasons: Vec<Reason>,
}

/// `n` as whole mm/min, half up from `numerator / 100_000_000`.
fn feed_of(n: u64, flutes: u64, fz_centi_nm: u64) -> u64 {
    (n * flutes * fz_centi_nm + 50_000_000) / 100_000_000
}

fn rate(mm_min: u64) -> FeedMmMin {
    // invariant: callers keep it within 1 to the limit, which is at most 50 000
    #[allow(clippy::cast_precision_loss)]
    FeedMmMin::new(mm_min.clamp(1, 50_000) as f64).unwrap_or_else(|| unreachable!())
}

/// What `calculate` found, for the reasons.
struct Facts<'a> {
    material: &'a CncMaterial,
    window: FzWindow,
    n: u64,
    n_raw: u64,
    z: u64,
    vf: u64,
    actual_vc_centi: u32,
    actual_fz_centi_nm: i64,
    /// The feed limit when it cut the feed.
    feed_limit: Option<u64>,
    /// The plunge limit when it cut the plunge.
    plunge_limit: Option<u64>,
}

/// The reasons of a calculation in the order spindle, feed, plunge, rubbing (criteria 13, 14).
fn reasons_of(f: &Facts<'_>) -> Vec<Reason> {
    let mut reasons = Vec::new();
    let cutting = f.material.cutting;
    if f.n != f.n_raw {
        let actual_vc = (f.actual_vc_centi + 50) / 100;
        let outside = actual_vc < u32::from(cutting.min().get())
            || actual_vc > u32::from(cutting.max().get());
        if outside {
            reasons.push(Reason::SpindleLimited {
                actual_vc,
                above: f.n > f.n_raw,
            });
        }
    }
    let limit = |l: u64| u32::try_from(l).unwrap_or(u32::MAX);
    if let Some(l) = f.feed_limit {
        reasons.push(Reason::FeedLimited { limit: limit(l) });
    }
    if let Some(l) = f.plunge_limit {
        reasons.push(Reason::PlungeLimited { limit: limit(l) });
    }
    if f.feed_limit.is_some()
        && i128::from(f.vf) * 100_000_000
            < i128::from(f.window.low_nm) * 100 * i128::from(f.n) * i128::from(f.z)
    {
        reasons.push(Reason::Rubbing {
            actual_fz_centi_nm: f.actual_fz_centi_nm,
        });
    }
    reasons
}

/// The numbers `material` gives `tool` on a machine of `limits` at the position `p` (criterion
/// 11): the pick of both ranges, the spindle speed `n = v_c x 1000 / (pi x d)` limited to the
/// spindle's range, the feed `v_f = n x z x f_z` with the limited n and limited to the machine's,
/// the plunge of 40 % of the feed (a drill's feed is its plunge) and the actual numbers. `None`
/// while the spindle maximum is 0.
#[must_use]
pub fn calculate(
    material: &CncMaterial,
    tool: &Tool,
    limits: &MachineLimits,
    p: SafeRange,
) -> Option<Calculated> {
    if limits.spindle_max.get() == 0 {
        return None;
    }
    let (cutting, fz) = (material.cutting, material.fz);
    let window = fz_window(fz, tool.diameter);
    let p = i64::from(p.get());
    let (vc_min, vc_max) = (
        i64::from(cutting.min().get()),
        i64::from(cutting.max().get()),
    );
    let vc_centi = vc_min * 100 + p * (vc_max - vc_min);
    let fz_centi_nm = window.low_nm * 100 + p * (window.high_nm - window.low_nm);
    let d_um = tool.diameter.um();
    // The one floating point step: n = v_c x 1000 / (pi x d), v_c in hundredths, d in um.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    // invariant: positive and finite; saturates far above the spindle's range
    let n_raw = (vc_centi as f64 * 10_000.0 / (PI * d_um as f64)).round() as u64;
    let n = n_raw.clamp(
        u64::from(limits.spindle_min.get()),
        u64::from(limits.spindle_max.get()),
    );
    let rpm = Rpm::new(n)?;
    let z = u64::from(tool.flutes.get());
    // invariant: the pick lies within the window, which is positive
    let fz_u = u64::try_from(fz_centi_nm).unwrap_or(0);
    let drill = tool.kind == ToolKind::Drill;
    let vf_raw = feed_of(n, z, fz_u).max(1);
    let floor = |limit: FeedMmMin| {
        // invariant: a feed lies within 1 to 50 000
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = limit.get().floor() as u64;
        whole
    };
    // A drill moves only along Z: its feed is its plunge and only Z's rate limits it.
    let feed_limit = floor(limits.feed);
    let vf = if drill {
        vf_raw
    } else {
        vf_raw.min(feed_limit)
    };
    let feed_limited = !drill && vf_raw > feed_limit;
    let plunge_raw = if drill {
        vf
    } else {
        (vf * PLUNGE_PCT + 50) / 100
    }
    .max(1);
    let plunge_limit = floor(limits.plunge);
    let plunge = plunge_raw.min(plunge_limit);
    let n_signed = i64::try_from(n).unwrap_or(0);
    let actual_vc_centi = {
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        // invariant: n at most 100 000, d at most 25 000 um
        let centi = (n as f64 * PI * d_um as f64 / 10_000.0).round() as u32;
        centi
    };
    let actual_fz_centi_nm = {
        // v_f x 10^8 / (n x z), half up.
        let per_turn = i128::from(vf) * 100_000_000;
        let teeth = i128::from(n_signed) * i128::from(z);
        i64::try_from((per_turn * 2 + teeth) / (teeth * 2)).unwrap_or(i64::MAX)
    };
    let reasons = reasons_of(&Facts {
        material,
        window,
        n,
        n_raw,
        z,
        vf,
        actual_vc_centi,
        actual_fz_centi_nm,
        feed_limit: feed_limited.then_some(feed_limit),
        plunge_limit: (plunge_raw > plunge_limit).then_some(plunge_limit),
    });
    Some(Calculated {
        vc_centi: u32::try_from(vc_centi).unwrap_or(u32::MAX),
        fz_centi_nm,
        window,
        rpm,
        feed: rate(vf),
        plunge: rate(plunge),
        actual_vc_centi,
        actual_fz_centi_nm,
        reasons,
    })
}

/// A feed per tooth in hundredths of a nanometre as mm with three decimals, half up: "0.042".
#[must_use]
pub fn fz_text(centi_nm: i64) -> String {
    let um = (centi_nm + 50_000) / 100_000;
    format!("{}.{:03}", um / 1_000, um % 1_000)
}

/// A feed per tooth in whole nanometres as mm with three decimals, half up: "0.095".
#[must_use]
pub fn fz_nm_text(nm: i64) -> String {
    fz_text(nm * 100)
}

/// A cutting speed in hundredths of m/min as whole m/min, half up: 31 250 as "313".
#[must_use]
pub fn vc_text(centi: u32) -> String {
    ((centi + 50) / 100).to_string()
}

/// The one short line of a reason, at most 70 characters (criteria 13, 14, finding 9).
#[must_use]
pub fn reason_text(reason: &Reason) -> String {
    match reason {
        Reason::SpindleLimited { actual_vc, above } => format!(
            "Spindle-limited: cutting speed {actual_vc} m/min, {} the material's range.",
            if *above { "above" } else { "below" }
        ),
        Reason::FeedLimited { limit } => {
            format!("Feed-limited: machine allows {} mm/min.", grouped(*limit))
        }
        Reason::PlungeLimited { limit } => {
            format!("Plunge-limited: Z allows {} mm/min.", grouped(*limit))
        }
        Reason::Rubbing { actual_fz_centi_nm } => format!(
            "Feed per tooth {} mm is under the window: rubbing and burning risk.",
            fz_text(*actual_fz_centi_nm)
        ),
    }
}

/// The depth per pass a cutter takes when none is typed (criterion 18): half its diameter in
/// whole micrometres, half up, at least the smallest step-down.
#[must_use]
pub fn default_step_down(d: ToolDiameter) -> StepDown {
    let um = ((d.um() * STEP_DOWN_PCT + 50) / 100).max(100);
    #[allow(clippy::cast_precision_loss)] // invariant: at most 12 500 um
    StepDown::new(um as f64 / 1_000.0).unwrap_or_else(|| unreachable!())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::{CuttingSpeed, Flutes};

    /// A material of the given cutting-speed and feed-per-tooth (um) ranges.
    fn mat(vc: (u64, u64), fz_um: (u64, u64)) -> CncMaterial {
        let mut m = CncMaterial::new("m", "M", 0);
        m.cutting = Span::new(
            CuttingSpeed::new(vc.0).unwrap(),
            CuttingSpeed::new(vc.1).unwrap(),
        )
        .unwrap();
        m.fz = Span::new(
            FeedPerTooth::from_um(fz_um.0).unwrap(),
            FeedPerTooth::from_um(fz_um.1).unwrap(),
        )
        .unwrap();
        m
    }

    fn mdf() -> CncMaterial {
        mat((250, 500), (50, 600))
    }
    fn acrylic() -> CncMaterial {
        mat((200, 500), (30, 100))
    }
    fn hardwood() -> CncMaterial {
        mat((200, 450), (20, 90))
    }
    fn stainless() -> CncMaterial {
        mat((40, 80), (10, 30))
    }

    fn cutter(d: f64, z: u64) -> Tool {
        let mut t = Tool::new_of(ToolKind::Flat, "t");
        t.diameter = ToolDiameter::new(d).unwrap();
        t.flutes = Flutes::new(z).unwrap();
        t
    }

    /// The customer's mill, 2,000 to 24,000 rpm, no feed limit.
    fn mill() -> MachineLimits {
        MachineLimits {
            spindle_min: Rpm::new(2_000).unwrap(),
            spindle_max: Rpm::new(24_000).unwrap(),
            feed: FeedMmMin::new(50_000.0).unwrap(),
            plunge: FeedMmMin::new(50_000.0).unwrap(),
        }
    }

    fn run(m: &CncMaterial, d: f64, z: u64, limits: &MachineLimits, p: u64) -> Calculated {
        calculate(m, &cutter(d, z), limits, SafeRange::new(p).unwrap()).unwrap()
    }

    /// Criterion 15: the five worked rows at 25 %, and the 25 mm edge of finding 2.
    #[test]
    fn c15_the_worked_examples() {
        // (material, d, z, n, v_f, plunge, actual v_c, reasons)
        let cases = [
            (
                mdf(),
                3.175,
                2,
                24_000,
                2_943,
                1_177,
                239,
                vec!["Spindle-limited: cutting speed 239 m/min, below the material's range."],
            ),
            (mdf(), 6.0, 1, 16_579, 1_865, 746, 313, vec![]),
            (acrylic(), 3.175, 2, 24_000, 2_858, 1_143, 239, vec![]),
            (acrylic(), 6.0, 1, 14_589, 1_349, 540, 275, vec![]),
            (
                stainless(),
                25.0,
                2,
                2_000,
                120,
                48,
                157,
                vec!["Spindle-limited: cutting speed 157 m/min, above the material's range."],
            ),
        ];
        for (m, d, z, n, vf, plunge, vc, reasons) in cases {
            let c = run(&m, d, z, &mill(), 25);
            let got: Vec<String> = c.reasons.iter().map(reason_text).collect();
            assert_eq!(
                (
                    c.rpm.get(),
                    c.feed.get(),
                    c.plunge.get(),
                    (c.actual_vc_centi + 50) / 100,
                    got
                ),
                (
                    n,
                    f64::from(vf),
                    f64::from(plunge),
                    vc,
                    reasons.iter().map(|r| (*r).to_owned()).collect()
                ),
                "{} {d} mm z {z}",
                m.name
            );
        }
        // The same mill feed-limited to 2,000 mm/min: the first row's feed falls to 0.0417 mm per
        // tooth, under the window's 0.050: three reasons.
        let limited = MachineLimits {
            feed: FeedMmMin::new(2_000.0).unwrap(),
            ..mill()
        };
        let c = run(&mdf(), 3.175, 2, &limited, 25);
        let lines: Vec<String> = c.reasons.iter().map(reason_text).collect();
        assert_eq!(
            (c.feed.get(), c.plunge.get(), fz_text(c.actual_fz_centi_nm)),
            (2_000.0, 800.0, "0.042".to_owned())
        );
        assert_eq!(
            lines,
            [
                "Spindle-limited: cutting speed 239 m/min, below the material's range.",
                "Feed-limited: machine allows 2,000 mm/min.",
                "Feed per tooth 0.042 mm is under the window: rubbing and burning risk."
            ]
        );
    }

    /// Criterion 11: the window, the pick and the chain of roundings of the first row, and the
    /// Acrylic 3.175 mm row whose feed is exactly 2,857.5 and rounds half up: the regression pin.
    #[test]
    fn c11_the_pick_the_window_and_the_roundings() {
        let c = run(&mdf(), 3.175, 2, &mill(), 25);
        assert_eq!((c.window.low_nm, c.window.high_nm), (50_000, 95_250));
        assert_eq!((c.vc_centi, c.fz_centi_nm), (31_250, 6_131_250));
        let a = run(&acrylic(), 3.175, 2, &mill(), 25);
        assert_eq!((a.window.low_nm, a.window.high_nm), (47_625, 95_250));
        assert_eq!(a.fz_centi_nm, 5_953_125);
        assert_eq!(
            24_000_u64 * 2 * 5_953_125,
            285_750_000_000,
            "2,857.5 mm/min exactly"
        );
        assert_eq!(
            a.feed.get(),
            2_858.0,
            "half up, not 2,857 as a double would give"
        );
        // A reason is the plain pick when nothing limits.
        assert_eq!(run(&mdf(), 6.0, 1, &mill(), 25).reasons, []);
    }

    /// Criterion 17: the window table, every cell.
    #[test]
    fn c17_the_window_table() {
        // d, MDF window (mm) and pick, Hardwood window and pick, at 25 %.
        let table = [
            (1.0, "0.030", "0.030", "0.0300", "0.020", "0.030", "0.0225"),
            (
                3.175, "0.050", "0.0953", "0.0613", "0.0476", "0.0900", "0.0582",
            ),
            (6.0, "0.090", "0.180", "0.1125", "0.090", "0.090", "0.0900"),
            (8.0, "0.120", "0.240", "0.1500", "0.090", "0.090", "0.0900"),
            (12.0, "0.180", "0.360", "0.2250", "0.090", "0.090", "0.0900"),
        ];
        // Four decimals of mm from whole nanometres, half up.
        let mm = |nm: i64| {
            let tenth_um = (nm + 50) / 100;
            format!("{}.{:04}", tenth_um / 10_000, tenth_um % 10_000)
        };
        let four = |s: &str| s.to_owned();
        for (d, lo, hi, pick, hlo, hhi, hpick) in table {
            let m = run(&mdf(), d, 2, &mill(), 25);
            assert_eq!(
                (
                    mm(m.window.low_nm),
                    mm(m.window.high_nm),
                    mm(m.fz_centi_nm / 100)
                ),
                (
                    four(&format!("{lo:0<6}")),
                    four(&format!("{hi:0<6}")),
                    four(pick)
                ),
                "MDF {d}"
            );
            let h = run(&hardwood(), d, 2, &mill(), 25);
            assert_eq!(
                (
                    mm(h.window.low_nm),
                    mm(h.window.high_nm),
                    mm(h.fz_centi_nm / 100)
                ),
                (
                    four(&format!("{hlo:0<6}")),
                    four(&format!("{hhi:0<6}")),
                    four(hpick)
                ),
                "Hardwood {d}"
            );
        }
        // by_diameter is true when the window differs from the material's range.
        assert!(fz_window(mdf().fz, ToolDiameter::new(6.0).unwrap()).by_diameter);
        assert!(!fz_window(mat((1, 2), (90, 180)).fz, ToolDiameter::new(6.0).unwrap()).by_diameter);
    }

    /// Criteria 11, 17: 0 % and 100 % give the ends of the window and of the cutting speed.
    #[test]
    fn c11_the_ends_of_the_slider() {
        let wide = MachineLimits {
            spindle_min: Rpm::new(0).unwrap(),
            spindle_max: Rpm::new(100_000).unwrap(),
            ..mill()
        };
        let low = run(&mdf(), 6.0, 1, &wide, 0);
        assert_eq!(
            (low.vc_centi, low.fz_centi_nm, low.rpm.get(), low.feed.get()),
            (25_000, 9_000_000, 13_263, 1_194.0)
        );
        let high = run(&mdf(), 6.0, 1, &wide, 100);
        assert_eq!(
            (
                high.vc_centi,
                high.fz_centi_nm,
                high.rpm.get(),
                high.feed.get()
            ),
            (50_000, 18_000_000, 26_526, 4_775.0)
        );
    }

    /// Criterion 11 edges: a spindle minimum of 0 and a maximum equal to the minimum are accepted,
    /// no spindle gives no numbers, the feed never falls below 1 mm/min.
    #[test]
    fn c11_edges_of_the_limits() {
        let flat = MachineLimits {
            spindle_min: Rpm::new(10_000).unwrap(),
            spindle_max: Rpm::new(10_000).unwrap(),
            ..mill()
        };
        assert_eq!(run(&mdf(), 6.0, 1, &flat, 25).rpm.get(), 10_000);
        let none = MachineLimits {
            spindle_min: Rpm::new(0).unwrap(),
            spindle_max: Rpm::new(0).unwrap(),
            ..mill()
        };
        assert_eq!(
            calculate(&mdf(), &cutter(6.0, 1), &none, SafeRange::DEFAULT),
            None
        );
        let slow = MachineLimits {
            spindle_min: Rpm::new(0).unwrap(),
            spindle_max: Rpm::new(13).unwrap(),
            ..mill()
        };
        let c = run(&stainless(), 25.0, 1, &slow, 25);
        assert_eq!(
            (c.rpm.get(), c.feed.get()),
            (13, 1.0),
            "0.39 mm/min rounds to 0, the floor is 1"
        );
    }

    /// Finding 8 and 9: a drill's feed is its plunge, limited by Z; a plunge above Z's rate is
    /// limited with its line.
    #[test]
    fn c14_a_drill_plunges_at_its_feed_and_z_limits_the_plunge() {
        let mut drill = Tool::new_of(ToolKind::Drill, "d");
        drill.diameter = ToolDiameter::new(3.0).unwrap();
        let c = calculate(&mdf(), &drill, &mill(), SafeRange::DEFAULT).unwrap();
        assert_eq!(c.plunge, c.feed, "a drill's feed is its plunge");
        let z = MachineLimits {
            plunge: FeedMmMin::new(500.0).unwrap(),
            ..mill()
        };
        let c = run(&mdf(), 6.0, 1, &z, 25);
        assert_eq!((c.feed.get(), c.plunge.get()), (1_865.0, 500.0));
        assert_eq!(
            c.reasons.iter().map(reason_text).collect::<Vec<_>>(),
            ["Plunge-limited: Z allows 500 mm/min."]
        );
    }

    /// Criterion 18: half the diameter, half up in um, at least 0.1 mm.
    #[test]
    fn c18_the_default_depth_per_pass_is_half_the_diameter() {
        let step = |d: f64| default_step_down(ToolDiameter::new(d).unwrap()).get();
        assert_eq!(
            (step(3.175), step(6.0), step(0.1), step(25.0)),
            (1.588, 3.0, 0.1, 12.5)
        );
    }

    /// Criteria 13, 14: every reason line is at most 70 characters, also at its longest.
    #[test]
    fn c13_c14_the_reason_lines_fit_seventy_characters() {
        let lines = [
            reason_text(&Reason::SpindleLimited {
                actual_vc: 2_000,
                above: true,
            }),
            reason_text(&Reason::FeedLimited { limit: 50_000 }),
            reason_text(&Reason::PlungeLimited { limit: 50_000 }),
            reason_text(&Reason::Rubbing {
                actual_fz_centi_nm: 4_166_667,
            }),
        ];
        for line in &lines {
            assert!(line.chars().count() <= 70, "{line}");
        }
        assert_eq!(lines[3].chars().count(), 70);
        assert_eq!(vc_text(31_250), "313");
        assert_eq!(fz_nm_text(95_250), "0.095");
    }
}
