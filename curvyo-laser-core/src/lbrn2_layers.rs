//! The layers of a `.lbrn2` file and the operation each becomes (criteria 14 to 16 and 18,
//! `plan.md` R2 and R3): mode to kind, speed, power and passes clamped to the machine.

use curvyo_document_core::Length;
use roxmltree::Node;

use super::xml::number;
use crate::machine_profile::FeedRate;
use crate::material::{Interval, Passes, PowerPercent, Settings};
use crate::operation_kind::OperationKind;
use crate::operation_options::{OperationOptions, ScanAngle};
use crate::operation_settings::StoredSettings;

/// A layer's mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LbrnMode {
    /// `Cut`: every outline as a line.
    Line,
    /// `Scan`: closed areas filled.
    Fill,
    /// `Offset Fill`: read as Fill.
    OffsetFill,
    /// `Image`: bitmaps (slice 3).
    Image,
}

/// One `CutSetting`, numbers as written.
#[derive(Debug, Clone, PartialEq)]
pub struct LbrnLayer {
    /// The index shapes name in `CutIndex`.
    pub index: u8,
    /// The layer's own name, when it has one.
    pub name: Option<String>,
    /// The mode.
    pub mode: LbrnMode,
    /// The speed in mm/s.
    pub speed_mm_s: f64,
    /// The power in percent.
    pub max_power: f64,
    /// The lowest power in percent.
    pub min_power: f64,
    /// The passes.
    pub passes: u32,
    /// The line interval of a fill, when written.
    pub interval: Option<Length>,
    /// The scan angle in degrees.
    pub angle_deg: f64,
    /// Whether a fill scans both ways.
    pub bidir: bool,
    /// Whether the layer runs (`Output` on and not hidden).
    pub output: bool,
}

impl LbrnLayer {
    /// The layer a shape names without a `CutSetting`: Line, 100 mm/s, 20 %, one pass
    /// (Proposal, `plan.md` R2).
    #[must_use]
    pub fn unnamed(index: u8) -> Self {
        Self {
            index,
            name: None,
            mode: LbrnMode::Line,
            speed_mm_s: 100.0,
            max_power: 20.0,
            min_power: 0.0,
            passes: 1,
            interval: None,
            angle_deg: 0.0,
            bidir: true,
            output: true,
        }
    }

    /// The name of its operation: its own, else "C03".
    #[must_use]
    pub fn label(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| format!("C{:02}", self.index))
    }
}

/// A `CutSetting` element as a layer; `None` without a readable `index`.
pub(super) fn read_layer(node: Node<'_, '_>) -> Option<LbrnLayer> {
    let value = |name: &str| {
        node.children()
            .find(|c| c.is_element() && c.tag_name().name() == name)
            .and_then(|c| c.attribute("Value"))
    };
    let num = |name: &str| value(name).and_then(number);
    let flag = |name: &str| value(name).map(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    let index = value("index")?.trim().parse::<u8>().ok()?;
    let image = node.tag_name().name() == "CutSetting_Img";
    let mode = match node.attribute("type").unwrap_or_default() {
        _ if image => LbrnMode::Image,
        "Scan" => LbrnMode::Fill,
        "Offset Fill" | "OffsetFill" => LbrnMode::OffsetFill,
        "Image" => LbrnMode::Image,
        _ => LbrnMode::Line,
    };
    let base = LbrnLayer::unnamed(index);
    Some(LbrnLayer {
        index,
        name: value("name")
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_owned),
        mode,
        speed_mm_s: num("speed").unwrap_or(base.speed_mm_s),
        max_power: num("maxPower").unwrap_or(base.max_power),
        min_power: num("minPower").unwrap_or(base.min_power),
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // clamped to 0 to 1,000 first
        passes: num("numPasses").map_or(1, |p| p.clamp(0.0, 1000.0).round() as u32),
        interval: num("interval")
            .filter(|v| *v > 0.0)
            .map(Length::from_mm),
        angle_deg: num("angle").unwrap_or(0.0),
        bidir: flag("bidir").unwrap_or(true),
        output: flag("output").unwrap_or(true) && !flag("hide").unwrap_or(false),
    })
}

/// The operation a layer becomes.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerOperation {
    /// Its kind; `None` for an Image layer, which makes no operation before slice 3.
    pub kind: Option<OperationKind>,
    /// Its name.
    pub name: String,
    /// Its own numbers, linked to no material (`specs/0150`).
    pub settings: StoredSettings,
    /// Its options: the fill's scan angle and direction.
    pub options: OperationOptions,
    /// Whether its Output is on.
    pub output: bool,
    /// What the report says about it.
    pub notes: LayerNotes,
}

