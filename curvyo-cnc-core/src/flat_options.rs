//! The choices of Face, Bore, Chamfer and Dogbone slot beside their depth and step-over: Area,
//! Entry, Ramp angle, Angle, Style and Width, their keys and ranges
//! (`specs/bn46-cnc-flat-and-round-operations` criteria 7, 8, 14, 18, 24, 35, 40, `adrs.md` FR1).

use serde_json::{Map, Value};

use crate::entry::{Entry, RampAngle};
use crate::operation::OpKind;
use crate::operation_options::OperationSettings;
use crate::units::ChamferWidth;

/// What a Face levels (criterion 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Area {
    /// The areas of its items.
    #[default]
    Shapes,
    /// The whole page rectangle; the Face holds no items.
    WorkArea,
}

impl Area {
    /// Both areas.
    pub const ALL: [Self; 2] = [Self::Shapes, Self::WorkArea];

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Shapes => "shapes",
            Self::WorkArea => "work_area",
        }
    }

    /// The area a stored spelling names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.key() == key)
    }
}

/// How a Dogbone slot relieves its corners (criterion 35).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Style {
    /// Along the corner's diagonal to the corner itself.
    #[default]
    Inline,
    /// Sideways into the slot's end wall.
    Side,
    /// Along the diagonal only to the point at the tool radius from the corner.
    Minimal,
}

impl Style {
    /// Every style, in the strip's order.
    pub const ALL: [Self; 3] = [Self::Inline, Self::Side, Self::Minimal];

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::Side => "side",
            Self::Minimal => "minimal",
        }
    }

    /// The style a stored spelling names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// A Face's raster direction in degrees, 0 to 179 (criterion 8).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct RasterAngle(f64);

impl RasterAngle {
    /// The largest angle.
    pub const MAX: f64 = 179.0;

    /// `deg` when it lies within 0 to 179.
    #[must_use]
    pub fn new(deg: f64) -> Option<Self> {
        (deg.is_finite() && (-1e-9..=Self::MAX + 1e-9).contains(&deg)).then(|| Self(deg.max(0.0)))
    }

    /// The value in degrees.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

/// The choices the four kinds share, each used by the kinds `has` names.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatOptions {
    /// A Face's area.
    pub area: Area,
    /// How the tool goes down (Face, Bore, Dogbone slot).
    pub entry: Entry,
    /// The slope of a ramp or helix.
    pub ramp_angle: RampAngle,
    /// A Face's raster direction.
    pub angle: RasterAngle,
    /// A Dogbone slot's relief.
    pub style: Style,
    /// A Chamfer's width; its limit depends on the bit (`chamfer_options`).
    pub width_mm: ChamferWidth,
}

impl FlatOptions {
    /// The defaults of an operation of `kind`: Bore enters by Helix, Face and Dogbone by Ramp.
    #[must_use]
    pub fn new(kind: OpKind) -> Self {
        Self {
            area: Area::Shapes,
            entry: kind.entries().first().copied().unwrap_or_default(),
            ramp_angle: RampAngle::default(),
            angle: RasterAngle::default(),
            style: Style::Inline,
            // invariant: 1 mm is within the width's range
            width_mm: ChamferWidth::new(1.0).unwrap_or_else(|| unreachable!()),
        }
    }

    /// Whether `field` is one of the kind's own fields kept here.
    #[must_use]
    pub fn has(kind: OpKind, field: &str) -> bool {
        match field {
            "area" | "angle_deg" => kind == OpKind::Face,
            "entry" | "ramp_angle_deg" => !kind.entries().is_empty(),
            "style" => kind == OpKind::Dogbone,
            "width_mm" => kind == OpKind::Chamfer,
            _ => false,
        }
    }

