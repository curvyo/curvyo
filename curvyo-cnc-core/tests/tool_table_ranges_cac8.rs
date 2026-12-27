//! `specs/cac8` slice 4, ADR nht4 note MS20: the connector's tool table keeps the library tool's ranges.

use curvyo_cnc_core::{MAX_TOOL_NAME_CHARS, StepDown};
use curvyo_connector_core::tool_table::{MAX_NAME_CHARS, StepDownMm};

#[test]
fn the_tool_table_ranges_are_the_library_ranges() {
    assert_eq!(MAX_NAME_CHARS, MAX_TOOL_NAME_CHARS);
    assert!((StepDownMm::MIN - StepDown::MIN).abs() < 1e-9);
    assert!((StepDownMm::MAX - StepDown::MAX).abs() < 1e-9);
}
