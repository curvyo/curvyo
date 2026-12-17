//! SPIKE: a writer refuses the other job mode and a key that names no writer of its own.

use machine_formats_core::program::{
    Axes, ChangeStrategy, Instruction, JobMode, MachineConfig, MmMin, PerMille, Positioning,
    Program,
};
use machine_formats_core::{cnc, laser};

fn program(mode: JobMode, body: Vec<Instruction>) -> Program {
    Program {
        mode,
        positioning: Positioning::Absolute,
        header: Vec::new(),
        body,
    }
}

fn config(key: &str) -> MachineConfig {
    MachineConfig {
        dialect: key.to_owned(),
        change: Some(ChangeStrategy::NativeM6 { spin_up: 1.0 }),
        air: None,
        laser_s_max: 1000,
        program_header: Vec::new(),
        program_footer: Vec::new(),
        home_first: false,
        clear_z: 5.0,
        peck_reentry: 0.2,
    }
}

#[test]
fn a_burn_in_a_spindle_program_is_refused() {
    let burn = Instruction::Feed {
        to: Axes::xy(1.0, 1.0),
        feed: Some(MmMin(100.0)),
        power: Some(PerMille(500)),
    };
    let p = program(JobMode::Spindle, vec![Instruction::SpindleOn(1000), burn]);
    assert_eq!(
        cnc::write(&p, &[], &config("mill-grbl")),
        Err(cnc::WriteError::OtherMode(1))
    );
    let laser_job = program(JobMode::Laser, vec![]);
    assert_eq!(
        cnc::write(&laser_job, &[], &config("mill-grbl")),
        Err(cnc::WriteError::WrongMode)
    );
}

#[test]
fn a_tool_change_in_a_laser_program_is_refused() {
    let change = Instruction::ToolChange { tool: 1 };
    let p = program(JobMode::Laser, vec![Instruction::SpindleOff, change]);
    assert_eq!(
        laser::write(&p, &config("laser-grbl")),
        Err(laser::WriteError::OtherMode(1))
    );
}

#[test]
fn the_bare_key_grbl_names_no_writer() {
    let p = program(JobMode::Laser, vec![]);
    assert!(matches!(
        laser::write(&p, &config("grbl")),
        Err(laser::WriteError::UnknownDialect(_))
    ));
    let p = program(JobMode::Spindle, vec![]);
    assert!(matches!(
        cnc::write(&p, &[], &config("grbl")),
        Err(cnc::WriteError::UnknownDialect(_))
    ));
    assert!(matches!(
        cnc::write(&p, &[], &config("laser-grbl")),
        Err(cnc::WriteError::UnknownDialect(_))
    ));
}
