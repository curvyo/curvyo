//! The Calendar payload: a `VCALENDAR` with one `VEVENT`, and the date and time text it takes.
//!
//! Sources, as read for slice 3 of `specs/0170-qr-studio`: RFC 5545 (iCalendar) sections 3.1 (lines
//! end in CRLF, folded at 75 octets), 3.3.5 and 3.3.4 (date-time and date forms), 3.8.2.2 (`DTEND` of
//! a date event is exclusive) and 3.3.11 (text escaping). The text of RFC 5545 was **not re-fetched**
//! for this build; the forms above are written from the RFC as known, and read back by a test-only
//! parser. Escaping and folding are the vCard's (`vcard.rs`).
//!
//! The core has no time zone database (ADR 0108 decision 7). A named zone is converted with the UTC
//! offset the shell stored at the edit (`calendar_start_offset`, `calendar_end_offset`, `+01:00`; the
//! words `ambiguous` and `skipped` mark the two daylight-saving cases), so every peer writes the same
//! bytes. Everything is integer arithmetic on civil dates: no float, no clock.
//!
//! `UID` is the 64-bit FNV-1a hash (offset basis `0xcbf29ce484222325`, prime `0x100000001b3`) over
//! the UTF-8 bytes of the event's unfolded content lines `DTSTART`, `DTEND`, `SUMMARY`, `LOCATION`,
//! `DESCRIPTION` and `URL` (those present), each followed by one LF, written as 16 lower-case hex
//! digits and `@curvyo.invalid`; the digest is file format. `DTSTAMP` is the start in UTC, a date or
//! floating start at `T000000Z` (criterion 37).

use super::vcard::{date_of, escape, fold, unfold, uri_value};
use super::vcard_read::text_of;
use super::{Built, FieldProblem, Payload};

/// How the times are read: this computer's zone (by the stored offsets), UTC, or the scanner's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarZone {
    /// A named zone, converted with the stored offsets (the default).
    Local,
    /// UTC.
    Utc,
    /// No zone: the scanner's local time.
    Floating,
}

impl CalendarZone {
    /// Every zone choice, in form order.
    pub const ALL: [Self; 3] = [Self::Local, Self::Utc, Self::Floating];

    /// The stored id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Utc => "utc",
            Self::Floating => "floating",
        }
    }

    /// The zone a stored id names; an unknown id reads as this computer's zone.
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|zone| zone.id() == id)
            .unwrap_or(Self::Local)
    }
}

/// The fields of an event, as typed. The last four are written by the shell with the edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calendar {
    /// The title (`SUMMARY`).
    pub title: String,
    /// The start date as typed.
    pub start_date: String,
    /// The start time as typed.
    pub start_time: String,
    /// The end date as typed; empty is the start date.
    pub end_date: String,
    /// The end time as typed.
    pub end_time: String,
    /// A whole-day event: the times are ignored, the end is the last day.
    pub all_day: bool,
    /// How the times are read.
    pub zone: CalendarZone,
    /// The place.
    pub location: String,
    /// The description.
    pub description: String,
    /// A link.
    pub url: String,
    /// The name of the zone the offsets belong to (shell state, shown read-only).
    pub zone_name: String,
    /// The offset of the start, `+01:00`, `ambiguous` or `skipped`.
    pub start_offset: String,
    /// The offset of the end.
    pub end_offset: String,
    /// The choice for a repeated hour: `ask`, `before` or `after` (shell state).
    pub fold: String,
    /// Whether a time is in a repeated hour (shell state, shows the choice).
    pub ambiguous: bool,
}

impl Calendar {
    /// An event with every field empty.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            title: String::new(),
            start_date: String::new(),
            start_time: String::new(),
            end_date: String::new(),
            end_time: String::new(),
            all_day: false,
            zone: CalendarZone::Local,
            location: String::new(),
            description: String::new(),
            url: String::new(),
            zone_name: String::new(),
            start_offset: String::new(),
            end_offset: String::new(),
            fold: "ask".to_owned(),
            ambiguous: false,
        }
    }
}

/// A date as `(year, month, day)`; the year is required here.
fn civil(text: &str) -> Option<(i64, u32, u32)> {
    let (year, month, day) = date_of(text)?;
    Some((i64::from(year?), month, day))
}

/// Days since 1970-01-01 of a civil date (proleptic Gregorian).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_index = i64::from((month + 9) % 12);
    let day_of_year = (153 * month_index + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The civil date of a day count since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = u32::try_from(day_of_year - (153 * month_index + 2) / 5 + 1).unwrap_or(1);
    let month = u32::try_from(if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    })
    .unwrap_or(1);
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The date as the form writes it back at commit: `YYYY-MM-DD`; `None` for text that is no date
/// (a year is required).
#[must_use]
pub fn normalised_date(text: &str) -> Option<String> {
    civil(text).map(|(year, month, day)| format!("{year:04}-{month:02}-{day:02}"))
}

