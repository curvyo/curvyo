//! The registry of project file features and the rule an open applies to a file's feature list
//! (ADR dqvc): which content beyond the baseline a file may carry, and at which level.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::document::Document;
use crate::error::OpenError;
use crate::features_used;

/// What an older build does with a feature it does not know (ADR dqvc decision 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Ignored on read, kept on save; the file stays fully editable.
    Optional,
    /// Opens and shows, saving is switched off.
    Readonly,
    /// Refused, naming the feature.
    Required,
}

/// One feature of the registry. A key written without an entry here fails the registry test.
pub struct Feature {
    /// The stable name, `<area>.<thing>` (never reused for a changed meaning).
    pub name: &'static str,
    /// How many times the feature's own format changed (1 at the start).
    pub v: u32,
    /// What a build that does not know this version does.
    pub level: Level,
    /// The first release that has this version, named in the refusal.
    pub since: &'static str,
    /// Whether `document` uses the feature now; the writer lists it only then.
    pub used: fn(&Document) -> bool,
}

/// The CNC page register naming the object that is the page's stock (`specs/5mrn-cnc-stock-on-canvas`
/// `adrs.md` ST1, ST3). Opaque here; `curvyo-cnc-core` reads it.
pub const CNC_STOCK_OBJECT_KEY: &str = "x.curvyo.cnc.stock_object";

/// The key a CNC page's fixture holds its height under, in its parameter values
/// (`specs/3q0n` S15-C1, ADR eaet decision 1): `{ "mm": 20.0, "origin": "typed" }`.
pub const CNC_FIXTURE_HEIGHT_KEY: &str = "x.curvyo.cnc.fixture_height";

/// The CNC page register of the Raise over fixtures switch (S15-C1), written only when the
/// maker changed it.
pub const CNC_RAISE_OVER_FIXTURES_KEY: &str = "x.curvyo.cnc.raise_over_fixtures";

/// The laser page register of the Reference marks (`specs/x0k2-continue-job` adrs X14): absent is off,
/// `{"on": true}` the default places, `{"on": true, "at_um": [[x, y], [x, y]]}` a moved pair in page µm.
pub const LASER_REFERENCE_MARKS_KEY: &str = "x.curvyo.laser.reference_marks";

/// The laser page register of the page's reference points (`specs/0140-laser-positioning` `adrs.md`
/// P4): a list of `{"name", "at_um": [x, y]}`; absent while the list is empty.
pub const LASER_REFERENCE_POINTS_KEY: &str = "x.curvyo.laser.reference_points";
/// The laser page's Start register; its object form (a stored point or an anchor) belongs to the
/// feature `laser.stored_points`.
pub const LASER_START_KEY: &str = "x.curvyo.laser.start";

/// The CNC page register of the Reference marks (`specs/x0k2-continue-job` adrs X14): absent is off,
/// `{"on": true}` the default places, `{"on": true, "at_um": [[x, y], [x, y]]}` a moved pair in page µm.
pub const CNC_REFERENCE_MARKS_KEY: &str = "x.curvyo.cnc.reference_marks";

/// The release named by the features built before the first release (Proposal: the workspace
/// version the first release will carry).
const FIRST_RELEASE: &str = "0.1.0";