    /// The keys of the kind kept here.
    fn keys(kind: OpKind) -> impl Iterator<Item = &'static str> {
        ["area", "angle_deg", "entry", "ramp_angle_deg", "style"]
            .into_iter()
            .filter(move |k| Self::has(kind, k))
    }

    /// Sets `field` from a stored `value` (the width is the caller's); `false` when it does not
    /// read or the kind does not take it.
    fn set(&mut self, kind: OpKind, field: &str, value: &Value) -> bool {
        match field {
            "area" => value.as_str().and_then(Area::parse).map(|v| self.area = v),
            "angle_deg" => value
                .as_f64()
                .and_then(RasterAngle::new)
                .map(|v| self.angle = v),
            "entry" => value
                .as_str()
                .and_then(Entry::parse)
                .filter(|e| kind.entries().contains(e))
                .map(|v| self.entry = v),
            "ramp_angle_deg" => value
                .as_f64()
                .and_then(RampAngle::new)
                .map(|v| self.ramp_angle = v),
            "style" => value
                .as_str()
                .and_then(Style::parse)
                .map(|v| self.style = v),
            _ => None,
        }
        .is_some()
    }

    /// Reads the kind's keys from `options`; how many were damaged (each reads as its default).
    pub(crate) fn read(&mut self, kind: OpKind, options: &Map<String, Value>) -> usize {
        Self::keys(kind)
            .filter(|key| options.get(*key).is_some_and(|v| !self.set(kind, key, v)))
            .count()
    }

    /// Writes the kind's keys into `map`, always (one spelling per value).
    pub(crate) fn write(&self, kind: OpKind, map: &mut Map<String, Value>) {
        for key in Self::keys(kind) {
            let value = match key {
                "area" => Value::from(self.area.key()),
                "angle_deg" => Value::from(self.angle.get()),
                "entry" => Value::from(self.entry.key()),
                "ramp_angle_deg" => Value::from(self.ramp_angle.get()),
                _ => Value::from(self.style.key()),
            };
            map.insert(key.into(), value);
        }
    }

    /// The options with `field` set to `text`.
    ///
    /// # Errors
    /// The field message for a number out of range; an empty message for a pick that does not
    /// read.
    pub(crate) fn edit(&self, kind: OpKind, field: &str, text: &str) -> Result<Self, String> {
        let mut out = *self;
        let number = text.parse::<f64>().ok();
        let value = match field {
            "area" | "entry" | "style" => Value::from(text),
            _ => number.map_or(Value::Null, Value::from),
        };
        if out.set(kind, field, &value) {
            return Ok(out);
        }
        Err(match field {
            "angle_deg" => "Angle is 0 to 179\u{b0}.",
            "ramp_angle_deg" => "Ramp angle is 1 to 20\u{b0}.",
            _ => "",
        }
        .to_owned())
    }
}

impl OperationSettings {
    /// Whether the operation goes down into the material by a straight plunge: a Profile, a
    /// Pocket or a Drill, and a Face, Bore or Dogbone slot whose Entry is Plunge (`adrs.md` FR6).
    #[must_use]
    pub fn enters_by_plunge(&self) -> bool {
        match self.kind {
            OpKind::Profile | OpKind::Pocket | OpKind::Drill => true,
            OpKind::Face | OpKind::Bore | OpKind::Dogbone => self.flat.entry == Entry::Plunge,
            OpKind::VCarve | OpKind::Chamfer => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_writes_exactly_its_keys_and_reads_them_back() {
        let keys = |k: OpKind| {
            let mut m = Map::new();
            FlatOptions::new(k).write(k, &mut m);
            let mut keys: Vec<String> = m.keys().cloned().collect();
            keys.sort();
            keys
        };
        assert_eq!(
            keys(OpKind::Face),
            ["angle_deg", "area", "entry", "ramp_angle_deg"]
        );
        assert_eq!(keys(OpKind::Bore), ["entry", "ramp_angle_deg"]);
        assert_eq!(keys(OpKind::Dogbone), ["entry", "ramp_angle_deg", "style"]);
        assert_eq!(keys(OpKind::Chamfer), Vec::<String>::new());
        let mut f = FlatOptions::new(OpKind::Face);
        let mut m = Map::new();
        m.insert("entry".into(), "helix".into());
        m.insert("ramp_angle_deg".into(), 0.into());
        assert_eq!(
            f.read(OpKind::Face, &m),
            2,
            "a Face takes no helix, 0 is out of range"
        );
        assert_eq!(f.entry, Entry::Ramp);
    }
}