/// What the report of an import says about one layer's operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayerNotes {
    /// A speed, power, pass count or interval was limited to what the machine takes.
    pub clamped: bool,
    /// A lowest power was dropped (the operation has none).
    pub min_power_dropped: bool,
    /// The layer was an Offset Fill read as Fill.
    pub offset_fill: bool,
}

/// The operation of `layer` on a machine of `max_feed` (criteria 14 to 16, 18): Line is Cut, or
/// Score when the name says so; Fill and Offset Fill are Engrave with the interval and angle;
/// speed in mm/min, power and passes each clamped to the machine's range.
#[must_use]
pub fn layer_operation(layer: &LbrnLayer, max_feed: FeedRate) -> LayerOperation {
    let named_score = layer.label().to_lowercase().contains("score");
    let kind = match layer.mode {
        LbrnMode::Line if named_score => Some(OperationKind::Score),
        LbrnMode::Line => Some(OperationKind::Cut),
        LbrnMode::Fill | LbrnMode::OffsetFill => Some(OperationKind::Engrave),
        LbrnMode::Image => None,
    };
    let (power, power_clamped) = clamp_power(layer.max_power);
    let (speed, speed_clamped) = clamp_speed(layer.speed_mm_s, max_feed);
    let passes = Passes::new(u64::from(layer.passes.clamp(1, u32::from(Passes::MAX))))
        .unwrap_or(Passes::ONE);
    let passes_clamped = u64::from(layer.passes) != u64::from(passes.get());
    let main = Settings {
        power,
        speed,
        passes,
    };
    let mut settings = StoredSettings::own(kind.unwrap_or(OperationKind::Cut), main, None);
    let mut options = OperationOptions::default();
    let mut interval_clamped = false;
    if kind.is_some_and(OperationKind::has_interval) {
        let (interval, clamped) = clamp_interval(layer.interval);
        settings.interval = Some(interval);
        interval_clamped = clamped;
        options.scan_angle = scan_angle(layer.angle_deg);
        options.bidirectional = layer.bidir;
    }
    LayerOperation {
        kind,
        name: layer.label(),
        settings,
        options,
        output: layer.output,
        notes: LayerNotes {
            clamped: power_clamped || speed_clamped || passes_clamped || interval_clamped,
            min_power_dropped: kind.is_some()
                && layer.min_power > 0.0
                && layer.min_power < layer.max_power,
            offset_fill: layer.mode == LbrnMode::OffsetFill,
        },
    }
}

/// The power within 1 to 100 % rounded to 0.1 %, and whether it was outside.
fn clamp_power(percent: f64) -> (PowerPercent, bool) {
    let percent = if percent.is_finite() { percent } else { 0.0 };
    let kept = percent.clamp(1.0, 100.0);
    let power = PowerPercent::rounded(kept).unwrap_or(PowerPercent::TEN);
    (power, (kept - percent).abs() > 1e-9)
}

/// The speed in whole mm/min within 1 to `max_feed`, and whether it was outside.
fn clamp_speed(mm_s: f64, max_feed: FeedRate) -> (FeedRate, bool) {
    let mm_min = if mm_s.is_finite() { mm_s * 60.0 } else { 0.0 };
    let max = f64::from(max_feed.get());
    let kept = mm_min.round().clamp(1.0, max);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // a whole number within 1 to the max feed
    let speed = FeedRate::new(kept as u64).unwrap_or(max_feed);
    (speed, mm_min.round() < 1.0 || mm_min.round() > max)
}

/// The interval rounded to 0.01 mm within 0.01 to 2.00 mm (the default without one), and
/// whether it was outside.
fn clamp_interval(interval: Option<Length>) -> (Interval, bool) {
    let Some(mm) = interval.map(Length::as_mm) else {
        return (Interval::DEFAULT, false);
    };
    let min = f64::from(Interval::MIN_HUNDREDTHS);
    let max = f64::from(Interval::MAX_HUNDREDTHS);
    let hundredths = (mm * 100.0).round();
    let kept = hundredths.clamp(min, max);
    #[allow(clippy::cast_possible_truncation)] // a whole number within 1 to 200
    let interval = Interval::from_hundredths(kept as i64).unwrap_or(Interval::DEFAULT);
    (interval, hundredths < min || hundredths > max)
}

/// A `LightBurn` angle in degrees as a scan angle: the same hatch direction within -90 to 90,
/// rounded to 0.1°.
fn scan_angle(degrees: f64) -> ScanAngle {
    let degrees = if degrees.is_finite() { degrees } else { 0.0 };
    let mut tenths = (degrees * 10.0).round().rem_euclid(1800.0);
    if tenths > 900.0 {
        tenths -= 1800.0;
    }
    #[allow(clippy::cast_possible_truncation)] // within -900 to 900
    ScanAngle::from_tenths(tenths as i64).unwrap_or_default()
}
