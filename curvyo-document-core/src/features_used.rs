//! The `used` tests of the registry's features: whether a document holds a feature's keys
//! (`docs/guides/format-features.md` step 2), read from the stored values without the
//! extensions that type them.

use serde_json::Value;

use crate::document::Document;
use crate::manufacturing::FixtureParams;

const LASER: &str = "curvyo.laser";
const EMBROIDERY: &str = "curvyo.embroidery";
const CNC: &str = "curvyo.cnc";

/// The profile copies of the pages of `process`.
fn copies(document: &Document, process: &str) -> Vec<FixtureParams> {
    document
        .manufacturings()
        .into_iter()
        .filter(|m| m.process == process)
        .filter_map(|m| m.profile)
        .collect()
}

/// Whether some page holds a stock object (`specs/5mrn-cnc-stock-on-canvas` `adrs.md` ST3).
pub(crate) fn cnc_stock_object(document: &Document) -> bool {
    document.manufacturings().iter().any(|m| {
        m.process_values
            .contains_key(crate::features::CNC_STOCK_OBJECT_KEY)
    })
}

/// `cnc.reference_marks`: a CNC page holds the Reference marks register (`specs/x0k2-continue-job`
/// criterion 39, adrs X14): an older build ignores it and writes the job without the spots.
pub(crate) fn cnc_reference_marks(document: &Document) -> bool {
    document.manufacturings().iter().any(|m| {
        m.process == CNC
            && m.process_values
                .contains_key(crate::features::CNC_REFERENCE_MARKS_KEY)
    })
}

/// Whether an operation of a page of `process` satisfies `test` (its kind, its `op_settings`).
fn any_operation(
    document: &Document,
    process: &str,
    test: impl Fn(Option<&str>, Option<&Value>) -> bool,
) -> bool {
    document
        .manufacturings()
        .into_iter()
        .filter(|m| m.process == process)
        .filter_map(|m| document.operations(m.id).ok())
        .flatten()
        .any(|op| test(op.kind.as_deref(), op.settings.as_ref()))
}

fn settings_hold(document: &Document, key: &str) -> bool {
    any_operation(document, LASER, |_, settings| {
        settings.and_then(|s| s.get(key)).is_some()
    })
}

/// `machine.operation_output`: an operation of a laser or a CNC page holds `output` (ADR 0hq1).
pub(crate) fn machine_operation_output(document: &Document) -> bool {
    [LASER, CNC].into_iter().any(|process| {
        any_operation(document, process, |_, settings| {
            settings.and_then(|s| s.get("output")).is_some()
        })
    })
}

/// `laser.head_watts`: an operation's `op_settings` holds `set_for_w`.
pub(crate) fn laser_head_watts(document: &Document) -> bool {
    settings_hold(document, "set_for_w")
}

/// `laser.head_spot`: a head of a laser page's copy holds `spot_mm`.
pub(crate) fn laser_head_spot(document: &Document) -> bool {
    copies(document, LASER).iter().any(|copy| {
        copy.get("heads")
            .and_then(Value::as_array)
            .is_some_and(|heads| heads.iter().any(|h| h.get("spot_mm").is_some()))
    })
}

/// `laser.air_pump`: a laser page's copy holds `addons` (not an empty list), or an operation
/// holds `air_flow_pct`.
pub(crate) fn laser_air_pump(document: &Document) -> bool {
    copies(document, LASER).iter().any(|copy| {
        copy.get("addons")
            .is_some_and(|addons| addons.as_array().is_none_or(|list| !list.is_empty()))
    }) || settings_hold(document, "air_flow_pct")
}

/// Whether a page copy holds `program_header` or `program_footer` that is not an empty list.
fn holds_program_lines(copy: &FixtureParams) -> bool {
    ["program_header", "program_footer"].iter().any(|key| {
        copy.get(*key)
            .is_some_and(|lines| lines.as_array().is_none_or(|list| !list.is_empty()))
    })
}