/// The time as the form writes it back: `HH:MM`, from `17:00`, `1700`, `17.00`, `5pm`, `5:30 pm`.
#[must_use]
pub fn normalised_time(text: &str) -> Option<String> {
    let lower = text.trim().to_ascii_lowercase();
    let (body, meridiem) = if let Some(rest) = lower.strip_suffix("pm") {
        (rest.trim(), Some(true))
    } else if let Some(rest) = lower.strip_suffix("am") {
        (rest.trim(), Some(false))
    } else {
        (lower.as_str(), None)
    };
    let number = |part: &str| -> Option<u32> {
        (!part.is_empty() && part.len() <= 2 && part.chars().all(|c| c.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    let (hour, minute) = if let Some((hour, minute)) = body.split_once([':', '.']) {
        (number(hour)?, number(minute)?)
    } else if body.chars().all(|c| c.is_ascii_digit()) && matches!(body.len(), 3 | 4) {
        let split = body.len() - 2;
        (number(&body[..split])?, number(&body[split..])?)
    } else {
        (number(body)?, 0)
    };
    let hour = match meridiem {
        Some(pm) => {
            if !(1..=12).contains(&hour) {
                return None;
            }
            hour % 12 + if pm { 12 } else { 0 }
        }
        None => hour,
    };
    (hour < 24 && minute < 60).then(|| format!("{hour:02}:{minute:02}"))
}

/// The minutes of a stored offset (`+01:00`), `None` for another text.
fn offset_minutes(text: &str) -> Option<i64> {
    let sign = match text.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let (hours, minutes) = text[1..].split_once(':')?;
    let (hours, minutes): (i64, i64) = (hours.parse().ok()?, minutes.parse().ok()?);
    (hours < 24 && minutes < 60 && hours.to_string().len() <= 2)
        .then_some(sign * (hours * 60 + minutes))
}

/// The minutes since 1970-01-01 00:00 of a civil date and a `HH:MM` time, as read on the clock.
fn clock_minutes((year, month, day): (i64, u32, u32), time: &str) -> i64 {
    let (hour, minute) = time.split_once(':').unwrap_or(("0", "0"));
    days_from_civil(year, month, day) * 1440
        + hour.parse::<i64>().unwrap_or(0) * 60
        + minute.parse::<i64>().unwrap_or(0)
}

/// `YYYYMMDDTHHMMSS` of a minute count.
fn stamp(minutes: i64) -> String {
    let (year, month, day) = civil_from_days(minutes.div_euclid(1440));
    let of_day = minutes.rem_euclid(1440);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}00",
        of_day / 60,
        of_day % 60
    )
}

/// One end of the event, read: its clock minutes and the offset it is converted with.
struct Point {
    clock: i64,
    utc: i64,
}

/// The offset of one end of a timed event in `zone`; the words of the daylight-saving cases and a
/// missing offset are problems of the fields named.
fn offset_of(
    calendar: &Calendar,
    text: &str,
    time_key: &'static str,
    problems: &mut Vec<FieldProblem>,
) -> i64 {
    if calendar.zone != CalendarZone::Local {
        return 0;
    }
    match text {
        "ambiguous" => problems.push(FieldProblem::new("calendar_fold", "calendar_ambiguous")),
        "skipped" => problems.push(FieldProblem::new(time_key, "calendar_skipped")),
        other => {
            if let Some(minutes) = offset_minutes(other) {
                return minutes;
            }
            problems.push(FieldProblem::new(
                "calendar_zone",
                "calendar_offset_missing",
            ));
        }
    }
    0
}

fn point(
    date: &str,
    time: &str,
    (date_key, time_key): (&'static str, &'static str),
    problems: &mut Vec<FieldProblem>,
) -> Option<(i64, u32, u32)> {
    if date.trim().is_empty() {
        problems.push(FieldProblem::new(date_key, "calendar_date_empty"));
        return None;
    }
    let found = civil(date);
    if found.is_none() {
        problems.push(FieldProblem::new(date_key, "calendar_date_invalid"));
    }
    if !time.is_empty() && normalised_time(time).is_none() {
        problems.push(FieldProblem::new(time_key, "calendar_time_invalid"));
    }
    found
}

fn fnv1a(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn push_text(lines: &mut Vec<String>, name: &str, text: &str) {
    if !text.trim().is_empty() {
        lines.push(format!("{name}:{}", escape(text)));
    }
}

/// The event's fields as one `VCALENDAR` (criteria 35 to 37).
#[allow(clippy::too_many_lines)] // one checked pass over the fields, the lines follow at the end
pub(crate) fn build(calendar: &Calendar) -> Built {
    let mut problems = Vec::new();
    if calendar.title.trim().is_empty() {
        problems.push(FieldProblem::new("calendar_title", "calendar_title_empty"));
    }
    let timed = !calendar.all_day;
    let start_time = normalised_time(&calendar.start_time);
    if timed && calendar.start_time.trim().is_empty() {
        problems.push(FieldProblem::new(
            "calendar_start_time",
            "calendar_start_time_empty",
        ));
    }
    let start = point(
        &calendar.start_date,
        if timed { &calendar.start_time } else { "" },
        ("calendar_start_date", "calendar_start_time"),
        &mut problems,
    );
    let has_end =
        !calendar.end_date.trim().is_empty() || (timed && !calendar.end_time.trim().is_empty());
    let mut end = None;
    if has_end {
        let end_text = if calendar.end_date.trim().is_empty() {
            &calendar.start_date
        } else {
            &calendar.end_date
        };
        if timed && calendar.end_time.trim().is_empty() {
            problems.push(FieldProblem::new(
                "calendar_end_time",
                "calendar_end_time_empty",
            ));
        }
        end = point(
            end_text,
            if timed { &calendar.end_time } else { "" },
            ("calendar_end_date", "calendar_end_time"),
            &mut problems,
        );
    }
    let (mut start_point, mut end_point) = (None, None);
    if timed {
        // An offset is asked for only once the time it belongs to reads, so an empty form shows
        // the missing title or date and not the zone.
        let end_time = normalised_time(&calendar.end_time);
        let start_offset = if start.is_some() && start_time.is_some() {
            offset_of(
                calendar,
                &calendar.start_offset,
                "calendar_start_time",
                &mut problems,
            )
        } else {
            0
        };
        let end_offset = if end.is_some() && end_time.is_some() {
            offset_of(
                calendar,
                &calendar.end_offset,
                "calendar_end_time",
                &mut problems,
            )
        } else {
            0
        };
        if let (Some(date), Some(time)) = (start, &start_time) {
            let clock = clock_minutes(date, time);
            start_point = Some(Point {
                clock,
                utc: clock - start_offset,
            });
        }
        if let (Some(date), Some(time)) = (end, end_time) {
            let clock = clock_minutes(date, &time);
            end_point = Some(Point {
                clock,
                utc: clock - end_offset,
            });
        }
        if let (Some(from), Some(to)) = (&start_point, &end_point)
            && to.utc < from.utc
        {
            problems.push(FieldProblem::new(
                "calendar_end_date",
                "calendar_end_before_start",
            ));
        }
    } else if let (Some(from), Some(to)) = (start, end)
        && days_from_civil(to.0, to.1, to.2) < days_from_civil(from.0, from.1, from.2)
    {
        problems.push(FieldProblem::new(
            "calendar_end_date",
            "calendar_end_before_start",
        ));
    }
    problems.dedup();
    if !problems.is_empty() {
        return Err(problems);
    }
    // invariant: no problem means the start date parsed, and a timed start also has its time.
    let start = start.unwrap_or((1970, 1, 1));
    let local = calendar.zone == CalendarZone::Local;
    let written = |point: &Point| {
        let minutes = if local { point.utc } else { point.clock };
        let suffix = if calendar.zone == CalendarZone::Floating {
            ""
        } else {
            "Z"
        };
        format!("{}{suffix}", stamp(minutes))
    };
    let mut lines = Vec::new();
    let day = |(year, month, day): (i64, u32, u32)| format!("{year:04}{month:02}{day:02}");
    let dtstamp = if timed {
        let from = start_point.as_ref();
        lines.push(format!("DTSTART:{}", from.map(written).unwrap_or_default()));
        if let Some(to) = &end_point {
            lines.push(format!("DTEND:{}", written(to)));
        }
        match (from, calendar.zone) {
            (Some(from), CalendarZone::Local | CalendarZone::Utc) => {
                format!("{}Z", stamp(if local { from.utc } else { from.clock }))
            }
            _ => format!("{}T000000Z", day(start)),
        }
    } else {
        lines.push(format!("DTSTART;VALUE=DATE:{}", day(start)));
        if let Some(last) = end {
            let next = civil_from_days(days_from_civil(last.0, last.1, last.2) + 1);
            lines.push(format!("DTEND;VALUE=DATE:{}", day(next)));
        }
        format!("{}T000000Z", day(start))
    };
    push_text(&mut lines, "SUMMARY", &calendar.title);
    push_text(&mut lines, "LOCATION", &calendar.location);
    push_text(&mut lines, "DESCRIPTION", &calendar.description);
    if !calendar.url.trim().is_empty() {
        lines.push(format!("URL:{}", uri_value(&calendar.url)));
    }
    let mut hashed = String::new();
    for line in &lines {
        hashed.push_str(line);
        hashed.push('\n');
    }
    let mut all = vec![
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        "PRODID:-//Curvyo//QR studio//EN".to_owned(),
        "BEGIN:VEVENT".to_owned(),
        format!("UID:{:016x}@curvyo.invalid", fnv1a(&hashed)),
        format!("DTSTAMP:{dtstamp}"),
    ];
    all.extend(lines);
    all.push("END:VEVENT".to_owned());
    all.push("END:VCALENDAR".to_owned());
    let mut text = String::new();
    for line in all {
        text.push_str(&fold(&line));
        text.push_str("\r\n");
    }
    Ok(Payload {
        text,
        notes: Vec::new(),
    })
}

/// One `DTSTART` or `DTEND` value: the date, the time of a date-time and whether it ends in `Z`.
type Stamp = ((i64, u32, u32), Option<(u32, u32)>, bool);

fn read_stamp(value: &str) -> Option<Stamp> {
    let value = value.trim();
    let (date, time) = value
        .split_once('T')
        .map_or((value, None), |(d, t)| (d, Some(t)));
    let number = |text: &str| -> Option<u32> {
        text.chars()
            .all(|c| c.is_ascii_digit())
            .then(|| text.parse().ok())?
    };
    if date.len() != 8 {
        return None;
    }
    let day = (
        i64::from(number(&date[..4])?),
        number(&date[4..6])?,
        number(&date[6..])?,
    );
    let Some(time) = time else {
        return Some((day, None, false));
    };
    let (clock, utc) = time
        .strip_suffix('Z')
        .map_or((time, false), |clock| (clock, true));
    if clock.len() != 6 || &clock[4..] != "00" {
        return None;
    }
    Some((
        day,
        Some((number(&clock[..2])?, number(&clock[2..4])?)),
        utc,
    ))
}

fn iso(day: (i64, u32, u32)) -> String {
    format!("{:04}-{:02}-{:02}", day.0, day.1, day.2)
}

/// The fields of a `VCALENDAR` of one event (`read`): all-day, UTC and floating events read as
/// they are, a UTC time as UTC (the stored offsets are not recoverable); `None` for any other text.
pub(crate) fn read(payload: &str) -> Option<Calendar> {
    if !payload
        .trim_start()
        .to_ascii_uppercase()
        .starts_with("BEGIN:VCALENDAR")
    {
        return None;
    }
    let mut event = Calendar::empty();
    let mut found_start = false;
    for line in unfold(payload).lines() {
        let Some((head, value)) = line.split_once(':') else {
            continue;
        };
        let name = head.split(';').next().unwrap_or("").to_ascii_uppercase();
        match name.as_str() {
            "SUMMARY" => event.title = text_of(value),
            "LOCATION" => event.location = text_of(value),
            "DESCRIPTION" => event.description = text_of(value),
            "URL" => value.clone_into(&mut event.url),
            "DTSTART" | "DTEND" => {
                let (day, time, utc) = read_stamp(value)?;
                let start = name == "DTSTART";
                if start {
                    found_start = true;
                    event.all_day = time.is_none();
                    event.zone = if utc {
                        CalendarZone::Utc
                    } else {
                        CalendarZone::Floating
                    };
                }
                // A date event's end is exclusive: the form holds the last day.
                let day = if time.is_none() && !start {
                    civil_from_days(days_from_civil(day.0, day.1, day.2) - 1)
                } else {
                    day
                };
                let clock = time.map(|(hour, minute)| format!("{hour:02}:{minute:02}"));
                let (date_field, time_field) = if start {
                    (&mut event.start_date, &mut event.start_time)
                } else {
                    (&mut event.end_date, &mut event.end_time)
                };
                *date_field = iso(day);
                *time_field = clock.unwrap_or_default();
            }
            _ => {}
        }
    }
    found_start.then_some(event)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_days_round_trip_over_the_calendar() {
        for days in (-800_000..800_000).step_by(37) {
            let (year, month, day) = civil_from_days(days);
            assert_eq!(days_from_civil(year, month, day), days);
        }
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(
            civil_from_days(days_from_civil(2024, 2, 29) + 1),
            (2024, 3, 1)
        );
    }

    #[test]
    fn typed_times_read() {
        for (typed, written) in [
            ("17:00", "17:00"),
            ("1700", "17:00"),
            ("5pm", "17:00"),
            ("5:30 PM", "17:30"),
            ("12am", "00:00"),
            ("12pm", "12:00"),
            ("9.05", "09:05"),
            ("930", "09:30"),
        ] {
            assert_eq!(normalised_time(typed).as_deref(), Some(written), "{typed}");
        }
        for bad in ["", "24:00", "13pm", "0pm", "12:60", "abc", "5:5:5"] {
            assert_eq!(normalised_time(bad), None, "{bad}");
        }
    }
}
