//! The Z and margin fields of a `CutcutGo` machine (`specs/0159-cutting-plotter` criterion 84,
//! `adrs.md` PL28).

/// The Z and margin fields of a `CutcutGo` machine (criterion 84): Tool up Z and Tool down Z
/// (-50 to 50 mm, down below up), Z feed (1 to 1500 mm/min) and Left margin (0 to 100 mm), the
/// lengths in whole µm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CutcutgoSettings {
    tool_up_um: i32,
    tool_down_um: i32,
    z_feed: u16,
    left_margin_um: i32,
}

impl CutcutgoSettings {
    /// The defaults: up 0 mm, down -10 mm, 10 mm/min, margin 40 mm (`CutcutGo`'s `InkCut`
    /// example and its advised left margin).
    pub const DEFAULT: Self = Self {
        tool_up_um: 0,
        tool_down_um: -10_000,
        z_feed: 10,
        left_margin_um: 40_000,
    };
    /// The Z range of Tool up and Tool down, in mm.
    pub const Z_RANGE_MM: (f64, f64) = (-50.0, 50.0);
    /// The highest Z feed in mm/min (`CutcutGo`'s GRBL max rate).
    pub const MAX_Z_FEED: u16 = 1_500;
    /// The highest Left margin in mm.
    pub const MAX_MARGIN_MM: f64 = 100.0;

    /// The settings of mm values when each is in its range and Tool down Z is below Tool up Z.
    #[must_use]
    pub fn new(up_mm: f64, down_mm: f64, z_feed: u64, margin_mm: f64) -> Option<Self> {
        let um = |mm: f64, lo: f64, hi: f64| {
            // invariant: a finite value within ±100 mm is far inside i32 µm
            #[allow(clippy::cast_possible_truncation)]
            (mm.is_finite() && (lo..=hi).contains(&mm)).then(|| (mm * 1000.0).round() as i32)
        };
        let (lo, hi) = Self::Z_RANGE_MM;
        let up = um(up_mm, lo, hi)?;
        let down = um(down_mm, lo, hi)?;
        let margin = um(margin_mm, 0.0, Self::MAX_MARGIN_MM)?;
        let z_feed = u16::try_from(z_feed)
            .ok()
            .filter(|f| (1..=Self::MAX_Z_FEED).contains(f))?;
        (down < up).then_some(Self {
            tool_up_um: up,
            tool_down_um: down,
            z_feed,
            left_margin_um: margin,
        })
    }

    /// Tool up Z in µm.
    #[must_use]
    pub const fn tool_up_um(self) -> i64 {
        self.tool_up_um as i64
    }

    /// Tool down Z in µm.
    #[must_use]
    pub const fn tool_down_um(self) -> i64 {
        self.tool_down_um as i64
    }

    /// The Z feed in mm/min.
    #[must_use]
    pub const fn z_feed(self) -> u16 {
        self.z_feed
    }

    /// The Left margin in µm.
    #[must_use]
    pub const fn left_margin_um(self) -> i64 {
        self.left_margin_um as i64
    }

    /// Tool up Z in mm.
    #[must_use]
    pub fn tool_up_mm(self) -> f64 {
        f64::from(self.tool_up_um) / 1000.0
    }

    /// Tool down Z in mm.
    #[must_use]
    pub fn tool_down_mm(self) -> f64 {
        f64::from(self.tool_down_um) / 1000.0
    }

    /// The Left margin in mm.
    #[must_use]
    pub fn left_margin_mm(self) -> f64 {
        f64::from(self.left_margin_um) / 1000.0
    }
}
