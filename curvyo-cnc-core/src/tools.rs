//! The tool list of a CNC page (`specs/0161-cnc-output` criteria 4, 35 and 48, `adrs.md` CN2,
//! CN17, CN22, CN24): flat and ball end mills, V-bits and drills with their name and feeds,
//! stored as one atomic register `x.curvyo.cnc.tools` that holds the page's tool copies.

use serde_json::{Value, json};

use crate::tool_feeds::{FeedRow, MAX_FEED_ROWS, tool_name};
pub use crate::tool_kind::{FluteForm, ToolKind};
use crate::units::{
    AngleDeg, CuttingLength, FeedMmMin, Flutes, Rpm, StepDown, TipMm, ToolDiameter,
};

/// The register field of the tool list (`x.curvyo.cnc.tools`).
pub const TOOLS_FIELD: &str = "tools";
/// The register field of the page's Material (`x.curvyo.cnc.material`, criterion 64): a
/// material name, absent for Default.
pub const MATERIAL_FIELD: &str = "material";
/// The id of the tool a page without a stored list reads.
pub const DEFAULT_TOOL_ID: &str = "default";

/// One end mill or drill.
#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    /// Its id (a UUID, or [`DEFAULT_TOOL_ID`]).
    pub id: String,
    /// What it is.
    pub kind: ToolKind,
    /// Its diameter.
    pub diameter: ToolDiameter,
    /// Its flutes, on every kind (`specs/hhhm-cnc-materials` criterion 6).
    pub flutes: Flutes,
    /// How its flutes run (criterion 7); a drill's is Straight and not stored.
    pub flute_form: FluteForm,
    /// Whether it can plunge straight down (criterion 7): `false` only on a flat end mill; a
    /// ball end mill, a V-bit and a drill cut at the centre by their shape.
    pub centre_cutting: bool,
    /// The cutting feed.
    pub feed: FeedMmMin,
    /// The plunge feed.
    pub plunge: FeedMmMin,
    /// The spindle speed.
    pub rpm: Rpm,
    /// The depth of one pass.
    pub step_down: StepDown,
    /// A V-bit's included angle (90 degrees on the other kinds, not stored).
    pub angle: AngleDeg,
    /// A V-bit's tip diameter (0 on the other kinds, not stored).
    pub tip: TipMm,
    /// A V-bit's cutting length, how deep it may cut (criterion 132); `None` on the other kinds.
    pub cutting_length: Option<CuttingLength>,
    /// The name the maker gave it (criterion 62), `None` while it follows kind and diameter.
    pub named: Option<String>,
    /// The material rows of its Feeds table (criterion 63), at most 100.
    pub feeds: Vec<FeedRow>,
}

impl Tool {
    /// The default tool with id `id` (criterion 4, Proposal): flat 3.175 mm, 2 flutes, feed
    /// 800 mm/min, plunge 300 mm/min, 12 000 rpm, step-down 1 mm.
    #[must_use]
    pub fn default_with_id(id: &str) -> Self {
        // invariant: each default lies within its unit's range
        Self {
            id: id.to_owned(),
            kind: ToolKind::Flat,
            diameter: ToolDiameter::new(3.175).unwrap_or_else(|| unreachable!()),
            flutes: Flutes::new(2).unwrap_or_else(|| unreachable!()),
            flute_form: FluteForm::Straight,
            centre_cutting: true,
            feed: FeedMmMin::new(800.0).unwrap_or_else(|| unreachable!()),
            plunge: FeedMmMin::new(300.0).unwrap_or_else(|| unreachable!()),
            rpm: Rpm::new(12_000).unwrap_or_else(|| unreachable!()),
            step_down: StepDown::new(1.0).unwrap_or_else(|| unreachable!()),
            angle: AngleDeg::new(90.0).unwrap_or_else(|| unreachable!()),
            tip: TipMm::new(0.0).unwrap_or_else(|| unreachable!()),
            cutting_length: None,
            named: None,
            feeds: Vec::new(),
        }
    }

    /// A new tool of `kind` with id `id`: the default end mill (also as a ball end mill), a 3 mm
    /// drill with the same plunge and spindle speed, or a 90 degree V-bit of 12.7 mm with a sharp
    /// tip (Proposal).
    #[must_use]
    pub fn new_of(kind: ToolKind, id: &str) -> Self {
        let mut tool = Self::default_with_id(id);
        tool.kind = kind;
        // invariant: 3 mm and 12.7 mm lie within the diameter's range
        match kind {
            ToolKind::Drill => {
                tool.diameter = ToolDiameter::new(3.0).unwrap_or_else(|| unreachable!());
            }
            ToolKind::VBit => {
                tool.diameter = ToolDiameter::new(12.7).unwrap_or_else(|| unreachable!());
                tool.cutting_length = CuttingLength::new(12.7);
            }
            ToolKind::Flat | ToolKind::Ball => {}
        }
        tool
    }

