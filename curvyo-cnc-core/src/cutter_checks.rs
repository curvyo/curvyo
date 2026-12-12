//! The warn lines of an operation's cutter (`specs/hhhm-cnc-materials` criteria 8, 9, `adrs.md`
//! MR8): a flat end mill without a centre cut that plunges, a flute form that does not suit the
//! depth, and a spindle speed outside the machine's range; one line each, never a block.

use crate::gcode::number;
use crate::operation::OpKind;
use crate::profile::CncValues;
use crate::tools::{FluteForm, Tool, ToolKind};
use crate::units::Rpm;

/// The longest warn line, in characters.
const LINE_LIMIT: usize = 70;
/// How much deeper than twice its diameter a downcut cutter may cut before the line shows: none
/// (the comparison is exact in mm, a tolerance of a nanometre).
const DEPTH_TOLERANCE_MM: f64 = 1e-9;

/// `text` cut to `keep` characters with an ellipsis.
fn cut(text: &str, keep: usize) -> String {
    if text.chars().count() <= keep {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(keep.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// The line `build` makes from the tool name, kept to 70 characters: the name is cut first, down
/// to 12 characters (`no_feeds_text`'s rule).
fn fitted(name: &str, build: impl Fn(&str) -> String) -> String {
    let mut keep = name.chars().count();
    while build(&cut(name, keep)).chars().count() > LINE_LIMIT && keep > 12 {
        keep -= 1;
    }
    build(&cut(name, keep))
}

/// A whole number with thousands commas: 18000 as "18,000".
#[must_use]
pub fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "Flat 6 mm has no centre cut: pre-drill or start off the part." for a flat end mill without a
/// centre cut in an operation that enters by straight plunge: a Profile, a Pocket or a Drill
/// operation (criterion 8, finding 11). Never for a drill, a ball end mill, a V-bit or a V-carve.
#[must_use]
pub fn centre_cut_line(tool: &Tool, plunges: bool) -> Option<String> {
    (tool.kind == ToolKind::Flat && !tool.centre_cutting && plunges).then(|| {
        fitted(&tool.name(), |name| {
            format!("{name} has no centre cut: pre-drill or start off the part.")
        })
    })
}

/// The flute-form line of a Profile, Pocket, Bore or Dogbone slot of `depth` mm (criterion 9): "Downcut 3 mm: chips
/// pack at this depth." for a spiral downcut tool deeper than twice its diameter, and "Upcut 3 mm
/// may lift the top face of a sheet." for a spiral upcut tool cutting through a stock of
/// `stock_thickness` mm (only while a stock exists). No number is derived from the form.
#[must_use]
pub fn flute_form_line(
    tool: &Tool,
    kind: OpKind,
    depth: f64,
    stock_thickness: Option<f64>,
) -> Option<String> {
    if !matches!(
        kind,
        OpKind::Profile | OpKind::Pocket | OpKind::Bore | OpKind::Dogbone
    ) {
        return None;
    }
    let d = tool.diameter.get();
    match tool.flute_form {
        FluteForm::SpiralDown if depth > 2.0 * d + DEPTH_TOLERANCE_MM => Some(format!(
            "Downcut {} mm: chips pack at this depth.",
            number(d)
        )),
        FluteForm::SpiralUp if stock_thickness.is_some_and(|t| depth >= t - DEPTH_TOLERANCE_MM) => {
            Some(format!(
                "Upcut {} mm may lift the top face of a sheet.",
                number(d)
            ))
        }
        _ => None,
    }
}

/// "Depth is more than the tool's cutting length" for a Pocket or a Bore of `depth` mm on a tool
/// that has a Cutting length (`specs/0161-cnc-output` criterion 143, `bn46` criterion 44). Only
/// V-bits have one so far and neither kind takes a V-bit, so the line waits for the first tool
/// kind with a Cutting length that they take.
#[must_use]
pub fn cutting_length_line(tool: &Tool, kind: OpKind, depth: f64) -> Option<String> {
    let length = tool.cutting_length?;
    (matches!(kind, OpKind::Pocket | OpKind::Bore) && depth > length.get() + DEPTH_TOLERANCE_MM)
        .then(|| "Depth is more than the tool's cutting length".to_owned())
}

/// "Flat 3.175 mm runs at 18000 rpm, over the machine's 12000 rpm." for a tool whose own number
/// (Tool, Typed or Default source) lies outside the machine's spindle range; under the minimum
/// only while the minimum is above 0. Typed numbers are never changed (criterion 14).
#[must_use]
pub fn spindle_range_line(tool: &Tool, rpm: Rpm, values: &CncValues) -> Option<String> {
    let side = if rpm > values.spindle_max {
        ("over", values.spindle_max)
    } else if rpm < values.spindle_min {
        ("under", values.spindle_min)
    } else {
        return None;
    };
    Some(fitted(&tool.name(), |name| {
        format!(
            "{name} runs at {} rpm, {} the machine's {} rpm.",
            rpm.get(),
            side.0,
            side.1.get()
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtins::GENERIC_GRBL_ROUTER;
    use crate::units::ToolDiameter;

    fn flat(d: f64) -> Tool {
        let mut tool = Tool::new_of(ToolKind::Flat, "t");
        tool.diameter = ToolDiameter::new(d).unwrap();
        tool
    }

    #[test]
    fn c8_a_flat_without_a_centre_cut_warns_where_it_plunges_and_never_elsewhere() {
        let mut tool = flat(6.0);
        assert_eq!(centre_cut_line(&tool, true), None);
        tool.centre_cutting = false;
        let line = "Flat 6 mm has no centre cut: pre-drill or start off the part.";
        assert_eq!(centre_cut_line(&tool, true).as_deref(), Some(line));
        assert_eq!(centre_cut_line(&tool, false), None, "a ramp or a helix");
        assert_eq!(line.chars().count(), 61);
        for kind in [ToolKind::Ball, ToolKind::VBit, ToolKind::Drill] {
            let mut other = Tool::new_of(kind, "o");
            other.centre_cutting = false;
            assert_eq!(centre_cut_line(&other, true), None, "{kind:?}");
        }
        let mut long = flat(6.0);
        long.centre_cutting = false;
        long.named = Some("A very long name of a tool that goes on and on".to_owned());
        assert!(centre_cut_line(&long, true).unwrap().chars().count() <= 70);
    }

    #[test]
    fn c9_the_flute_form_warns_only_where_it_matters() {
        let mut down = flat(3.0);
        down.flute_form = FluteForm::SpiralDown;
        assert_eq!(
            flute_form_line(&down, OpKind::Profile, 6.0, None),
            None,
            "2 x d is allowed"
        );
        assert_eq!(
            flute_form_line(&down, OpKind::Pocket, 6.1, None).as_deref(),
            Some("Downcut 3 mm: chips pack at this depth.")
        );
        assert_eq!(flute_form_line(&down, OpKind::Drill, 20.0, None), None);
        let mut up = flat(3.0);
        up.flute_form = FluteForm::SpiralUp;
        assert_eq!(
            flute_form_line(&up, OpKind::Profile, 10.0, None),
            None,
            "no stock"
        );
        assert_eq!(flute_form_line(&up, OpKind::Profile, 5.9, Some(6.0)), None);
        assert_eq!(
            flute_form_line(&up, OpKind::Profile, 6.0, Some(6.0)).as_deref(),
            Some("Upcut 3 mm may lift the top face of a sheet.")
        );
        assert_eq!(
            flute_form_line(&flat(3.0), OpKind::Profile, 50.0, Some(6.0)),
            None
        );
    }

    #[test]
    fn c143_a_pocket_deeper_than_the_bits_cutting_length_warns() {
        let mut v = Tool::new_of(ToolKind::VBit, "v");
        v.cutting_length = crate::units::CuttingLength::new(2.0);
        let line = Some("Depth is more than the tool's cutting length");
        assert_eq!(
            cutting_length_line(&v, OpKind::Pocket, 2.5).as_deref(),
            line
        );
        assert_eq!(cutting_length_line(&v, OpKind::Bore, 2.5).as_deref(), line);
        assert_eq!(
            cutting_length_line(&v, OpKind::Pocket, 2.0),
            None,
            "at the length"
        );
        assert_eq!(
            cutting_length_line(&v, OpKind::Profile, 5.0),
            None,
            "Pocket and Bore only"
        );
        assert_eq!(
            cutting_length_line(&flat(3.0), OpKind::Pocket, 50.0),
            None,
            "no Cutting length, no line"
        );
    }

    #[test]
    fn c13_the_spindle_range_line_names_the_side_and_the_numbers() {
        let mut values = GENERIC_GRBL_ROUTER.profile().values;
        let mut tool = flat(3.175);
        let rpm = |n| Rpm::new(n).unwrap();
        assert_eq!(spindle_range_line(&tool, rpm(12_000), &values), None);
        assert_eq!(
            spindle_range_line(&tool, rpm(18_000), &values).as_deref(),
            Some("Flat 3.175 mm runs at 18000 rpm, over the machine's 12000 rpm.")
        );
        assert_eq!(
            spindle_range_line(&tool, rpm(0), &values),
            None,
            "minimum 0 never limits"
        );
        values.spindle_min = rpm(2_000);
        assert_eq!(
            spindle_range_line(&tool, rpm(1_000), &values).as_deref(),
            Some("Flat 3.175 mm runs at 1000 rpm, under the machine's 2000 rpm.")
        );
        tool.named = Some("n".repeat(60));
        assert!(
            spindle_range_line(&tool, rpm(1_000), &values)
                .unwrap()
                .chars()
                .count()
                <= 70
        );
    }
}
