use super::*;
use crate::settings_table::{SettingWrite, WriteValue};

fn row(key: &str, value: &str) -> SettingWrite {
    SettingWrite {
        key: key.parse().unwrap(),
        value: WriteValue::new(value).unwrap(),
        base: None,
    }
}

#[test]
fn a_last_line_without_a_break_and_an_empty_value_are_kept_byte_for_byte() {
    let text = "[S]\nA =\nB = 2";
    assert_eq!(
        apply(text, &[row("ini:S.A", "1")]).unwrap(),
        "[S]\nA =1\nB = 2"
    );
    assert_eq!(
        apply(text, &[row("ini:S.B", "3")]).unwrap(),
        "[S]\nA =\nB = 3"
    );
}

#[test]
fn the_name_may_have_blanks_and_any_case_and_still_is_one_key() {
    let doc = IniDoc::parse("[axis_x]\n  max_velocity   =   5  \n");
    assert_eq!(doc.entries().len(), 1);
    assert_eq!(doc.entries()[0].key.as_str(), "ini:AXIS_X.MAX_VELOCITY");
    let out = apply(
        "[axis_x]\n  max_velocity   =   5  \n",
        &[row("ini:AXIS_X.MAX_VELOCITY", "6")],
    )
    .unwrap();
    assert_eq!(out, "[axis_x]\n  max_velocity   =   6  \n");
}

#[test]
fn the_hash_is_64_lower_case_hex_digits() {
    assert!(FileHash::new(&"a".repeat(64)).is_some());
    assert!(FileHash::new(&"A".repeat(64)).is_none());
    assert!(FileHash::new("abc").is_none());
}

#[test]
fn a_diff_of_far_apart_changes_has_two_hunks_with_three_lines_of_context() {
    let old = (0..30)
        .map(|i| format!("L{i}\n"))
        .collect::<Vec<_>>()
        .concat();
    let new = old.replace("L2\n", "X\n").replace("L25\n", "Y\n");
    let diff = unified_diff(&old, &new, "p");
    assert_eq!(diff.matches("@@").count(), 4, "{diff}");
    assert!(diff.contains("@@ -1,6 +1,6 @@\n L0\n L1\n-L2\n+X\n L3\n L4\n L5\n"));
}
