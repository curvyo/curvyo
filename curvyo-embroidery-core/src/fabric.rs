//! A fabric's values (`specs/0160-embroidery` criteria 95, 96, `adrs.md` EM24): what makes a design
//! sew well on it, with the ranges each value keeps and the edit of one typed value.

/// The longest fabric name, in characters (criterion 95).
pub const MAX_FABRIC_NAME_CHARS: usize = 60;

/// A length in hundredths of a millimetre, the step of every fabric length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CentiMm(pub u16);

impl CentiMm {
    /// The length in millimetres, as the record stores it.
    #[must_use]
    pub fn mm(self) -> f64 {
        f64::from(self.0) / 100.0
    }

    /// The length of `mm` when it lies on the 0.01 mm step within `lo..=hi` hundredths.
    fn of_mm(mm: f64, lo: u16, hi: u16) -> Option<Self> {
        let scaled = mm * 100.0;
        let whole = scaled.round();
        if !whole.is_finite() || (scaled - whole).abs() > 1e-6 {
            return None;
        }
        if whole < f64::from(lo) || whole > f64::from(hi) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: within lo..=hi, which fit u16
        Some(Self(whole as u16))
    }
}

/// The stabiliser under the fabric (criterion 95).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stabiliser {
    /// No stabiliser.
    None,
    /// Tear-away.
    TearAway,
    /// Cut-away.
    CutAway,
    /// Wash-away.
    WashAway,
}

impl Stabiliser {
    /// Every stabiliser in the strip's order.
    pub const ALL: [Self; 4] = [Self::None, Self::TearAway, Self::CutAway, Self::WashAway];

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::TearAway => "tear_away",
            Self::CutAway => "cut_away",
            Self::WashAway => "wash_away",
        }
    }

    /// The word the panel shows.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::TearAway => "Tear-away",
            Self::CutAway => "Cut-away",
            Self::WashAway => "Wash-away",
        }
    }

    /// The stabiliser a stored spelling names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// The satin underlays a fabric switches on; none on means no underlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SatinUnderlay {
    /// Centre walk.
    pub centre_walk: bool,
    /// Contour.
    pub contour: bool,
    /// Zigzag.
    pub zigzag: bool,
}

/// The values of a fabric (criterion 95).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FabricValues {
    /// Row spacing of every fill, 0.10 to 2.00 mm.
    pub fill_density: CentiMm,
    /// Zigzag spacing of Satin and Satin column, 0.20 to 2.00 mm.
    pub satin_density: CentiMm,
    /// Satin column's Pull compensation and every fill's Expand, 0 to 2.00 mm.
    pub pull_comp: CentiMm,
    /// The fills' underlay.
    pub fill_underlay: bool,
    /// The Satin column's underlays.
    pub satin_underlay: SatinUnderlay,
    /// The stabiliser.
    pub stabiliser: Stabiliser,
    /// A water-soluble film on top, for pile fabrics.
    pub topping: bool,
}

/// A length key's range in hundredths and its message.
fn length_range(key: &str) -> Option<(u16, u16, &'static str)> {
    match key {
        "fill_density_mm" => Some((10, 200, "Fill density is 0.10 to 2.00 mm.")),
        "satin_density_mm" => Some((20, 200, "Satin density is 0.20 to 2.00 mm.")),
        "pull_comp_mm" => Some((0, 200, "Pull compensation is 0 to 2.00 mm.")),
        _ => None,
    }
}

/// A typed switch: `true`/`on` or `false`/`off`.
fn switch(text: &str) -> Option<bool> {
    match text.trim() {
        "true" | "on" => Some(true),
        "false" | "off" => Some(false),
        _ => None,
    }
}

impl FabricValues {
    /// The values with the length `key` set to `mm`, or the field message when it is off the
    /// 0.01 mm step or out of its range.
    ///
    /// # Errors
    /// The message of the field; empty for a key that is no length.
    pub fn with_length(self, key: &str, mm: f64) -> Result<Self, String> {
        let (lo, hi, message) = length_range(key).ok_or_else(String::new)?;
        let value = CentiMm::of_mm(mm, lo, hi).ok_or_else(|| message.to_owned())?;
        let mut out = self;
        match key {
            "fill_density_mm" => out.fill_density = value,
            "satin_density_mm" => out.satin_density = value,
            _ => out.pull_comp = value,
        }
        Ok(out)
    }

    /// The values with the switch `key` set to `on`; `None` for a key that is no switch.
    #[must_use]
    pub fn with_switch(self, key: &str, on: bool) -> Option<Self> {
        let mut out = self;
        match key {
            "fill_underlay" => out.fill_underlay = on,
            "centre_walk" => out.satin_underlay.centre_walk = on,
            "contour" => out.satin_underlay.contour = on,
            "zigzag" => out.satin_underlay.zigzag = on,
            "topping" => out.topping = on,
            _ => return None,
        }
        Some(out)
    }

