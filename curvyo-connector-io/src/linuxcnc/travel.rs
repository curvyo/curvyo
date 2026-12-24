//! The travel of the machine as the INI's limits name it, for the height a continue retracts to.

use curvyo_connector_core::TravelBox;

/// The value of `key` in the first of `sections` that has it.
fn limit(text: &str, sections: [&str; 2], key: &str) -> Option<f64> {
    let mut inside: Option<usize> = None;
    let mut found: [Option<f64>; 2] = [None, None];
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.split(']').next()) {
            inside = sections
                .iter()
                .position(|s| s.eq_ignore_ascii_case(name.trim()));
            continue;
        }
        let (Some(at), Some((name, value))) = (inside, line.split_once('=')) else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case(key) {
            let number = value.split(['#', ';']).next().unwrap_or("").trim();
            found[at] = number.parse::<f64>().ok().filter(|v| v.is_finite());
        }
    }
    found[0].or(found[1])
}

/// How many millimetres one unit of the INI's limits is: `[TRAJ] LINEAR_UNITS` says `mm` or
/// `metric` (1), `inch`, `in` or `imperial` (25.4); anything else, or none, is not known.
fn millimetres_per_unit(text: &str) -> Option<f64> {
    let mut inside = false;
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.split(']').next()) {
            inside = name.trim().eq_ignore_ascii_case("TRAJ");
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        if inside && name.trim().eq_ignore_ascii_case("LINEAR_UNITS") {
            let word = value.split(['#', ';']).next().unwrap_or("").trim();
            return match word.to_ascii_lowercase().as_str() {
                "mm" | "metric" => Some(1.0),
                "inch" | "in" | "imperial" => Some(25.4),
                _ => None,
            };
        }
    }
    None
}

/// The box of the INI's `MIN_LIMIT` and `MAX_LIMIT` of X, Y and Z (`[AXIS_n]`, else the joint's
/// section) in millimetres; `None` unless the three axes name both and the units are known.
#[must_use]
pub(super) fn travel_box(text: &str) -> Option<TravelBox> {
    let scale = millimetres_per_unit(text)?;
    let axis = |name: &str, joint: &str| -> Option<[f64; 2]> {
        let sections = [name, joint];
        Some([
            limit(text, sections, "MIN_LIMIT")? * scale,
            limit(text, sections, "MAX_LIMIT")? * scale,
        ])
    };
    let x = axis("AXIS_X", "JOINT_0")?;
    let y = axis("AXIS_Y", "JOINT_1")?;
    let z = axis("AXIS_Z", "JOINT_2")?;
    Some(TravelBox {
        min: [x[0], y[0]],
        max: [x[1], y[1]],
        z: Some(z),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_of_the_three_axes_make_the_box() {
        let ini = "[TRAJ]\nLINEAR_UNITS = mm\n[AXIS_X]\nMIN_LIMIT = -1 # c\nMAX_LIMIT = 300\n[AXIS_Y]\nMIN_LIMIT=0\nMAX_LIMIT=200\n[JOINT_2]\nMIN_LIMIT = -80\nMAX_LIMIT = 5\n";
        let travel = travel_box(ini).unwrap();
        assert_eq!(travel.min, [-1.0, 0.0]);
        assert_eq!(travel.max, [300.0, 200.0]);
        assert_eq!(travel.z, Some([-80.0, 5.0]));
    }

    #[test]
    fn a_missing_axis_gives_no_box() {
        assert!(
            travel_box("[TRAJ]\nLINEAR_UNITS = mm\n[AXIS_X]\nMIN_LIMIT = 0\nMAX_LIMIT = 1\n")
                .is_none()
        );
    }

    fn limits(units: &str) -> String {
        format!(
            "[TRAJ]\nLINEAR_UNITS = {units}\n[AXIS_X]\nMIN_LIMIT = 0\nMAX_LIMIT = 10\n[AXIS_Y]\nMIN_LIMIT = 0\nMAX_LIMIT = 8\n[AXIS_Z]\nMIN_LIMIT = -4\nMAX_LIMIT = 0\n"
        )
    }

    #[test]
    fn an_inch_ini_is_scaled_to_millimetres_and_unknown_units_give_no_box() {
        let travel = travel_box(&limits("inch")).unwrap();
        assert_eq!(travel.max, [254.0, 203.2]);
        assert_eq!(travel.z, Some([-101.6, 0.0]));
        assert_eq!(travel_box(&limits("metric")).unwrap().z, Some([-4.0, 0.0]));
        assert!(travel_box(&limits("furlong")).is_none());
        let none = "[AXIS_X]\nMIN_LIMIT = 0\nMAX_LIMIT = 10\n[AXIS_Y]\nMIN_LIMIT = 0\nMAX_LIMIT = 8\n[AXIS_Z]\nMIN_LIMIT = -4\nMAX_LIMIT = 0\n";
        assert!(travel_box(none).is_none(), "no units named");
    }
}
