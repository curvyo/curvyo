//! `specs/crx6` slice 2 criteria 16 and 17: the `Config` of a fixed connector matches its golden,
//! and a configuration without the mark writes no key and keeps its format.
#![allow(clippy::unwrap_used)]

mod common;

use common::fixture;
use curvyo_connector_core::ConnectorConfig;

#[test]
fn the_mark_is_written_only_when_set_and_raises_the_format_to_ten() {
    let golden = fixture("config/connector_fixed.json");
    let fixed: ConnectorConfig = serde_json::from_str(&golden).unwrap();
    fixed.validate().unwrap();
    assert!(fixed.fixed);
    assert_eq!(fixed.needed_format(), 10);
    assert_eq!(serde_json::to_string(&fixed).unwrap(), golden);

    let mut open = fixed;
    open.fixed = false;
    open.format = 1;
    assert_eq!(open.needed_format(), 1);
    assert!(!serde_json::to_string(&open).unwrap().contains("fixed"));
}