/// `laser.program_lines`: a laser page's copy holds header or footer lines (ADR hg07).
pub(crate) fn laser_program_lines(document: &Document) -> bool {
    copies(document, LASER).iter().any(holds_program_lines)
}

/// `cnc.program_lines`: a CNC page's copy holds header or footer lines (ADR hg07).
pub(crate) fn cnc_program_lines(document: &Document) -> bool {
    copies(document, CNC).iter().any(holds_program_lines)
}

/// `cnc.tool_change`: a CNC page's copy holds a tool-change description (ADR 5r7c).
pub(crate) fn cnc_tool_change(document: &Document) -> bool {
    copies(document, CNC)
        .iter()
        .any(|copy| copy.get("change_setup").is_some_and(|v| !v.is_null()))
}

/// `cnc.tool_changer`: a CNC page's copy holds a tool changer (ADR qyhc).
pub(crate) fn cnc_tool_changer(document: &Document) -> bool {
    copies(document, CNC)
        .iter()
        .any(|copy| copy.get("changer").is_some_and(|v| !v.is_null()))
}

/// `cnc.fixture_height`: a CNC page's fixture holds a height or the page holds the Raise over
/// fixtures register (`specs/3q0n` S15-C1, ADR eaet).
pub(crate) fn cnc_fixture_height(document: &Document) -> bool {
    document
        .manufacturings()
        .iter()
        .filter(|m| m.process == CNC)
        .any(|m| {
            m.process_values
                .contains_key(crate::features::CNC_RAISE_OVER_FIXTURES_KEY)
                || m.fixtures.iter().any(|f| {
                    f.params
                        .contains_key(crate::features::CNC_FIXTURE_HEIGHT_KEY)
                })
        })
}

/// `laser.power_ramp`: a test grid's recipe has one row, the ramp shape (`specs/3q0n` S12-C1, ADR
/// p4a3 decision 9); older readers refuse a recipe of fewer than 2 rows.
pub(crate) fn laser_power_ramp(document: &Document) -> bool {
    let tree = document.loro().get_tree(crate::document::OBJECTS_TREE);
    crate::fragment::all_nodes(&tree).into_iter().any(|node| {
        crate::test_grid_codec::is_grid_group(&tree, node)
            && tree.get_meta(node).is_ok_and(|meta| {
                crate::test_grid_codec::plain(&meta, crate::test_grid_codec::KEY_TEST_GRID)
                    .and_then(|recipe| recipe.get("rows")?.get("count")?.as_u64())
                    == Some(1)
            })
    })
}

/// `laser.grblhal`: a laser page's copy names the output format `grblhal`.
pub(crate) fn laser_grblhal(document: &Document) -> bool {
    copies(document, LASER)
        .iter()
        .any(|copy| copy.get("output_format").and_then(Value::as_str) == Some("grblhal"))
}

/// `laser.gcode_dialects`: a laser page's copy names the output format `smoothie`, `fluidnc` or
/// `marlin` (`specs/bkdk-canonical-machine-interface` S4-C8).
pub(crate) fn laser_gcode_dialects(document: &Document) -> bool {
    copies(document, LASER).iter().any(|copy| {
        matches!(
            copy.get("output_format").and_then(Value::as_str),
            Some("smoothie" | "fluidnc" | "marlin")
        )
    })
}

/// `laser.reference_marks`: a laser page holds the Reference marks register (`specs/x0k2-continue-job`
/// criterion 37, adrs X14): an older build ignores it and writes the job without the marks.
pub(crate) fn laser_reference_marks(document: &Document) -> bool {
    document
        .manufacturings()
        .iter()
        .filter(|m| m.process == LASER)
        .any(|m| {
            m.process_values
                .contains_key(crate::features::LASER_REFERENCE_MARKS_KEY)
        })
}

