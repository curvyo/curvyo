//! What a canonical program does not say, read from a job the way a connector reads its config:
//! the machine's `S` range, the maker's lines and whether an air pump is reached.

#![allow(dead_code)]

use curvyo_laser_core::job::{AirOut, Job};
use machine_formats_core::laser::LaserContext;

/// The context `job` is translated with.
pub fn canonical_context(job: &Job, air: Option<&AirOut>) -> LaserContext {
    LaserContext {
        max_power: job.machine.max_power.get(),
        header_lines: job.machine.program.header.clone(),
        footer_lines: job.machine.program.footer.clone(),
        air_pump: air.is_some(),
    }
}