    /// The tool's name: the one the maker gave it, else ("Flat 3.175 mm", "Drill 5 mm", "Ball
    /// 3.175 mm", "V 90° 12.7 mm") it follows kind and diameter, a V-bit's angle too (UX N2,
    /// criteria 35, 48 and 62).
    #[must_use]
    pub fn name(&self) -> String {
        if let Some(name) = &self.named {
            return name.clone();
        }
        if self.kind == ToolKind::VBit {
            return format!("V {}° {} mm", self.angle.get(), self.diameter.get());
        }
        format!("{} {} mm", self.kind.word(), self.diameter.get())
    }

    /// The width the tool cuts at Z 0 at `depth` mm (criterion 55): a ball end mill's chord
    /// 2 sqrt(r^2 - (r - d)^2) while the depth is below its radius, a V-bit's
    /// 2 d tan(A / 2) + Tip up to its diameter, else the diameter.
    #[must_use]
    pub fn cut_width_at(&self, depth: f64) -> f64 {
        let (dia, r) = (self.diameter.get(), self.radius_mm());
        match self.kind {
            ToolKind::Ball if depth < r => {
                2.0 * (r * r - (r - depth) * (r - depth)).max(0.0).sqrt()
            }
            ToolKind::VBit => (2.0 * depth * self.angle.half_tan() + self.tip.get()).min(dia),
            _ => dia,
        }
    }

    /// The tool's radius in mm.
    #[must_use]
    pub fn radius_mm(&self) -> f64 {
        self.diameter.get() / 2.0
    }

    /// The depth a V-bit cuts to, its cutting length; `None` for the other kinds.
    #[must_use]
    pub fn cutting_depth(&self) -> Option<f64> {
        self.cutting_length.map(CuttingLength::get)
    }

