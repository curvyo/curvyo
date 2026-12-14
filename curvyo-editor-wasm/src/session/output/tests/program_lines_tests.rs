//! `specs/3q0n-machine-setup-and-jog` slice 3 on a laser page: the machine's header and footer
//! lines reach the job file of Export and of Send alike (S3-C1, S3-C3), as the page's copy
//! carries them after "Update machine" (S3-C7); one step per edit.

use curvyo_laser_core::{MachineProfile, new_profile_id, record_file_name, write_record};

use super::{cut, laser_with_square, undo_label};
use crate::session::Session;

const ADDRESS: &str = "192.168.1.20:7447";

/// A laser page with a square and a Cut on the maker's machine "Lines laser" with a connector,
/// paired; the machine's id.
fn page() -> (Session, String) {
    let (mut s, square) = laser_with_square();
    cut(&mut s, &[square]);
    let mut profile = MachineProfile::generic_laser();
    profile.id = new_profile_id([8; 16]);
    profile.modified = 1_000;
    profile.values.name = "Lines laser".to_owned();
    profile.connection.connector_address = ADDRESS.to_owned();
    s.load_machine_profiles(&[(record_file_name(&profile.id), write_record(&profile))]);
    assert!(s.pick_machine_profile(&profile.id));
    s.set_send_link("paired");
    (s, profile.id)
}

fn lines(bytes: &[u8]) -> Vec<String> {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// S3-C1 and S3-C3: the lines typed in the Program group reach the page's copy with "Update
/// machine", sit after the modal lines and at the end of the file, and Export and Send write the
/// same bytes. A header edit is one step "Edit header lines".
#[test]
fn s3_c01_s3_c03_export_and_send_write_the_same_lines() {
    let (mut s, id) = page();
    let plain = s.export_job("").unwrap().bytes;
    assert_eq!(
        s.set_machine_value(&id, "program_header", "G54\nM8", 2),
        Ok(None)
    );
    assert_eq!(undo_label(&mut s), "Edit header lines");
    assert_eq!(
        s.set_machine_value(&id, "program_footer", "M9", 3),
        Ok(None)
    );
    assert_eq!(undo_label(&mut s), "Edit footer lines");
    assert_eq!(
        s.export_job("").unwrap().bytes,
        plain,
        "the page keeps its copy until it is updated"
    );
    assert!(s.follow_machine());
    let exported = s.export_job("").unwrap().bytes;
    let sent = s.send_job().unwrap().bytes;
    assert_eq!(sent, exported);
    let all = lines(&exported);
    let at = all.iter().position(|l| l == "G17").unwrap();
    assert_eq!(&all[at + 1..at + 3], ["G54", "M8"]);
    assert_eq!(all.last().unwrap(), "M9");
}

/// S3-C1 (limits, ADR hg07): a field longer than the limits is cut and says so; trailing empty
/// lines are dropped; an empty field removes the lines and the file is today's again (S3-C4).
#[test]
fn s3_c04_clearing_the_field_gives_the_file_back_and_the_limits_cut() {
    let (mut s, id) = page();
    let plain = s.export_job("").unwrap().bytes;
    let many = vec!["G4 P0"; 51].join("\n");
    assert_eq!(
        s.set_machine_value(&id, "program_header", &many, 2),
        Ok(Some("At most 50 lines.".to_owned()))
    );
    assert_eq!(
        s.set_machine_value(&id, "program_footer", &"M".repeat(300), 3),
        Ok(Some("At most 255 characters per line.".to_owned()))
    );
    assert!(s.follow_machine());
    let text = String::from_utf8(s.export_job("").unwrap().bytes).unwrap();
    assert_eq!(text.matches("G4 P0").count(), 50);
    assert_eq!(text.lines().last().unwrap().len(), 255);
    s.set_machine_value(&id, "program_header", "\n", 4).unwrap();
    s.set_machine_value(&id, "program_footer", "", 5).unwrap();
    assert!(s.follow_machine());
    assert_eq!(s.export_job("").unwrap().bytes, plain);
}