/// `laser.stored_points`: a laser page holds a non-empty list of reference points
/// (`specs/0140-laser-positioning` criterion 15, `adrs.md` P4), or its Start is written as an
/// object (Stored point or an anchor). An empty list is never written.
pub(crate) fn laser_stored_points(document: &Document) -> bool {
    document
        .manufacturings()
        .iter()
        .filter(|m| m.process == LASER)
        .any(|m| {
            let points = m
                .process_values
                .get(crate::features::LASER_REFERENCE_POINTS_KEY)
                .and_then(Value::as_array)
                .is_some_and(|points| !points.is_empty());
            // The object form of Start (a stored point or an anchor) is read by this feature only.
            let object_start = m
                .process_values
                .get(crate::features::LASER_START_KEY)
                .is_some_and(Value::is_object);
            points || object_start
        })
}

/// `embroidery.lettering`: an embroidery page holds an operation of kind `lettering`.
pub(crate) fn embroidery_lettering(document: &Document) -> bool {
    any_operation(document, EMBROIDERY, |kind, _| kind == Some("lettering"))
}

/// Whether some image, or a clone with its own adjustments, stores a stack entry of `kind`,
/// switched on or not, whether this build reads the entry or not.
fn any_adjust_step(document: &Document, kind: &str) -> bool {
    document.object_ids().into_iter().any(|id| {
        document.stored_adjustments(id).is_some_and(|stored| {
            stored.steps.iter().any(|entry| match entry {
                crate::AdjustEntry::Unreadable(value) => {
                    value.get("kind").and_then(Value::as_str) == Some(kind)
                }
                readable => readable.step().is_some_and(|step| step.kind == kind),
            })
        })
    })
}

/// `image.laser_grey`: a picture's stack holds a step of kind `laser_grey` (`specs/cb8k`
/// criterion 13).
pub(crate) fn image_laser_grey(document: &Document) -> bool {
    any_adjust_step(document, "laser_grey")
}