    /// The values with `key` set to the typed `text` (criterion 95): a length in mm (taken at
    /// the 0.01 mm step), `true` or `false` for a switch, a stored spelling for the stabiliser.
    ///
    /// # Errors
    /// The field message for a value that does not read or is out of its range; empty for an
    /// unknown key.
    pub fn edit(self, key: &str, text: &str) -> Result<Self, String> {
        if let Some((_, _, message)) = length_range(key) {
            let typed: f64 = text
                .trim()
                .parse()
                .map_err(|_| "Enter a number.".to_owned())?;
            if !typed.is_finite() {
                return Err(message.to_owned());
            }
            return self.with_length(key, (typed * 100.0).round() / 100.0);
        }
        if key == "stabiliser" {
            let stabiliser = Stabiliser::parse(text.trim()).ok_or_else(String::new)?;
            return Ok(Self { stabiliser, ..self });
        }
        let on = switch(text).ok_or_else(|| "Enter on or off.".to_owned())?;
        self.with_switch(key, on).ok_or_else(String::new)
    }

    /// The satin underlays as the built-in rows write them: "Centre walk + Zigzag", "None".
    #[must_use]
    pub fn satin_underlay_text(&self) -> String {
        let u = self.satin_underlay;
        let names: Vec<&str> = [
            (u.centre_walk, "Centre walk"),
            (u.contour, "Contour"),
            (u.zigzag, "Zigzag"),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect();
        if names.is_empty() {
            "None".to_owned()
        } else {
            names.join(" + ")
        }
    }
}

/// A fabric: a built-in one (a fixed id) or the maker's (a record id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fabric {
    /// The id.
    pub id: String,
    /// The last change in ms since the epoch (0 for a built-in).
    pub modified: i64,
    /// The name, 1 to 60 characters.
    pub name: String,
    /// The values.
    pub values: FabricValues,
}

/// The typed `text` as a fabric name: trimmed, 1 to 60 characters.
///
/// # Errors
/// The message for an empty name or one over 60 characters.
pub fn fabric_name(text: &str) -> Result<String, String> {
    let name = text.trim();
    if name.is_empty() {
        return Err("Enter a name.".to_owned());
    }
    if name.chars().count() > MAX_FABRIC_NAME_CHARS {
        return Err("A name is at most 60 characters.".to_owned());
    }
    Ok(name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fabric_builtins::WOVEN_COTTON;

    #[test]
    fn c95_lengths_keep_their_ranges_and_step() {
        let v = WOVEN_COTTON.values;
        assert_eq!(
            v.edit("fill_density_mm", "0.3").unwrap().fill_density,
            CentiMm(30)
        );
        assert_eq!(
            v.edit("fill_density_mm", "0.05"),
            Err("Fill density is 0.10 to 2.00 mm.".to_owned())
        );
        assert_eq!(
            v.edit("satin_density_mm", "0.1"),
            Err("Satin density is 0.20 to 2.00 mm.".to_owned())
        );
        assert_eq!(v.edit("pull_comp_mm", "0").unwrap().pull_comp, CentiMm(0));
        assert_eq!(
            v.edit("pull_comp_mm", "2.5"),
            Err("Pull compensation is 0 to 2.00 mm.".to_owned())
        );
        assert_eq!(
            v.edit("pull_comp_mm", "x"),
            Err("Enter a number.".to_owned())
        );
    }

    #[test]
    fn c95_switches_and_the_stabiliser_edit() {
        let v = WOVEN_COTTON.values;
        assert!(v.edit("topping", "true").unwrap().topping);
        assert!(v.edit("zigzag", "true").unwrap().satin_underlay.zigzag);
        assert!(!v.edit("fill_underlay", "false").unwrap().fill_underlay);
        assert_eq!(
            v.edit("stabiliser", "wash_away").unwrap().stabiliser,
            Stabiliser::WashAway
        );
        assert_eq!(v.edit("stabiliser", "glue"), Err(String::new()));
        assert_eq!(v.satin_underlay_text(), "Centre walk");
    }

    #[test]
    fn c95_a_name_is_1_to_60_characters() {
        assert_eq!(fabric_name("  Silk "), Ok("Silk".to_owned()));
        assert!(fabric_name(" ").is_err());
        assert!(fabric_name(&"é".repeat(60)).is_ok());
        assert!(fabric_name(&"é".repeat(61)).is_err());
    }
}
