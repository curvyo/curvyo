//! `specs/3q0n-machine-setup-and-jog` slice 3 on a CNC page: the machine's header and footer
//! lines reach the job file of Export and of Send alike (S3-C1, S3-C3, S3-C6), once the page's
//! copy follows the machine (S3-C7).

use super::slice7_tests::own_page;

fn text(bytes: &[u8]) -> Vec<String> {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// S3-C1, S3-C3, S3-C6: the lines of the Program group, `{tool}` and `{rpm}` filled, are in the
/// export and in what Send hands the connector, which are the same bytes; with the fields empty
/// the file is today's.
#[test]
fn s3_c03_export_and_send_write_the_same_lines_and_fill_the_names() {
    let (mut s, id) = own_page();
    let plain = s.cnc_export().unwrap().bytes;
    assert_eq!(
        s.set_machine_value(&id, "program_header", "G54\n(T{tool} {rpm} {feed})", 3),
        Ok(None)
    );
    assert_eq!(
        s.set_machine_value(&id, "program_footer", "M9", 4),
        Ok(None)
    );
    assert!(s.follow_machine());
    s.set_send_link("paired");
    let exported = s.cnc_export().unwrap().bytes;
    assert_eq!(s.cnc_send_job().unwrap().bytes, exported);
    let all = text(&exported);
    let at = all.iter().position(|l| l == "G54").unwrap();
    assert!(all[at + 1].starts_with("(T1 "), "{:?}", all[at + 1]);
    assert!(all[at + 1].ends_with(" {feed})"), "{:?}", all[at + 1]);
    let off = all.iter().rposition(|l| l == "M5").unwrap();
    assert_eq!(all[off + 2], "M9");
    s.set_machine_value(&id, "program_header", "", 5).unwrap();
    s.set_machine_value(&id, "program_footer", "", 6).unwrap();
    assert!(s.follow_machine());
    assert_eq!(s.cnc_export().unwrap().bytes, plain);
}
