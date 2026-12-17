//! The settings file the panel's Save writes and its Load reads (ADR fv64 decision 8): one
//! `$n=v` line per setting, the shape of GRBL's own `$$`, so a pasted console answer loads.

use crate::settings_table::{
    SettingKey, SettingText, SettingWrite, SettingsTable, WriteValue, same,
};

/// One row of a comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The setting.
    pub key: SettingKey,
    /// The value in the base; `None` when the base has no such row.
    pub from: Option<SettingText>,
    /// The value in the other table.
    pub to: SettingText,
}

/// What a file read came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadText {
    /// The rows of the file.
    pub table: SettingsTable,
    /// The 1-based numbers of the lines that were neither a row nor ignorable.
    pub skipped_lines: Vec<u32>,
}

/// The table as `$n=v` lines sorted by number, after an optional leading `; comment` line.
#[must_use]
pub fn write_text(table: &SettingsTable, comment: Option<&str>) -> String {
    let mut out = String::new();
    if let Some(comment) = comment {
        for line in comment.lines() {
            out.push_str("; ");
            out.push_str(line);
            out.push('\n');
        }
    }
    for (key, text) in table.iter() {
        out.push_str(key.as_str());
        out.push('=');
        out.push_str(text.as_str());
        out.push('\n');
    }
    out
}

/// The `$n=v` lines of `text`. Blank lines, `;` and `(...)` comments, `ok`, `[...]` and `<...>`
/// lines (a pasted console answer) are ignored; every other line is skipped by number, never
/// refused (permit over refuse). A number twice keeps the last value.
#[must_use]
pub fn read_text(text: &str) -> ReadText {
    let mut table = SettingsTable::default();
    let mut skipped_lines = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        let ignorable = line.is_empty()
            || line.starts_with(';')
            || line.starts_with('(')
            || line.starts_with('[')
            || line.starts_with('<')
            || line.eq_ignore_ascii_case("ok");
        if ignorable {
            continue;
        }
        let row = line.split_once('=').and_then(|(key, value)| {
            let key = key.trim();
            key.starts_with('$').then_some(())?;
            Some((
                key.parse::<SettingKey>().ok()?,
                SettingText::new(value).ok()?,
            ))
        });
        match row {
            Some((key, value)) => table.insert(key, value),
            None => skipped_lines.push(u32::try_from(index + 1).unwrap_or(u32::MAX)),
        }
    }
    ReadText {
        table,
        skipped_lines,
    }
}

/// The rows of `other` that `base` does not hold or holds with another value, by number. A row
/// only `base` has is not a change: a file that names fewer settings changes fewer.
#[must_use]
pub fn diff(base: &SettingsTable, other: &SettingsTable) -> Vec<Change> {
    other
        .iter()
        .filter_map(|(key, to)| {
            let from = base.get(key);
            match from {
                Some(from) if same(from, to) => None,
                _ => Some(Change {
                    key: key.clone(),
                    from: from.cloned(),
                    to: to.clone(),
                }),
            }
        })
        .collect()
}

/// What a write of `wanted` asks of a controller that printed `read`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteRows {
    /// The rows that differ, by number, each with `base` set to what was read.
    pub rows: Vec<SettingWrite>,
    /// The differing rows whose wanted text is no plain number, so none is written.
    pub skipped: Vec<SettingKey>,
}

/// The one rule of Write, import and Load: every row of `wanted` that differs from `read` within
/// the tolerance becomes a [`SettingWrite`] (the panel and `curvyoctl settings import` send the
/// same bytes).
#[must_use]
pub fn write_rows(read: &SettingsTable, wanted: &SettingsTable) -> WriteRows {
    let mut rows = Vec::new();
    let mut skipped = Vec::new();
    for change in diff(read, wanted) {
        match WriteValue::new(change.to.as_str()) {
            Ok(value) => rows.push(SettingWrite {
                key: change.key,
                value,
                base: change.from,
            }),
            Err(_) => skipped.push(change.key),
        }
    }
    order_for_controller(&mut rows);
    WriteRows { rows, skipped }
}