    /// The tool as stored: a drill writes no flutes, feed or step-down, a V-bit no flutes but
    /// its angle and tip (CN17); a renamed tool its `name` with `named`, a tool with material
    /// rows its `feeds` (CN24).
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut value = self.numbers_json();
        if let Some(map) = value.as_object_mut() {
            if let Some(name) = &self.named {
                map.insert("name".into(), Value::from(name.as_str()));
                map.insert("named".into(), Value::Bool(true));
            }
            if !self.feeds.is_empty() {
                let rows = self.feeds.iter().map(|r| r.to_json(self.kind)).collect();
                map.insert("feeds".into(), Value::Array(rows));
            }
        }
        value
    }

    /// The kind's numbers as stored, with the id. A flat or ball end mill always writes its
    /// flutes; the other kinds, the flute form and a flat's missing centre cut only when they
    /// differ from what a stored tool without the key reads (`specs/hhhm-cnc-materials`
    /// criterion 7, `adrs.md` MR9), so every earlier record stays as it was.
    fn numbers_json(&self) -> Value {
        let mut value = match self.kind {
            ToolKind::Flat | ToolKind::Ball => json!({
                "id": self.id,
                "kind": self.kind.key(),
                "diameter_mm": self.diameter.get(),
                "flutes": self.flutes.get(),
                "feed_mm_min": self.feed.get(),
                "plunge_mm_min": self.plunge.get(),
                "rpm": self.rpm.get(),
                "step_down_mm": self.step_down.get(),
            }),
            ToolKind::Drill => json!({
                "id": self.id,
                "kind": "drill",
                "diameter_mm": self.diameter.get(),
                "plunge_mm_min": self.plunge.get(),
                "rpm": self.rpm.get(),
            }),
            ToolKind::VBit => json!({
                "id": self.id,
                "kind": "v_bit",
                "diameter_mm": self.diameter.get(),
                "angle_deg": self.angle.get(),
                "tip_mm": self.tip.get(),
                "cutting_length_mm": self.cutting_depth().unwrap_or_else(|| self.diameter.get()),
                "feed_mm_min": self.feed.get(),
                "plunge_mm_min": self.plunge.get(),
                "rpm": self.rpm.get(),
                "step_down_mm": self.step_down.get(),
            }),
        };
        if let Some(map) = value.as_object_mut() {
            if matches!(self.kind, ToolKind::VBit | ToolKind::Drill)
                && self.flutes != default_flutes()
            {
                map.insert("flutes".into(), Value::from(self.flutes.get()));
            }
            if self.kind != ToolKind::Drill && self.flute_form != FluteForm::Straight {
                map.insert("flute_form".into(), Value::from(self.flute_form.key()));
            }
            if self.kind == ToolKind::Flat && !self.centre_cutting {
                map.insert("centre_cutting".into(), Value::Bool(false));
            }
        }
        value
    }

    /// Reads the flutes, the flute form and the centre cut of a stored tool of `kind` (criteria 6,
    /// 7): a flat and a ball end mill always store the flutes, a V-bit and a drill only when they
    /// are not 2, a missing key reads as the default, an unknown spelling or a key on a kind that
    /// cannot hold it is damage and reads as the default; how many values were damaged.
    fn read_cutter(&mut self, map: &serde_json::Map<String, Value>, kind: ToolKind) -> usize {
        let mut damaged = 0;
        let flutes = map.get("flutes");
        let required = matches!(kind, ToolKind::Flat | ToolKind::Ball);
        match flutes {
            None => damaged += usize::from(required),
            Some(v) => match v.as_u64().and_then(Flutes::new) {
                Some(n) => self.flutes = n,
                None => damaged += 1,
            },
        }
        if let Some(form) = map.get("flute_form") {
            match form.as_str().and_then(FluteForm::parse) {
                Some(f) if kind != ToolKind::Drill => self.flute_form = f,
                _ => damaged += 1,
            }
        }
        if let Some(centre) = map.get("centre_cutting") {
            match centre.as_bool() {
                Some(c) if kind == ToolKind::Flat => self.centre_cutting = c,
                _ => damaged += 1,
            }
        }
        damaged
    }

    /// The tool `value` holds with how many values were damaged (each reads as the default's;
    /// a bad name follows the kind, a bad material row is left out); `None` for no object with
    /// an id.
    pub(crate) fn of_json(value: &Value, spindle_max: Rpm) -> Option<(Self, usize)> {
        let map = value.as_object()?;
        let id = map.get("id").and_then(Value::as_str)?;
        // A missing kind reads as a flat end mill (criterion 46); an unknown one as well, damaged.
        let (kind, mut damaged) = match map.get("kind") {
            None => (ToolKind::Flat, 0),
            Some(v) => v
                .as_str()
                .and_then(ToolKind::parse)
                .map_or((ToolKind::Flat, 1), |k| (k, 0)),
        };
        let mut tool = Self::new_of(kind, id);
        let drill = kind == ToolKind::Drill;
        let v_bit = kind == ToolKind::VBit;
        let f = |key: &str| map.get(key).and_then(Value::as_f64);
        let u = |key: &str| map.get(key).and_then(Value::as_u64);
        let mut count = |ok: bool| damaged += usize::from(!ok);
        count(
            f("diameter_mm")
                .and_then(ToolDiameter::new)
                .map(|v| tool.diameter = v)
                .is_some(),
        );
        for _ in 0..tool.read_cutter(map, kind) {
            count(false);
        }
        count(
            drill
                || f("feed_mm_min")
                    .and_then(FeedMmMin::new)
                    .map(|v| tool.feed = v)
                    .is_some(),
        );
        count(
            f("plunge_mm_min")
                .and_then(FeedMmMin::new)
                .map(|v| tool.plunge = v)
                .is_some(),
        );
        let rpm = u("rpm").and_then(Rpm::new).filter(|r| *r <= spindle_max);
        count(rpm.map(|v| tool.rpm = v).is_some());
        count(
            drill
                || f("step_down_mm")
                    .and_then(StepDown::new)
                    .map(|v| tool.step_down = v)
                    .is_some(),
        );
        count(
            !v_bit
                || f("angle_deg")
                    .and_then(AngleDeg::new)
                    .map(|v| tool.angle = v)
                    .is_some(),
        );
        count(
            !v_bit
                || f("tip_mm")
                    .and_then(TipMm::new)
                    .map(|v| tool.tip = v)
                    .is_some(),
        );
        if v_bit {
            // A V-bit stored without a cutting length reads it as its Diameter (criterion 132).
            let stored = map.get("cutting_length_mm");
            let read = stored.and_then(Value::as_f64).and_then(CuttingLength::new);
            count(stored.is_none() || read.is_some());
            tool.cutting_length = read.or_else(|| CuttingLength::new(tool.diameter.get()));
        }
        if map.get("named").and_then(Value::as_bool) == Some(true) {
            let name = map.get("name").and_then(Value::as_str).map(tool_name);
            count(
                name.and_then(Result::ok)
                    .map(|n| tool.named = Some(n))
                    .is_some(),
            );
        }
        if let Some(rows) = map.get("feeds") {
            let rows = rows.as_array().map_or(&[][..], Vec::as_slice);
            count(rows.len() <= MAX_FEED_ROWS && map["feeds"].is_array());
            for row in rows.iter().take(MAX_FEED_ROWS) {
                let read = FeedRow::of_json(row, &tool);
                count(read.as_ref().map(|r| tool.feeds.push(r.clone())).is_some());
            }
        }
        Some((tool, damaged))
    }

    /// The tool with `field` (`diameter_mm`, `flutes`, `feed_mm_min`, `plunge_mm_min`, `rpm`,
    /// `step_down_mm`, a V-bit's `angle_deg` and `tip_mm`, `flute_form` as `straight`, `upcut`
    /// or `downcut`, a flat end mill's `centre_cutting` as `true` or `false`; a drill has no
    /// `feed_mm_min`, `step_down_mm` or `flute_form`) set to the typed `text`; the spindle speed
    /// is at most `spindle_max`.
    ///
    /// # Errors
    /// The field message for a value that does not read or is out of its range; an empty
    /// message for an unknown field.
    pub fn edit(&self, field: &str, text: &str, spindle_max: Rpm) -> Result<Self, String> {
        let text = text.trim().replace(',', "");
        let number = text.parse::<f64>().ok();
        let whole = text.parse::<u64>().ok();
        let mut out = self.clone();
        let feed = |name: &str| format!("{name} is 1 to 50,000 mm/min.");
        let other_kind = match field {
            "feed_mm_min" | "step_down_mm" | "flute_form" => self.kind == ToolKind::Drill,
            "centre_cutting" => self.kind != ToolKind::Flat,
            "angle_deg" | "tip_mm" | "cutting_length_mm" => self.kind != ToolKind::VBit,
            _ => false,
        };
        if other_kind {
            return Err(String::new());
        }
        match field {
            "diameter_mm" => {
                out.diameter = number
                    .and_then(ToolDiameter::new)
                    .ok_or("Diameter is 0.1 to 25.0 mm.")?;
            }
            "flutes" => out.flutes = whole.and_then(Flutes::new).ok_or("Flutes is 1 to 8.")?,
            "flute_form" => out.flute_form = FluteForm::parse(&text).ok_or_else(String::new)?,
            "centre_cutting" => {
                out.centre_cutting = match text.as_str() {
                    "true" | "on" => true,
                    "false" | "off" => false,
                    _ => return Err(String::new()),
                };
            }
            "feed_mm_min" => out.feed = number.and_then(FeedMmMin::new).ok_or(feed("Feed"))?,
            "plunge_mm_min" => {
                out.plunge = number.and_then(FeedMmMin::new).ok_or(feed("Plunge"))?;
            }
            "rpm" => {
                out.rpm = whole
                    .and_then(Rpm::new)
                    .filter(|r| *r <= spindle_max)
                    .ok_or_else(|| format!("Spindle is 0 to {} rpm.", grouped(spindle_max)))?;
            }
            "step_down_mm" => {
                out.step_down = number
                    .and_then(StepDown::new)
                    .ok_or("Step-down is 0.1 to 25.0 mm.")?;
            }
            "angle_deg" => {
                out.angle = number
                    .and_then(AngleDeg::new)
                    .ok_or("Angle is 20 to 150°.")?;
            }
            "tip_mm" => {
                out.tip = number
                    .and_then(TipMm::new)
                    .ok_or("Tip is 0.00 to 1.00 mm.")?;
            }
            "cutting_length_mm" => {
                out.cutting_length = Some(
                    number
                        .and_then(CuttingLength::new)
                        .ok_or("Cutting length is 0.1 to 100 mm.")?,
                );
            }
            _ => return Err(String::new()),
        }
        Ok(out)
    }
}

