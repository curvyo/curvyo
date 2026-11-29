//! What an operation burns of an item that has a stroke (`specs/0166-stroke-burn`, `adrs.md` B2
//! to B4, B6): the `Burn` value with its stored text, the kinds that take it, the built-in
//! default, the nearest rule and the outline references of stroke loops.

use serde_json::Value;

use crate::cut_item_records::RecordDamage;
use crate::operation_kind::OperationKind;

/// What one item burns in one operation (`specs/0166` "Words").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Burn {
    /// The item's own outlines, as before `0166`.
    #[default]
    Path,
    /// The closed outline of the area its stroke paints.
    Stroke,
    /// Both sets.
    Both,
}

impl Burn {
    /// The three values, in the order of the strip.
    pub const ALL: [Self; 3] = [Self::Path, Self::Stroke, Self::Both];

    /// The stored text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Path => "path",
            Self::Stroke => "stroke",
            Self::Both => "both",
        }
    }

    /// The value a stored text names, `None` for any other text.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|burn| burn.as_str() == text)
    }

    /// The word on the strip and in the undo names.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Path => "Path",
            Self::Stroke => "Stroke",
            Self::Both => "Both",
        }
    }

    /// Whether the path's outlines burn.
    #[must_use]
    pub const fn path(self) -> bool {
        matches!(self, Self::Path | Self::Both)
    }

    /// Whether the stroke's outline burns.
    #[must_use]
    pub const fn stroke(self) -> bool {
        matches!(self, Self::Stroke | Self::Both)
    }
}

/// Whether operations of `kind` take Burns (`adrs.md` B2): every kind but Image.
#[must_use]
pub const fn takes_burn(kind: OperationKind) -> bool {
    !matches!(kind, OperationKind::Image)
}

/// The value an item burns with when neither it nor its operation sets one (Frage 465 B):
/// Stroke for a path with a width profile that draws a stroke (`profiled_stroke`) in a kind that
/// takes Burns, Path for everything else. Frage 465 A is this function returning Path.
#[must_use]
pub const fn built_in_burn(kind: OperationKind, profiled_stroke: bool) -> Burn {
    if takes_burn(kind) && profiled_stroke {
        Burn::Stroke
    } else {
        Burn::Path
    }
}

/// The nearest rule of `0101` criterion 12: the item's own value, then the operation's, then the
/// built-in default.
#[must_use]
pub fn burn_of(own: Option<Burn>, operation: Option<Burn>, built_in: Burn) -> Burn {
    own.or(operation).unwrap_or(built_in)
}

/// Reads a stored `burn.<key>` register (`adrs.md` B3).
///
/// # Errors
/// [`RecordDamage::BadValue`] for anything but one of the three texts: the item runs nothing in
/// that operation and the register is kept.
pub fn read_own_burn(value: &Value) -> Result<Burn, RecordDamage> {
    value
        .as_str()
        .and_then(Burn::parse)
        .ok_or(RecordDamage::BadValue)
}

/// The outline index of stroke loop `n` of a leaf: stroke loops sort after every path outline
/// (`adrs.md` B6, Path before Stroke) and are stored as `"s<n>"`.
pub const STROKE_OUTLINE: u32 = 1 << 31;

/// The outline index of stroke loop `n`.
#[must_use]
pub fn stroke_outline(n: usize) -> u32 {
    STROKE_OUTLINE
        | u32::try_from(n)
            .unwrap_or(STROKE_OUTLINE - 1)
            .min(STROKE_OUTLINE - 1)
}

/// The stored text of outline index `index`: `"<n>"` for a path outline, `"s<n>"` for a stroke
/// loop.
#[must_use]
pub fn outline_text(index: u32) -> String {
    if index & STROKE_OUTLINE == 0 {
        index.to_string()
    } else {
        format!("s{}", index & !STROKE_OUTLINE)
    }
}

/// The outline index a stored text names, `None` for any other text.
#[must_use]
pub fn parse_outline_text(text: &str) -> Option<u32> {
    let (stroke, digits) = text.strip_prefix('s').map_or((false, text), |d| (true, d));
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: u32 = digits.parse().ok()?;
    if n & STROKE_OUTLINE != 0 {
        return None;
    }
    Some(if stroke { n | STROKE_OUTLINE } else { n })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_three_values_read_back_and_nothing_else_reads() {
        for burn in Burn::ALL {
            assert_eq!(read_own_burn(&json!(burn.as_str())), Ok(burn));
        }
        assert_eq!(read_own_burn(&json!("Path")), Err(RecordDamage::BadValue));
        assert_eq!(read_own_burn(&json!(1)), Err(RecordDamage::BadValue));
        assert!(Burn::Both.path() && Burn::Both.stroke());
        assert!(!Burn::Path.stroke() && !Burn::Stroke.path());
    }

    /// Frage 465 B: Stroke only for a width-profile stroke in a kind that takes Burns.
    #[test]
    fn the_built_in_default_is_stroke_for_a_width_profile_only() {
        assert_eq!(built_in_burn(OperationKind::Cut, true), Burn::Stroke);
        assert_eq!(built_in_burn(OperationKind::CutOut, true), Burn::Stroke);
        assert_eq!(built_in_burn(OperationKind::Score, true), Burn::Stroke);
        assert_eq!(built_in_burn(OperationKind::Engrave, true), Burn::Stroke);
        assert_eq!(
            built_in_burn(OperationKind::EngraveOutline, true),
            Burn::Stroke
        );
        assert_eq!(built_in_burn(OperationKind::Cut, false), Burn::Path);
        assert_eq!(built_in_burn(OperationKind::Engrave, false), Burn::Path);
        assert_eq!(built_in_burn(OperationKind::Image, true), Burn::Path);
    }

    #[test]
    fn the_nearest_value_wins() {
        let s = Some(Burn::Stroke);
        assert_eq!(burn_of(Some(Burn::Path), s, Burn::Both), Burn::Path);
        assert_eq!(burn_of(None, s, Burn::Path), Burn::Stroke);
        assert_eq!(burn_of(None, None, Burn::Both), Burn::Both);
    }

    #[test]
    fn stroke_loops_sort_after_the_path_and_read_back() {
        assert!(stroke_outline(0) > 4_000);
        assert_eq!(outline_text(3), "3");
        assert_eq!(outline_text(stroke_outline(2)), "s2");
        assert_eq!(parse_outline_text("s2"), Some(stroke_outline(2)));
        assert_eq!(parse_outline_text("7"), Some(7));
        for bad in ["", "s", "x1", "-1", "s-1", "1s"] {
            assert_eq!(parse_outline_text(bad), None, "{bad}");
        }
    }
}
