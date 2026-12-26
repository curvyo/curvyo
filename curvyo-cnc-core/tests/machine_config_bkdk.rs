//! `specs/bkdk-canonical-machine-interface` S1b-C1 (ADR x7wr decision 7): the CNC profile's fields and the
//! `spindle` section of the machine config go both ways without loss, over the four scenarios of
//! `3q0n` slice 7, the changer of slice 9, the program lines, the probe fields and every output
//! format; the profile keeps what the section does not hold.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use curvyo_cnc_core::{
    ChangeSetup, ChangerPath, ChangerSetup, CncValues, DEFAULT_BUILTIN, Drawbar, DrawbarDwellS,
    DrawbarWord, MachineXy, MachineZ, Measure, OutputFormat, PlateMm, Pocket, ProbeFeedMmMin,
    Sensor, SpinDownS, WorkXy, config_from_profile, default_travel, profile_with_config,
};
use curvyo_document_core::Length;
use machine_formats_core::gcode::MachineConfig;

fn xy(x: f64, y: f64) -> MachineXy {
    MachineXy::new(x, y).unwrap()
}

/// The descriptions of `3q0n` slice 7: A, B, C and D without and with a touch point.
fn setups() -> Vec<ChangeSetup> {
    let safe_z = MachineZ::new(-5.0).unwrap();
    let thickness = PlateMm::new(10.0).unwrap();
    let measures = [
        Measure::None,
        Measure::Plate {
            at: xy(-100.0, -50.0),
            thickness,
        },
        Measure::Sensor {
            at: xy(-30.0, -40.0),
            top: MachineZ::new(-50.0).unwrap(),
        },
        Measure::OnStock {
            at: None,
            thickness,
        },
        Measure::OnStock {
            at: Some(WorkXy::new(25.0, 40.0).unwrap()),
            thickness,
        },
    ];
    measures
        .into_iter()
        .enumerate()
        .map(|(i, measure)| ChangeSetup {
            safe_z,
            change_at: (i != 3).then(|| xy(-10.0, -10.0)),
            spin_down: SpinDownS::new(3.0).unwrap(),
            measure,
            probe_feed: ProbeFeedMmMin::new(50.0).unwrap(),
            max_probe_travel: default_travel(safe_z, -60.0, 10.0),
            route: if i == 2 {
                vec![xy(-60.0, -10.0)]
            } else {
                Vec::new()
            },
        })
        .collect()
}

/// The changers of `3q0n` slice 9: written moves with `M8`, the controller's own with `M7`.
fn changers() -> Vec<ChangerSetup> {
    [
        (ChangerPath::Written, DrawbarWord::Flood, 3),
        (ChangerPath::ControllerMacro, DrawbarWord::Mist, 1),
    ]
    .into_iter()
    .map(|(path, word, n)| ChangerSetup {
        path,
        pockets: (1..=n)
            .map(|t| Pocket {
                tool: t,
                at: xy(-100.0 - 20.0 * f64::from(t - 1), -20.0),
                pick_z: MachineZ::new(-30.0).unwrap(),
            })
            .collect(),
        drawbar: Drawbar {
            word,
            dwell: DrawbarDwellS::new(1.5).unwrap(),
        },
        sensor: Sensor {
            at: xy(-30.0, -40.0),
            top: MachineZ::new(-50.0).unwrap(),
        },
        safe_z: MachineZ::new(-5.0).unwrap(),
        spin_down: SpinDownS::new(3.0).unwrap(),
        probe_feed: ProbeFeedMmMin::new(50.0).unwrap(),
        max_probe_travel: Length::from_mm(55.0),
        route: vec![xy(-60.0, -10.0)],
    })
    .collect()
}

fn base() -> CncValues {
    DEFAULT_BUILTIN.profile().values
}

/// Every profile of the cross product: format, description, changer, probe and lines.
fn profiles() -> Vec<CncValues> {
    let mut out = Vec::new();
    for (n, format) in OutputFormat::ALL.into_iter().enumerate() {
        for (s, setup) in std::iter::once(None)
            .chain(setups().into_iter().map(Some))
            .enumerate()
        {
            for (c, changer) in std::iter::once(None)
                .chain(changers().into_iter().map(Some))
                .enumerate()
            {
                let mut v = base();
                v.output_format = format;
                v.change_setup.clone_from(&setup);
                v.changer = changer.map(Box::new);
                v.change.probe = (n + s + c) % 2 == 0;
                v.change.plate = PlateMm::new(12.5).unwrap();
                v.change.probe_feed = ProbeFeedMmMin::new(75.0).unwrap();
                v.change.probe_distance = Length::from_mm(30.0);
                // not the defaults (30 mm, 3 s), so the pair is lossless for them too (S1b-C33)
                if (n + s + c) % 4 == 1 {
                    v.change.change_height = Length::from_mm(45.0);
                    v.change.spin_up = curvyo_cnc_core::SpinUpS::new(7.0).unwrap();
                }
                if (n + s + c) % 3 == 0 {
                    v.program.header = vec!["G21".to_owned(), "(a maker's line)".to_owned()];
                    v.program.footer = vec!["M30".to_owned()];
                }
                out.push(v);
            }
        }
    }
    out
}