/// The flutes a tool has when none is stored: 2.
fn default_flutes() -> Flutes {
    // invariant: 2 lies within 1 to 8
    Flutes::new(2).unwrap_or_else(|| unreachable!())
}

fn grouped(rpm: Rpm) -> String {
    let n = rpm.get();
    if n >= 1_000 {
        format!("{},{:03}", n / 1_000, n % 1_000)
    } else {
        n.to_string()
    }
}

/// The tool list `stored` holds (the register's value) with how many values were damaged; a
/// missing or empty list reads as the one default tool. An entry that is no tool is skipped and
/// counted.
#[must_use]
pub fn read_tools(stored: Option<&Value>, spindle_max: Rpm) -> (Vec<Tool>, usize) {
    let mut damaged = 0;
    let mut tools = Vec::new();
    if let Some(stored) = stored {
        match stored.as_array() {
            Some(items) => {
                for item in items {
                    match Tool::of_json(item, spindle_max) {
                        Some((tool, bad)) if !tools.iter().any(|t: &Tool| t.id == tool.id) => {
                            damaged += bad;
                            tools.push(tool);
                        }
                        _ => damaged += 1,
                    }
                }
            }
            None => damaged += 1,
        }
    }
    if tools.is_empty() {
        tools.push(Tool::default_with_id(DEFAULT_TOOL_ID));
    }
    (tools, damaged)
}

/// The register value of `tools`.
#[must_use]
pub fn write_tools(tools: &[Tool]) -> Value {
    Value::Array(tools.iter().map(Tool::to_json).collect())
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
