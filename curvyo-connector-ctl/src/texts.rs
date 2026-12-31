//! The words and layouts of `curvyoctl`'s output (UX notes sections 1 to 6): labelled lines,
//! columns, times and fingerprints.

use curvyo_connector_core::{Role, count};
use std::fmt::Write as _;

/// Labelled lines: values start one space after the longest label.
#[must_use]
pub fn labelled(rows: &[(&str, String)]) -> String {
    let width = rows.iter().map(|(l, _)| l.len() + 1).max().unwrap_or(0);
    rows.iter().fold(String::new(), |mut text, (label, value)| {
        let _ = writeln!(text, "{:<width$} {value}", format!("{label}:"));
        text
    })
}

/// Columns: a header, one row per entry, at least two spaces between columns, the last free.
#[must_use]
pub fn columns(header: &[&str], rows: &[Vec<String>]) -> String {
    let n = header.len();
    let mut widths: Vec<usize> = header.iter().map(|h| h.chars().count()).collect();
    for row in rows {
        for (i, cell) in row.iter().enumerate().take(n.saturating_sub(1)) {
            widths[i] = widths[i].max(cell.chars().count());
        }
    }
    let line = |cells: Vec<&str>| {
        let mut text = String::new();
        for (i, cell) in cells.iter().enumerate() {
            if i + 1 == cells.len() {
                text.push_str(cell);
            } else {
                let pad = widths[i] + 2 - cell.chars().count();
                text.push_str(cell);
                text.push_str(&" ".repeat(pad));
            }
        }
        format!("{}\n", text.trim_end())
    };
    let mut text = line(header.to_vec());
    for row in rows {
        text.push_str(&line(row.iter().map(String::as_str).collect()));
    }
    text
}

/// `2026-11-18T14:06:11Z` as `2026-11-18 14:06:11`.
#[must_use]
pub fn log_time(rfc3339: &str) -> String {
    rfc3339.trim_end_matches('Z').replacen('T', " ", 1)
}

/// `owner` or `member`.
#[must_use]
pub fn role_word(role: Role) -> &'static str {
    match role {
        Role::Owner => "owner",
        Role::Member => "member",
    }
}

/// "28 min", or "under 1 min" below a minute.
#[must_use]
pub fn minutes(seconds: u64) -> String {
    if seconds < 60 {
        "under 1 min".to_owned()
    } else {
        format!("{} min", seconds / 60)
    }
}

/// "m:ss" under an hour, "h:mm:ss" from an hour.
#[must_use]
pub fn duration(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// A count with a thousands comma.
#[must_use]
pub fn number(n: u32) -> String {
    count(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_columns_line_up() {
        let text = labelled(&[("Name", "a".into()), ("Software", "b".into())]);
        assert_eq!(text, "Name:     a\nSoftware: b\n");
        let table = columns(
            &["Name", "Role", "Paired (UTC)"],
            &[vec![
                "Laptop".into(),
                "owner".into(),
                "2026-11-18 14:09".into(),
            ]],
        );
        assert_eq!(
            table,
            "Name    Role   Paired (UTC)\nLaptop  owner  2026-11-18 14:09\n"
        );
        assert_eq!(log_time("2026-11-18T14:06:11Z"), "2026-11-18 14:06:11");
        assert_eq!(
            (minutes(1680), minutes(59)),
            ("28 min".into(), "under 1 min".into())
        );
        assert_eq!(
            (duration(42_000), duration(3_723_000)),
            ("0:42".into(), "1:02:03".into())
        );
    }
}