/// Every feature this build writes and reads. The baseline (everything up to format 110) is no
/// feature; a story that adds content to the file adds an entry here (`docs/guides/format-features.md`).
/// Why each has its level: `specs/qg91-machine-heads/adrs.md` H23, `specs/0160-embroidery/adrs.md`
/// EM75.
pub const REGISTRY: &[Feature] = &[
    // An older build sees a plain closed shape no operation names: it cuts nothing different.
    Feature {
        name: "cnc.stock_object",
        v: 1,
        level: Level::Optional,
        since: FIRST_RELEASE,
        used: features_used::cnc_stock_object,
    },
    // `set_for_w` in a laser operation's `op_settings`: an older build reads the settings as
    // damaged (the operation runs nothing, named in the checks) and rewrites them on an edit.
    Feature {
        name: "laser.head_watts",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::laser_head_watts,
    },
    // `spot_mm` on a head of the copy's `heads`: an older build burns the same but drops the spot
    // on its next edit of the copy.
    Feature {
        name: "laser.head_spot",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::laser_head_spot,
    },
    // The copy's `addons` and an operation's `air_flow_pct`: an older build runs no pump, drops the
    // add-on on an edit of the copy and reads the flow's settings as damaged.
    Feature {
        name: "laser.air_pump",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::laser_air_pump,
    },
    // An operation's `output` (bkdk slice 2b, ADR 0hq1): an older build would write the job without
    // the switch, so it shows the file view only (Send and Export are off for it).
    Feature {
        name: "machine.operation_output",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::machine_operation_output,
    },
    // The copy's `output_format` `grblhal`: an older build reads the machine as damaged (Start is
    // blocked) and would write another format on an edit of the copy.
    Feature {
        name: "laser.grblhal",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::laser_grblhal,
    },
    // The copy's `output_format` `smoothie`, `fluidnc` or `marlin` (bkdk slice 4): an older build
    // reads the machine as damaged, so it never exports the job as GRBL, and shows it view only.
    Feature {
        name: "laser.gcode_dialects",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::laser_gcode_dialects,
    },
    // The copy's `program_header` and `program_footer` (ADR hg07): an older build writes the job
    // file without the lines and drops them on an edit of the copy.
    Feature {
        name: "laser.program_lines",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::laser_program_lines,
    },
    Feature {
        name: "cnc.program_lines",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::cnc_program_lines,
    },
    // The copy's `change_setup` (`specs/3q0n` slice 7, ADR 5r7c): an older build writes the job
    // file without the plate or sensor moves, so it must not export or send it.
    Feature {
        name: "cnc.tool_change",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::cnc_tool_change,
    },
    // The copy's `changer` (`specs/3q0n` slice 9, ADR qyhc): an older build writes the job file
    // without the magazine moves, so it must not export or send it.
    Feature {
        name: "cnc.tool_changer",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::cnc_tool_changer,
    },
    // A CNC page's fixture height and its Raise over fixtures switch (`specs/3q0n` slice 15, ADR
    // eaet): an older build writes the job file without the hops over the fixtures and would
    // drop the heights on an edit, so it must not export or send it.
    Feature {
        name: "cnc.fixture_height",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::cnc_fixture_height,
    },
    // A test grid with one row, the power ramp (`specs/3q0n` S12-C1, ADR p4a3 decision 9): an
    // older build refuses a recipe of fewer than 2 rows per axis and would lose it.
    Feature {
        name: "laser.power_ramp",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::laser_power_ramp,
    },
    // The laser page's Reference marks register (`specs/x0k2-continue-job` criterion 37, adrs X14): an
    // older build ignores it and writes the job without the two crosses; everything else burns right.
    Feature {
        name: "laser.reference_marks",
        v: 1,
        level: Level::Optional,
        since: FIRST_RELEASE,
        used: features_used::laser_reference_marks,
    },
    // The laser page's reference points (`specs/0140-laser-positioning` criterion 15, `adrs.md` P4): an
    // older build ignores the list and keeps it; nothing it draws, cuts or burns changes (a Start it
    // cannot read is already damage and blocks).
    Feature {
        name: "laser.stored_points",
        v: 1,
        level: Level::Optional,
        since: FIRST_RELEASE,
        used: features_used::laser_stored_points,
    },
    // The CNC page's Reference marks register (`specs/x0k2-continue-job` criterion 39, adrs X14): an older
    // build ignores it and writes the job without the two spots; everything else cuts right.
    Feature {
        name: "cnc.reference_marks",
        v: 1,
        level: Level::Optional,
        since: FIRST_RELEASE,
        used: features_used::cnc_reference_marks,
    },
    // An embroidery operation of kind `lettering` (with `trim` in `op_settings`): a new operation
    // kind, which an older build shows as unknown and skips (ADR dqvc decision 4).
    Feature {
        name: "embroidery.lettering",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::embroidery_lettering,
    },
    // A picture's stack holding a step of kind `laser_grey` (`specs/cb8k` criterion 13, `adrs.md`
    // L5): an older build keeps the unknown kind, does not run it and counts it in the check
    // line; it could show the picture but would burn it without the step.
    Feature {
        name: "image.laser_grey",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::image_laser_grey,
    },
    // A picture whose Preset is Laser (auto) (`specs/cb8k` criterion 28, `adrs.md` L5): an older
    // build reads the unknown preset as Expert with its damage counted in the check line; it
    // could show the picture but would burn it without the preset's steps.
    Feature {
        name: "image.preset_laser_auto",
        v: 1,
        level: Level::Readonly,
        since: FIRST_RELEASE,
        used: features_used::image_preset_laser_auto,
    },
];

