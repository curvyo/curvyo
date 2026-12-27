//! ADR zy8h decision 3 (fix round 2): with a pump drive known, a dialect row names the drive it cannot write
//! ("takes no outputs yet", "has no analog air output yet"), not the air-assist column.
#![allow(clippy::unwrap_used, missing_docs)]

use machine_formats_core::gcode::canonical::{Facts, Reader, Setup, parse, write_dialect};
use machine_formats_core::laser::AirDrive;

fn refusal(key: &str, air: AirDrive) -> String {
    let job = std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/canonical/air_pump.ngc"),
    )
    .unwrap();
    let facts = Facts {
        s_max: 1000,
        air: Some(air),
    };
    write_dialect(&parse(&job).unwrap(), key, &facts, &Setup::default())
        .unwrap_err()
        .text(Reader::Connector)
}

#[test]
fn a_marker_pump_on_smoothieware_is_refused_as_no_outputs() {
    let marker = AirDrive::Marker {
        id: "air".to_owned(),
        flow_capable: true,
    };
    assert_eq!(
        refusal("laser-smoothie", marker),
        "Line 5: Smoothieware takes no outputs yet"
    );
}

#[test]
fn an_analog_pump_on_smoothieware_is_refused_as_no_analog_output() {
    assert_eq!(
        refusal("laser-smoothie", AirDrive::Analog { output: 3 }),
        "Line 5: Smoothieware has no analog air output yet"
    );
}