#[test]
fn s1b_c01_profile_to_config_and_back_is_lossless_for_every_scenario_changer_and_format() {
    let all = profiles();
    assert_eq!(all.len(), 12 * 6 * 3);
    for v in all {
        let config = config_from_profile(&v);
        assert_eq!(profile_with_config(&v, &config), v);
    }
}

#[test]
fn s1b_c01_config_to_profile_and_back_is_lossless() {
    let blank = base();
    for v in profiles() {
        let config = config_from_profile(&v);
        let written = profile_with_config(&blank, &config);
        assert_eq!(config_from_profile(&written), config);
        // and through the stored bytes
        let text = serde_json::to_string_pretty(&config).unwrap();
        let read: MachineConfig = serde_json::from_str(&text).unwrap();
        assert_eq!(read, config);
        assert_eq!(profile_with_config(&blank, &read), written);
    }
}

#[test]
fn s1b_c01_the_dialect_key_is_the_output_formats_mill_key_for_all_twelve() {
    for format in OutputFormat::ALL {
        let mut v = base();
        v.output_format = format;
        let config = config_from_profile(&v);
        let section = config.spindle.as_ref().unwrap();
        assert_eq!(section.dialect.key(), format.dialect().key());
        assert!(section.dialect.key().starts_with("mill-"));
        assert_eq!(profile_with_config(&base(), &config).output_format, format);
    }
}

#[test]
fn s1b_c01_the_section_leaves_what_it_does_not_hold_to_the_profile() {
    let mut v = base();
    v.change.change_height = Length::from_mm(40.0);
    v.change.spin_up = curvyo_cnc_core::SpinUpS::new(7.0).unwrap();
    v.spindle_max = curvyo_cnc_core::Rpm::new(18_000).unwrap();
    let mut other = profiles().remove(100);
    other.change.probe = true;
    let written = profile_with_config(&v, &config_from_profile(&other));
    // the change height and the spin-up are the section's since Frage r4q1 (S1b-C33)
    assert_eq!(written.change.change_height, other.change.change_height);
    assert_eq!(written.change.spin_up, other.change.spin_up);
    assert_eq!(written.spindle_max, v.spindle_max);
    assert_eq!(written.name, v.name);
    assert_eq!(written.work_area, v.work_area);
    assert_eq!(written.change.probe, other.change.probe);
}

#[test]
fn s1b_c01_a_cnc_profile_fills_only_the_spindle_section() {
    let config = config_from_profile(&base());
    assert!(config.spindle.is_some());
    assert!(config.laser.is_none());
    // A config that holds only a laser section leaves the CNC profile as it is.
    let laser_only: MachineConfig =
        serde_json::from_str(r#"{"format":1,"laser":{"dialect":"laser-grbl","air":"none"}}"#)
            .unwrap();
    let v = profiles().remove(40);
    assert_eq!(profile_with_config(&v, &laser_only), v);
    assert_eq!(profile_with_config(&v, &MachineConfig::default()), v);
}

#[test]
fn s1b_c01_a_profile_without_a_description_or_changer_gives_the_kinds_defaults() {
    let v = base();
    let config = config_from_profile(&v);
    let section = config.spindle.unwrap();
    assert!(section.change.is_none() && section.changer.is_none());
    assert!(section.header.is_empty() && section.footer.is_empty());
}

#[test]
fn s1b_c01_a_probe_distance_outside_its_range_is_held_at_the_nearest_bound() {
    for (given, held) in [(0.2, 1.0), (5_000.0, 1_000.0)] {
        let mut v = base();
        v.change.probe_distance = Length::from_mm(given);
        let section = config_from_profile(&v).spindle.unwrap();
        assert_eq!(section.probe.distance_mm.get(), held);
    }
}

/// S1b-C24: a mill made from a database entry starts its config at the controller kind's default
/// key of `curvyo-connector-core`, for every embedded entry the app can pick.
#[test]
fn s1b_c24_a_database_machine_starts_at_the_controllers_default_key() {
    use curvyo_connector_core::machine_db::{self, Kind, default_key};
    let mut picked = 0;
    for entry in machine_db::loaded().iter().flatten() {
        if entry.kind() != Some(Kind::Cnc) {
            continue;
        }
        for combination in entry.combinations() {
            let controller = combination.controller().unwrap_or_default();
            let Ok(profile) = curvyo_cnc_core::profile_from(&combination) else {
                // A controller the app writes no job for has no key in the table either; any
                // other reason (no work area) says nothing about the key.
                if curvyo_cnc_core::output_format_of(controller).is_none() {
                    assert_eq!(default_key(Kind::Cnc, controller), None, "{}", entry.id);
                }
                continue;
            };
            let config = config_from_profile(&profile.values);
            let key = config.spindle.unwrap().dialect.key();
            assert_eq!(
                default_key(Kind::Cnc, controller),
                Some(key),
                "{} on {controller}",
                entry.id
            );
            picked += 1;
        }
    }
    assert!(picked > 0, "the release holds a pickable mill");
}