/// One entry of the manifest's `features` map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureEntry {
    /// The feature's own version in this file.
    pub v: u32,
    /// What an older build does.
    pub level: Level,
    /// The first release with this version, for the message of an older build.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub since: String,
}

/// Why a file opens but cannot be saved by this build: it uses a `readonly` feature this build
/// does not know (ADR dqvc decision 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadOnlyNotice {
    /// The feature's name.
    pub feature: String,
    /// The first release that has it, when the file says.
    pub since: Option<String>,
}

fn known_version(registry: &[Feature], name: &str) -> u32 {
    registry.iter().find(|f| f.name == name).map_or(0, |f| f.v)
}

/// Applies the open rule to a file's feature list: a `required` feature this build does not know
/// (or knows at a lower version) refuses the file, a `readonly` one returns the notice, an
/// `optional` one passes.
///
/// # Errors
/// [`OpenError::FeatureRequired`] for the first unknown `required` feature in name order.
pub(crate) fn check(
    registry: &[Feature],
    entries: &BTreeMap<String, FeatureEntry>,
) -> Result<Option<ReadOnlyNotice>, OpenError> {
    let mut notice = None;
    for (name, entry) in entries {
        if entry.v <= known_version(registry, name) {
            continue;
        }
        let since = (!entry.since.is_empty()).then(|| entry.since.clone());
        match entry.level {
            Level::Optional => {}
            Level::Readonly => {
                notice.get_or_insert(ReadOnlyNotice {
                    feature: name.clone(),
                    since,
                });
            }
            Level::Required => {
                return Err(OpenError::FeatureRequired {
                    feature: name.clone(),
                    since,
                });
            }
        }
    }
    Ok(notice)
}

/// The feature list this build would write for `document`: what a shared session tells its peers
/// (ADR dqvc, Sync). The entries of an opened file this build cannot judge are not included.
#[must_use]
pub fn used_features(document: &Document) -> BTreeMap<String, FeatureEntry> {
    written(REGISTRY, document, &BTreeMap::new())
}

/// The open rule of this build's [`REGISTRY`] applied to a peer's feature list, as the join does:
/// the notice for the first unknown `readonly` feature; an unknown `required` one is returned as
/// the notice too, because a session that is already joined cannot be refused, only paused.
#[must_use]
pub fn peer_feature_notice(entries: &BTreeMap<String, FeatureEntry>) -> Option<ReadOnlyNotice> {
    match check(REGISTRY, entries) {
        Ok(notice) => notice,
        Err(OpenError::FeatureRequired { feature, since }) => {
            Some(ReadOnlyNotice { feature, since })
        }
        Err(_) => None,
    }
}

/// Whether the list holds a feature this build does not know, or knows at a lower version.
pub(crate) fn has_unknown(registry: &[Feature], entries: &BTreeMap<String, FeatureEntry>) -> bool {
    entries
        .iter()
        .any(|(name, entry)| entry.v > known_version(registry, name))
}

