//! `specs/bkdk-canonical-machine-interface` S1-C19: what the canonical text costs on the largest
//! laser golden (`raster_grey_m4`): its size against the dialect text and the thread CPU time of
//! building, writing, parsing and translating it. The numbers are reported (`--no-capture`) for
//! the pull request; no value is a limit here, a large one is a `docs/technical-debt.md` entry.
//! The round trip itself is asserted: the translation is the dialect text byte for byte.
#![allow(clippy::unwrap_used)]

#[path = "cpu_time/mod.rs"]
mod cpu_time;

#[path = "support/canonical_context.rs"]
mod canonical_context;

use canonical_context::canonical_context;
use cpu_time::cpu_time_of;
use curvyo_laser_core::job::{PlanCache, build_job, canonical_program, write, write_canonical};
use curvyo_laser_core::settings::Dither;
use machine_formats_core::gcode::canonical;

use crate::raster_goldens::{options, ramp_page};

#[test]
fn s1_c19_the_canonical_text_of_the_largest_golden_costs_what_the_report_says() {
    let page = ramp_page(options(|s| {
        s.dither = Dither::Grey;
        s.lowest_power_tenths = 100;
    }));
    let built = build_job(&page.input, &[], &mut PlanCache::default());
    let job = &built.job;
    let format = page.input.machine.values.output_format;
    let air = job.air.as_ref();

    let (dialect, t_dialect) = cpu_time_of(|| write(format, job).unwrap());
    let (program, t_build) = cpu_time_of(|| canonical_program(job, air));
    let (written, t_write) = cpu_time_of(|| canonical::write(&program));
    let (parsed, t_parse) = cpu_time_of(|| canonical::parse(&written.text).unwrap());
    let context = canonical_context(job, air);
    let (out, t_translate) =
        cpu_time_of(|| write_canonical(&parsed.program, &context, format, air).unwrap());

    assert_eq!(out.bytes, dialect, "the translation is the dialect text");
    #[allow(clippy::cast_precision_loss)]
    let ratio = written.text.len() as f64 / dialect.len() as f64;
    eprintln!(
        "S1-C19 raster_grey_m4: canonical {} bytes, dialect {} bytes, ratio {ratio:.2}; \
         cpu dialect-write {t_dialect:?}, build {t_build:?}, write {t_write:?}, \
         parse {t_parse:?}, translate {t_translate:?}",
        written.text.len(),
        dialect.len(),
    );
}
