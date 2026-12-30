//! S1b-C34 (Frage r4q1), tester's full-byte case: a canonical job that carries E7 (the page's
//! stock centre, because its description had no touch point) sent to a connector whose config
//! stores a touch point. The stored point wins: the connector holds, byte for byte, the dialect
//! writer's text for a description with that touch point. The expected text is the dialect
//! writer's (`write_gcode_setup`), not derived from the translator.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_cnc_core::MachineZ;
use curvyo_cnc_core::{
    ChangeSetup, ChangeSource, GcodeHeader, Measure, OutputFormat, Scenario, ToolChange, WorkXy,
    build_job, canonical_data, canonical_job_mapped, config_from_profile,
};
use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig, sha256_hex};
use curvyo_connector_core::{Dialect, Event, JobKind, JobMode, JobTool, Machine, Message, Options};
use curvyo_document_core::Length;
use machine_formats_core::gcode::canonical;
use std::collections::BTreeMap;

use crate::slice7_goldens::tool_change;
use crate::tool_change_3q0n_s7::setup;

fn stock() -> curvyo_cnc_core::StockTop {
    curvyo_cnc_core::StockTop {
        min: WorkXy::new(0.0, 0.0).unwrap(),
        max: WorkXy::new(200.0, 150.0).unwrap(),
    }
}

/// The connector's held text for `text` with the tools of the job, on a connector storing `setup`.
fn held(
    text: &str,
    tools: &[(usize, machine_formats_core::gcode::JobTool)],
    setup: &ChangeSetup,
) -> String {
    let safe = Length::from_mm(5.0);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let mut values = curvyo_cnc_core::DEFAULT_BUILTIN.profile().values;
    values.output_format = OutputFormat::Grbl;
    values.change = change;
    values.change_setup = Some(setup.clone());
    let config = config_from_profile(&values);
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(JobMode::Spindle))
        .of_family(Family::Grbl);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(1000),
    }));
    m.set_machine_config(Some(StoredConfig {
        config,
        base: "base".to_owned(),
    }));
    let peer = curvyo_connector_core::Peer::new("Laptop", curvyo_connector_core::Role::Owner);
    let id = curvyo_connector_core::Uuid::from_u128(34);
    m.handle(Event::Message(
        Message::SubmitJob {
            job_id: id,
            name: "job.ngc".into(),
            kind: JobKind::Job,
            dialect: Dialect::Rs274ngc,
            mode: None,
            bytes: text.len() as u64,
            sha256: sha256_hex(text),
            step_um: None,
            tools: tools
                .iter()
                .map(|(number, tool)| JobTool {
                    number: u32::try_from(*number).unwrap(),
                    name: Some(tool.name.clone()),
                    description: Some(tool.description.clone()),
                    rpm: Some(tool.rpm.get()),
                })
                .collect(),
            looped: false,
            replaces: None,
        },
        peer.clone(),
    ));
    let out = m.handle(Event::Message(
        Message::JobChunk {
            job_id: id,
            index: 0,
            text: text.to_owned(),
        },
        peer,
    ));
    assert!(
        out.messages
            .iter()
            .any(|x| matches!(x, Message::JobAccepted { .. })),
        "refused: {:?}",
        out.messages
    );
    m.held_job().expect("held").text.to_string()
}

#[test]
fn s1b_c34_a_stored_touch_point_wins_over_an_e7_line_byte_for_byte() {
    let ops = tool_change();
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Tool changes",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let rpm = job.runs[0].tool.rpm;
    // The page's description has no touch point: the app sends the stock's centre as E7.
    let without_point = setup(Scenario::PlateOnStock);
    assert!(matches!(
        without_point.measure,
        Measure::OnStock { at: None, .. }
    ));
    let data = canonical_data(
        &job,
        ChangeSource {
            changer: None,
            setup: Some(&without_point),
            stock: Some(&stock()),
        },
        OutputFormat::Grbl,
        (&BTreeMap::new(), MachineZ::new(0.0).unwrap()),
    );
    let built = canonical_job_mapped(&job, &header, rpm, &data).0;
    let text = canonical::write(&built.program).text;
    assert!(
        text.contains("(curvyo stock_centre 100 75)\n"),
        "the app sends E7: {text}"
    );
    // The connector stores a touch point (7, 8) in machine X and Y.
    let mut with_point = without_point.clone();
    if let Measure::OnStock { at, .. } = &mut with_point.measure {
        *at = Some(WorkXy::new(7.0, 8.0).unwrap());
    }
    let got = held(&text, &built.tools, &with_point);
    // The dialect writer's text of the same job with that stored point.
    let want = curvyo_cnc_core::write_gcode_setup(
        &job,
        &header,
        &with_point,
        Some(&stock()),
        OutputFormat::Grbl,
        rpm,
    )
    .text;
    assert_eq!(got, want, "the stored point wins, byte for byte");
    assert!(want.contains("G0 X7 Y8\n"), "{want}");
    assert!(!want.contains("X100 Y75"), "the E7 centre is not used");
}
