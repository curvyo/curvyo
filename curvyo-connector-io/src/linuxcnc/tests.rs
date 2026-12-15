use super::*;

#[test]
fn replies_are_split_into_lines_across_reads_and_a_long_line_is_dropped() {
    let mut lines = rsh::Lines::default();
    assert!(lines.feed(b"ESTOP O").is_empty());
    assert_eq!(
        lines.feed(b"FF\r\nMACHINE ON\r\nPART"),
        ["ESTOP OFF", "MACHINE ON"]
    );
    assert_eq!(lines.feed(b"IAL\n"), ["PARTIAL"]);
    let long = vec![b'x'; 600];
    assert!(lines.feed(&long).is_empty());
    assert_eq!(lines.feed(b"\nOK\n"), ["OK"]);
}

#[test]
fn the_polls_are_the_fields_the_facts_table_reports_and_no_switch_on() {
    let polls = status::poll_lines();
    assert!(polls.contains(&"get estop") && polls.contains(&"get machine"));
    for line in polls {
        assert!(line.starts_with("get "), "{line}");
    }
}

#[test]
fn the_backup_folder_name_is_made_safe() {
    let dir = backup_dir(std::path::Path::new("/s"), "../Mill 1/x");
    assert_eq!(dir, std::path::Path::new("/s/backups/.._Mill_1_x"));
    assert_eq!(
        backup_dir(std::path::Path::new("/s"), "..")
            .file_name()
            .unwrap(),
        "machine"
    );
}
