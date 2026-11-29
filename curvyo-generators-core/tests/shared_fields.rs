//! Spec `0167` criterion 16 (Frage 474 A, ADR 0106 Amendment 1 decision 5): every field the hinge
//! box shares with the Box, the Rounded box and the Path box has the same label, key, kind with
//! its bounds, step and decimals, automatic flag, track, default and group there, but for the
//! named exemptions.

#![allow(clippy::unwrap_used)]

use curvyo_extension_core::{Contribution, Param};
use curvyo_generators_core::{BOX, HINGE_BOX, PATH_BOX, ROUNDED_BOX, manifest};

/// The rows of `kind` with their group label.
fn rows(kind: &str) -> Vec<(&'static str, Param)> {
    manifest()
        .contributions
        .into_iter()
        .find_map(|c| match c {
            Contribution::Generator(k) if k.id == kind => Some(k),
            _ => None,
        })
        .unwrap()
        .groups
        .into_iter()
        .flat_map(|g| g.params.into_iter().map(move |p| (g.label, p)))
        .collect()
}

/// The named exemptions: (key, what may differ).
fn exempt(key: &str, field: &str) -> bool {
    match field {
        // Box 100, Rounded and Hinge 120; Offset is the hinge box's pattern (spec criterion 1).
        "default" => matches!(key, "inner_width" | "slit_pattern"),
        // "Thickness" (Box, Hinge) against "Wall thickness" (Rounded, Path).
        "label" | "tooltip" => key == "thickness",
        // The slit rows sit under the Hinge heading here, under Slits elsewhere.
        "group" => matches!(
            key,
            "slit_pattern" | "slit_width" | "slit_spacing" | "slit_rows"
        ),
        _ => false,
    }
}

#[test]
fn every_shared_field_is_the_same_row_in_every_box_that_has_it() {
    let hinge = rows(HINGE_BOX);
    let mut compared = 0;
    for other in [BOX, ROUNDED_BOX, PATH_BOX] {
        let theirs = rows(other);
        for (group, mine) in &hinge {
            let Some((their_group, row)) = theirs.iter().find(|(_, p)| p.key == mine.key) else {
                continue;
            };
            compared += 1;
            let key = mine.key;
            let checks: [(&str, bool); 6] = [
                ("label", mine.label == row.label),
                ("tooltip", mine.tooltip == row.tooltip),
                ("kind", mine.kind == row.kind),
                ("track", mine.track == row.track),
                ("default", mine.default == row.default),
                ("group", group == their_group),
            ];
            for (field, same) in checks {
                assert!(
                    same || exempt(key, field),
                    "{key}: {field} differs from the {other}: {mine:?} against {row:?}"
                );
            }
        }
    }
    // Size, thickness, kerf, clearance, the Advanced joint rows, the hollow, the seat, the gap and
    // the slit rows all found a partner.
    assert!(compared >= 30, "{compared}");
    // The Box's Joint size is the hinge box's: key, label and range (`JointSize::Finger`).
    let finger = |kind: &str| {
        rows(kind)
            .into_iter()
            .find(|(_, p)| p.key == "finger_width")
            .map(|(_, p)| p.kind)
    };
    assert_eq!(finger(HINGE_BOX), finger(BOX));
}
