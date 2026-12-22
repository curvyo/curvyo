//! Independent tester case for `specs/crx6-connector-three-ways` slice 1, criterion 10: the
//! form's state is one pure function; criterion 7's rows for foreign controllers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_connector_core::{
    ControllerConfig, DEFAULT_HOMING_TIMEOUT_S, FlowControl, OWNER_NEEDED, ReadOnlyCause,
    SET_WITH_CTL, SetupAccess, Viewer, other_kind_rows, setup_access,
};

#[test]
fn acceptance_crx6_slice1_tester_c10_form_state_table() {
    let grbl = ControllerConfig::GrblTcp {
        host: "h".into(),
        port: 23,
        spindle: false,
        homing_timeout_s: DEFAULT_HOMING_TIMEOUT_S,
    };
    let hpgl = ControllerConfig::HpglSerial {
        port: "/dev/x".into(),
        baud: 9600,
        flow_control: FlowControl::XonXoff,
    };
    let duet = ControllerConfig::DuetHttp {
        host: "d".into(),
        port: 80,
        config_g: None,
    };
    let member = SetupAccess::ReadOnly {
        cause: ReadOnlyCause::OwnerNeeded,
    };
    let other = SetupAccess::ReadOnly {
        cause: ReadOnlyCause::OtherKind,
    };
    let table: [(Viewer, Option<&ControllerConfig>, SetupAccess); 10] = [
        (Viewer::Owner, Some(&grbl), SetupAccess::Editable),
        (Viewer::Owner, Some(&hpgl), other),
        (Viewer::Owner, Some(&duet), other),
        (Viewer::Owner, None, SetupAccess::Editable),
        (Viewer::Member, Some(&grbl), member),
        (Viewer::Member, Some(&hpgl), member),
        (Viewer::Member, None, member),
        (Viewer::Maintenance, None, SetupAccess::Editable),
        (Viewer::Foreground, Some(&grbl), SetupAccess::Absent),
        (Viewer::Foreground, None, SetupAccess::Absent),
    ];
    for (viewer, controller, want) in table {
        assert_eq!(setup_access(viewer, controller, false), want, "{viewer:?}");
    }
    assert_eq!(OWNER_NEEDED, "Only an owner changes the connector setup.");
    assert_eq!(SET_WITH_CTL, "Set with curvyoctl on this connector");
    assert_eq!(
        other_kind_rows(&hpgl)[0],
        ("Controller", "HPGL cutter".to_owned())
    );
}
