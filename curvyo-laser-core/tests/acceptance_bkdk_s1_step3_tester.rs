//! Tester's acceptance test for `specs/bkdk-canonical-machine-interface` S1-C6 (laser half), step 3:
//! a laser raster job written as canonical text and parsed parses back equal, and translated to its
//! machine's dialect gives the same bytes as the direct writer (strict, as the helper does).
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/canonical_context.rs"]
mod canonical_context;

use canonical_context::canonical_context;
use curvyo_laser_core::job::{PlanCache, build_job, canonical_program, write, write_canonical};
use curvyo_laser_core::settings::Dither;
use machine_formats_core::gcode::canonical;

use crate::raster_goldens::{options, ramp_page};

#[test]
fn s1_c6_laser_grey_raster_round_trips_strictly() {
    let page = ramp_page(options(|s| {
        s.dither = Dither::Grey;
        s.lowest_power_tenths = 100;
    }));
    assert_strict_round_trip(&page.input);
}

#[test]
fn s1_c6_laser_default_raster_round_trips_strictly() {
    let page = ramp_page(options(|_| {}));
    assert_strict_round_trip(&page.input);
}

fn assert_strict_round_trip(input: &curvyo_laser_core::job::JobInput) {
    let built = build_job(input, &[], &mut PlanCache::default());
    let job = &built.job;
    let format = input.machine.values.output_format;
    let air = job.air.as_ref();
    let direct = write(format, job).unwrap();

    let program = canonical_program(job, air);
    let text = canonical::write(&program);
    let parsed = canonical::parse(&text.text).unwrap_or_else(|r| {
        panic!(
            "refused at line {}: {}",
            r.line,
            r.text(canonical::Reader::Connector)
        )
    });
    assert_eq!(
        parsed.program, program,
        "the canonical text parses back unequal"
    );

    let out = write_canonical(&parsed.program, &canonical_context(job, air), format, air)
        .unwrap_or_else(|u| panic!("not translated: {u:?}"));
    assert!(
        out.bytes == direct,
        "the translation differs strictly from the direct writer"
    );
}