/// Moves the rows that a GRBL controller only accepts in a certain order (the rest stay in key
/// order): `$22` (homing cycle) on goes before `$20=1` (soft limits), because `$20=1` is refused
/// with `error:10` while homing is off; `$20=0` goes before `$22=0`.
fn order_for_controller(rows: &mut [SettingWrite]) {
    let find = |rows: &[SettingWrite], n: u16| rows.iter().position(|r| r.key.number() == Some(n));
    let on = |row: &SettingWrite| row.value.as_text().number().is_some_and(|v| v != 0.0);
    let (Some(soft), Some(homing)) = (find(rows, 20), find(rows, 22)) else {
        return;
    };
    match (on(&rows[soft]), on(&rows[homing])) {
        // Homing on first, then soft limits on.
        (true, true) if homing > soft => rows[soft..=homing].rotate_right(1),
        // Soft limits off first, then homing off.
        (false, false) if homing < soft => rows[homing..=soft].rotate_left(1),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: &[(u16, &str)]) -> SettingsTable {
        let mut t = SettingsTable::default();
        for (n, v) in rows {
            t.insert(SettingKey::of(*n), SettingText::new(v).unwrap());
        }
        t
    }

    #[test]
    fn save_writes_sorted_lines_after_a_comment() {
        let t = table(&[(110, "500"), (11, "0.010"), (0, "10")]);
        assert_eq!(write_text(&t, None), "$0=10\n$11=0.010\n$110=500\n");
        assert_eq!(
            write_text(&t, Some("Ortur")),
            "; Ortur\n$0=10\n$11=0.010\n$110=500\n"
        );
    }

    #[test]
    fn load_takes_a_pasted_console_answer_and_names_the_lines_it_skipped() {
        let text = "; mine\n\n<Idle|MPos:0,0,0>\n$0=10\n  $110 = 500 \nok\n(x)\nG0 X1\n$1\n$x=1\n[MSG:Hi]\n$300=Ortur Wi-Fi\n";
        let read = read_text(text);
        assert_eq!(
            write_text(&read.table, None),
            "$0=10\n$110=500\n$300=Ortur Wi-Fi\n"
        );
        assert_eq!(read.skipped_lines, [8, 9, 10]);
    }

    #[test]
    fn save_then_load_is_the_same_table() {
        let t = table(&[(110, "500.000"), (32, "1")]);
        assert_eq!(read_text(&write_text(&t, Some("x"))).table, t);
    }

    #[test]
    fn write_rows_carry_the_read_as_base_and_skip_text_that_is_no_number() {
        let read = table(&[(110, "500"), (300, "A")]);
        let wanted = table(&[(110, "600"), (300, "B"), (11, "0.01")]);
        let out = write_rows(&read, &wanted);
        let keys: Vec<&str> = out.rows.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, ["$11", "$110"]);
        assert_eq!(out.rows[1].base.as_ref().unwrap().as_str(), "500");
        assert!(out.rows[0].base.is_none());
        assert_eq!(out.skipped, [SettingKey::of(300)]);
    }

    fn keys_of(read: &SettingsTable, wanted: &SettingsTable) -> Vec<String> {
        let rows = write_rows(read, wanted).rows;
        rows.iter().map(|r| r.key.as_str().to_owned()).collect()
    }

    /// GRBL refuses `$20=1` (error:10) while `$22` is 0, so homing on goes first.
    #[test]
    fn enabling_homing_and_soft_limits_sends_homing_first() {
        let read = table(&[(20, "0"), (22, "0"), (110, "500")]);
        let wanted = table(&[(20, "1"), (22, "1"), (110, "600")]);
        assert_eq!(keys_of(&read, &wanted), ["$22", "$20", "$110"]);
    }

    /// Soft limits off goes before homing off (key order already does).
    #[test]
    fn disabling_soft_limits_and_homing_sends_soft_limits_first() {
        let read = table(&[(20, "1"), (22, "1")]);
        let wanted = table(&[(20, "0"), (22, "0")]);
        assert_eq!(keys_of(&read, &wanted), ["$20", "$22"]);
    }

    #[test]
    fn every_other_pair_of_the_two_keeps_key_order() {
        let read = table(&[(20, "0"), (22, "1"), (110, "500")]);
        assert_eq!(keys_of(&read, &table(&[(20, "1"), (22, "1")])), ["$20"]);
        // Soft limits on with homing going off: no reorder, the controller answers as today.
        let read = table(&[(20, "0"), (22, "1")]);
        assert_eq!(
            keys_of(&read, &table(&[(20, "1"), (22, "0")])),
            ["$20", "$22"]
        );
        // Soft limits off while homing goes on.
        let read = table(&[(20, "1"), (22, "0")]);
        assert_eq!(
            keys_of(&read, &table(&[(20, "0"), (22, "1")])),
            ["$20", "$22"]
        );
    }

    #[test]
    fn diff_lists_the_other_rows_that_differ_within_the_tolerance() {
        let base = table(&[(11, "0.010"), (110, "500"), (120, "10")]);
        let other = table(&[(11, "0.01"), (110, "600"), (130, "200")]);
        let changes = diff(&base, &other);
        let keys: Vec<&str> = changes.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, ["$110", "$130"]);
        assert_eq!(changes[0].from.as_ref().unwrap().as_str(), "500");
        assert!(changes[1].from.is_none());
    }
}
