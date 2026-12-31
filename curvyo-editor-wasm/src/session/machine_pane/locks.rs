//! The words the Settings tab says about the locks the connector reported (ADR xw54, UX 3).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use curvyo_connector_core::{SettingKey, SettingLock};

/// Who set a lock and when, as the connector reported it; both are `None` for a hand edit of
/// `connector.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct LockInfo {
    pub by: Option<String>,
    pub at: Option<String>,
}

pub(super) fn from_read(locks: Vec<SettingLock>) -> BTreeMap<SettingKey, LockInfo> {
    locks
        .into_iter()
        // The point rows' locks are the Jog tab's (`points.rs`), not the Settings tab's count.
        .filter(|l| !l.key.is_point())
        .map(|l| (l.key, LockInfo { by: l.by, at: l.at }))
        .collect()
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `13 Dec` and `2026` of an RFC 3339 time, `None` for anything else.
fn day_of(at: &str) -> Option<(String, &str)> {
    let date = at.get(..10)?;
    let (year, rest) = date.split_once('-')?;
    let (month, day) = rest.split_once('-')?;
    let month = MONTHS.get(month.parse::<usize>().ok()?.checked_sub(1)?)?;
    let day = day.parse::<u32>().ok()?;
    Some((format!("{day} {month}"), year))
}

/// "Locked at the connector by Marc on 13 Dec 2026", or "Locked in connector.toml" (UX 3.1).
pub(super) fn glyph_words(info: &LockInfo) -> String {
    let Some(by) = &info.by else {
        return "Locked in connector.toml".to_owned();
    };
    match info.at.as_deref().and_then(day_of) {
        Some((day, year)) => format!("Locked at the connector by {by} on {day} {year}"),
        None => format!("Locked at the connector by {by}"),
    }
}

/// The state line under the bar: "12 locked at the connector workshop-pi by Marc on 13 Dec ·
/// curvyoctl settings unlock", "Everything locked at ..." when every answered row is locked. The
/// command names the machine when the connector has several.
pub(super) fn state_line(
    locks: &BTreeMap<SettingKey, LockInfo>,
    everything: bool,
    (connector, machine): (Option<&str>, Option<&str>),
) -> Option<String> {
    let first = locks.values().next()?;
    let head = if everything {
        "Everything locked".to_owned()
    } else {
        format!("{} locked", locks.len())
    };
    let name = connector.map_or_else(String::new, |n| format!(" {n}"));
    let mut line = format!("{head} at the connector{name}");
    let one_owner = first.by.is_some() && locks.values().all(|l| l.by == first.by);
    if one_owner && let Some(by) = &first.by {
        let _ = write!(line, " by {by}");
        let day = |l: &LockInfo| l.at.as_deref().and_then(day_of).map(|(d, _)| d);
        if let Some(d) = day(first)
            && locks
                .values()
                .all(|l| day(l).as_deref() == Some(d.as_str()))
        {
            let _ = write!(line, " on {d}");
        }
    }
    let which = curvyo_connector_core::machine_option(machine);
    let _ = write!(line, " \u{b7} curvyoctl settings unlock{which}");
    Some(line)
}

/// "2 rows locked, not written: $110, $111." (UX 3.3).
pub(super) fn not_written(keys: &[&SettingKey]) -> Option<String> {
    if keys.is_empty() {
        return None;
    }
    let list: Vec<String> = keys.iter().map(ToString::to_string).collect();
    let rows = if keys.len() == 1 { "row" } else { "rows" };
    Some(format!(
        "{} {rows} locked, not written: {}.",
        keys.len(),
        list.join(", ")
    ))
}