/// `image.preset_laser_auto`: some image, or a clone with its own adjustments, has the Preset
/// `laser_auto` (`specs/cb8k` criterion 28).
pub(crate) fn image_preset_laser_auto(document: &Document) -> bool {
    document.object_ids().into_iter().any(|id| {
        document
            .stored_adjustments(id)
            .is_some_and(|stored| stored.preset.as_deref() == Some("laser_auto"))
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use serde_json::json;

    use crate::features::{REGISTRY, written};
    use crate::manufacturing::NewOutputPage;
    use crate::operation::NewOperation;
    use crate::units::DocumentSize;

    use super::*;

    fn page(d: &Document, process: &str, profile: &Value) -> crate::NodeId {
        d.add_output_page(NewOutputPage {
            process,
            label: "Page",
            profile: Some(profile.as_object().unwrap()),
            work_area: DocumentSize::from_mm(300.0, 200.0),
        })
        .unwrap()
        .kind
        .manufacturing()
        .unwrap()
    }

    fn operation(d: &Document, m: crate::NodeId, kind: &str, settings: &Value) {
        d.add_operation(
            m,
            &NewOperation {
                kind,
                name: kind,
                settings: Some(settings.as_object().unwrap()),
            },
            usize::MAX,
            &[],
        )
        .unwrap();
    }

    /// A 10 x 10 mm picture of one pixel.
    fn image(d: &Document) -> crate::NodeId {
        d.add_images(&[crate::NewImage {
            bytes: std::sync::Arc::from(&b"picture bytes"[..]),
            placement: crate::Affine::new(10.0, 0.0, 0.0, 10.0, 0.0, 0.0),
            name: "p.png".to_owned(),
        }])
        .unwrap()[0]
    }

    fn hold_points(d: &Document, page: crate::NodeId) {
        let points = json!([{ "name": "Jig", "at_um": [1_000, 2_000] }]);
        d.set_process_register(page, "reference_points", Some(&points), "Add point")
            .unwrap();
    }

    fn listed(d: &Document) -> Vec<String> {
        written(REGISTRY, d, &std::collections::BTreeMap::new())
            .into_keys()
            .collect()
    }

    /// A document holding every feature's keys lists every feature of the registry; the same keys
    /// on a page of another process, or an empty `addons`, list none.
    #[test]
    #[allow(clippy::too_many_lines)] // one document holding every feature's keys
    fn every_feature_is_listed_only_while_its_keys_are_held() {
        let d = Document::new(1);
        let elsewhere =
            json!({ "output_format": "grblhal", "addons": [{}], "heads": [{ "spot_mm": 0.1 }] });
        let cnc = page(&d, "curvyo.cnc", &elsewhere);
        operation(
            &d,
            cnc,
            "lettering",
            &json!({ "set_for_w": 10.0, "air_flow_pct": 5 }),
        );
        let laser = page(
            &d,
            LASER,
            &json!({ "output_format": "grbl", "addons": [], "program_header": [] }),
        );
        // Lines on a page of another process belong to no feature of the laser or the CNC.
        let embroidery = page(&d, EMBROIDERY, &json!({ "program_header": ["G54"] }));
        assert!(listed(&d).is_empty(), "{:?}", listed(&d));

        let mut every = elsewhere.clone();
        every["program_footer"] = json!(["M9"]);
        let laser_all = page(&d, LASER, &every);
        page(&d, LASER, &json!({ "output_format": "fluidnc" }));
        page(&d, "curvyo.cnc", &json!({ "program_header": ["G54"] }));
        page(
            &d,
            "curvyo.cnc",
            &json!({ "change_setup": { "scenario": "manual" } }),
        );
        page(
            &d,
            "curvyo.cnc",
            &json!({ "changer": { "path": "written" } }),
        );
        operation(
            &d,
            laser,
            "cut",
            &json!({ "set_for_w": 10.0, "air_flow_pct": 5 }),
        );
        operation(&d, laser_all, "cut", &json!({}));
        // An `output` on a CNC operation lists `machine.operation_output`.
        operation(&d, cnc, "profile", &json!({ "output": { "n": 1 } }));
        operation(&d, embroidery, "lettering", &json!({ "trim": "never" }));
        d.set_process_register(
            cnc,
            "stock_object",
            Some(&json!({ "node": "1@1" })),
            "Stock",
        )
        .unwrap();
        hold_points(&d, laser_all);
        for page in [cnc, laser_all] {
            d.set_process_register(
                page,
                "reference_marks",
                Some(&json!({ "on": true })),
                "Reference marks on",
            )
            .unwrap();
        }
        d.set_process_register(
            cnc,
            "raise_over_fixtures",
            Some(&json!(false)),
            "Raise over fixtures",
        )
        .unwrap();
        let picture = image(&d);
        let laser_grey = |enabled| {
            crate::AdjustEntry::Step(crate::AdjustStep {
                kind: "laser_grey".into(),
                enabled,
                fields: [
                    ("radius_um".to_owned(), 400),
                    ("contrast_pct".to_owned(), 60),
                ]
                .into(),
            })
        };
        assert!(!image_laser_grey(&d));
        d.edit_image_adjustments(
            picture,
            &crate::AdjustmentsWrite {
                steps: Some(vec![laser_grey(false)]),
                ..crate::AdjustmentsWrite::default()
            },
        )
        .unwrap();
        assert!(image_laser_grey(&d), "switched off counts too");
        assert!(!image_preset_laser_auto(&d));
        d.edit_image_adjustments(
            picture,
            &crate::AdjustmentsWrite {
                preset: Some("laser_auto".into()),
                ..crate::AdjustmentsWrite::default()
            },
        )
        .unwrap();
        assert!(image_preset_laser_auto(&d));
        let mut all: Vec<_> = REGISTRY.iter().map(|f| f.name.to_owned()).collect();
        // `laser.power_ramp` is held by a test grid, which `power_ramp_format.rs` builds.
        all.retain(|name| name != "laser.power_ramp");
        all.sort();
        assert_eq!(listed(&d), all);
    }
}
