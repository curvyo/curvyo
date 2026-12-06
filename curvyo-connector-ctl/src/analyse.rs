//! `curvyoctl analyse <file>`: reads a GRBL G-code file and prints the job analysis of
//! `curvyo-laser-core`; offline, it changes nothing (`specs/0174` J1, criterion 5).

use std::path::Path;

use curvyo_laser_core::Acceleration;
use curvyo_laser_core::FeedRate;
use curvyo_laser_core::analysis::{Limits, analyse as numbers, highest_feed, report};

use crate::gcode_read::read_gcode;

use crate::error::CtlError;

/// The report of the file at `path`, with the acceleration `accel` (X, Y) and the rapid rate
/// `rapid`; defaults 2000, 2000 mm/s² and the highest F of the file.
///
/// # Errors
/// A refusal when the file cannot be read.
pub fn analyse(
    path: &Path,
    accel: Option<(u32, u32)>,
    rapid: Option<u32>,
) -> Result<String, CtlError> {
    let bytes = std::fs::read(path)
        .map_err(|e| CtlError::refused(format!("cannot read {}: {e}", path.display())))?;
    let read = read_gcode(&String::from_utf8_lossy(&bytes));
    let rapid = rapid
        .and_then(|r| FeedRate::new(u64::from(r)))
        .unwrap_or_else(|| highest_feed(&read.segments));
    let (ax, ay) = accel.unwrap_or((Acceleration::DEFAULT.get(), Acceleration::DEFAULT.get()));
    let pick = |a: u32| Acceleration::new(u64::from(a)).unwrap_or_default();
    let limits = Limits {
        accel_x: pick(ax),
        accel_y: pick(ay),
        rapid_x: rapid,
        rapid_y: rapid,
    };
    Ok(report(&numbers(
        &read.segments,
        read.z_moves,
        read.not_read,
        limits,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The golden of criteria 1 to 4: the report of a small hand-written file, byte for byte.
    #[test]
    fn the_report_of_the_synthetic_file_is_the_golden() {
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/gcode_analysis/"
        );
        let got = analyse(Path::new(&format!("{dir}two_objects.gcode")), None, None).unwrap();
        let path = format!("{dir}two_objects.report.txt");
        if std::env::var_os("CURVYO_BLESS").is_some() {
            std::fs::write(&path, &got).unwrap();
        }
        assert_eq!(got, std::fs::read_to_string(&path).unwrap());
    }
}
