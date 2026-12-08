//! Session tests of `specs/t049-cnc-controllers` (criteria 8, 11, 19, 23, 30, `ux-notes.md` 4, 5):
//! the save dialog's type line with the status, and the fields, Connection group and Send each
//! controller shows.

use serde_json::Value;

use super::slice7_tests::{machine_row, own_page};

/// The keys of the Machines tab's fields of the CNC machine `id`.
fn keys(s: &super::super::Session, id: &str) -> Vec<String> {
    machine_row(s, id)["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["key"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn c8_c30_the_save_dialog_names_the_type_and_says_untested_on_hardware() {
    let (mut s, id) = own_page();
    for (key, line) in [
        ("grbl", "GRBL G-code, untested on hardware"),
        ("grblm3", "GRBL M3 G-code, untested on hardware"),
        ("grblstm", "GRBL-STM G-code, untested on hardware"),
        ("duet", "Duet / RRF G-code, untested on hardware"),
        ("generic", "Generic G-code, untested on hardware"),
    ] {
        s.set_machine_value(&id, "output", key, 3).unwrap();
        let _ = s.follow_machine();
        let job = s.export_job("Parts.curvyo").unwrap();
        assert_eq!(job.file_type, line);
        assert!(s.export_job("Parts.curvyo").unwrap().bytes == job.bytes);
    }
}

/// Criteria 11, 19, 23 and ux-notes 5: per controller the fields, the Connection group and Send.
#[test]
fn c11_c19_c23_each_controller_shows_only_the_fields_and_groups_it_uses() {
    let (mut s, id) = own_page();
    // key, Change height, Probe, Connection group, Send.
    let want = [
        ("grblm3", true, true, true, true),
        ("grblstm", true, true, true, true),
        ("uccnc", false, false, false, false),
        ("masso", false, false, false, false),
        ("smoothie", true, true, false, false),
        ("duet", true, false, false, false),
        ("generic", true, false, false, false),
    ];
    for (n, (key, height, probe, connection, send)) in want.into_iter().enumerate() {
        s.set_machine_value(&id, "output", key, 3 + i64::try_from(n).unwrap())
            .unwrap();
        let followed = s.follow_machine();
        assert!(
            followed || key == "grbl",
            "{key}: the page takes the dialect"
        );
        let keys = keys(&s, &id);
        assert_eq!(
            keys.iter().any(|k| k == "change_height_mm"),
            height,
            "{key}"
        );
        assert_eq!(keys.iter().any(|k| k == "probe"), probe, "{key}");
        assert!(
            keys.iter().any(|k| k == "spin_up_s"),
            "{key}: spin-up stays in s"
        );
        assert_eq!(
            machine_row(&s, &id)["connection"].is_object(),
            connection,
            "{key}"
        );
        let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
        assert_eq!(view["send"].is_object(), send, "{key}");
        assert!(send || s.cnc_send_job().is_none(), "{key}");
    }
}