/// The feature list a save writes: the features `document` uses, plus every entry of the opened
/// file this build does not know (or knows at a lower version), which it cannot judge and so
/// never drops (ADR dqvc decision 9).
pub(crate) fn written(
    registry: &[Feature],
    document: &Document,
    kept: &BTreeMap<String, FeatureEntry>,
) -> BTreeMap<String, FeatureEntry> {
    let mut out: BTreeMap<String, FeatureEntry> = kept
        .iter()
        .filter(|(name, entry)| entry.v > known_version(registry, name))
        .map(|(name, entry)| (name.clone(), entry.clone()))
        .collect();
    for feature in registry {
        if !out.contains_key(feature.name) && (feature.used)(document) {
            out.insert(
                feature.name.to_owned(),
                FeatureEntry {
                    v: feature.v,
                    level: feature.level,
                    since: feature.since.to_owned(),
                },
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(v: u32, level: Level) -> FeatureEntry {
        FeatureEntry {
            v,
            level,
            since: "1.4".into(),
        }
    }

    fn known(name: &'static str, v: u32, used: bool) -> Feature {
        fn yes(_: &Document) -> bool {
            true
        }
        fn no(_: &Document) -> bool {
            false
        }
        Feature {
            name,
            v,
            level: Level::Optional,
            since: "1.0",
            used: if used { yes } else { no },
        }
    }

    #[test]
    fn an_unknown_optional_feature_passes_and_a_known_one_at_its_version_too() {
        let registry = [known("a.b", 2, false)];
        let map = BTreeMap::from([
            ("x.y".to_owned(), entry(1, Level::Optional)),
            ("a.b".to_owned(), entry(2, Level::Required)),
        ]);
        assert_eq!(check(&registry, &map), Ok(None));
    }

    #[test]
    fn an_unknown_readonly_feature_gives_the_notice_and_a_newer_version_of_a_known_one_too() {
        let registry = [known("a.b", 1, false)];
        let map = BTreeMap::from([("a.b".to_owned(), entry(2, Level::Readonly))]);
        assert_eq!(
            check(&registry, &map),
            Ok(Some(ReadOnlyNotice {
                feature: "a.b".into(),
                since: Some("1.4".into())
            }))
        );
    }

    #[test]
    fn an_unknown_required_feature_refuses_and_names_it() {
        let map = BTreeMap::from([
            ("a.b".to_owned(), entry(1, Level::Readonly)),
            ("c.d".to_owned(), entry(1, Level::Required)),
        ]);
        assert_eq!(
            check(&[], &map),
            Err(OpenError::FeatureRequired {
                feature: "c.d".into(),
                since: Some("1.4".into())
            })
        );
    }

    #[test]
    fn a_save_lists_the_used_features_and_keeps_what_it_cannot_judge() {
        let registry = [known("a.used", 1, true), known("a.unused", 1, false)];
        let kept = BTreeMap::from([
            ("x.future".to_owned(), entry(3, Level::Optional)),
            ("a.unused".to_owned(), entry(1, Level::Optional)),
        ]);
        let out = written(&registry, &Document::new(1), &kept);
        let names: Vec<_> = out.keys().map(String::as_str).collect();
        // The unused known feature is dropped (this build can see it is unused); the unknown one stays.
        assert_eq!(names, ["a.used", "x.future"]);
        assert_eq!(out["x.future"], entry(3, Level::Optional));
    }

    /// The registry's own invariants: names are unique and shaped `<area>.<thing>`, versions start at 1.
    #[test]
    fn the_registry_is_well_formed() {
        let mut seen = std::collections::BTreeSet::new();
        for f in REGISTRY {
            assert!(seen.insert(f.name), "duplicate feature {}", f.name);
            assert!(
                f.name
                    .split_once('.')
                    .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty())
            );
            assert!(f.v >= 1 && !f.since.is_empty());
        }
    }
}
