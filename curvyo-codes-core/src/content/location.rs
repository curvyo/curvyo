//! The Location payload (a `geo:` URI or a map link), the decimal degrees it is built from and the
//! parser of a pasted position.
//!
//! Sources, as read for slice 2 of `specs/0170-qr-studio`: RFC 5870 (`geo:<lat>,<lon>`); the form
//! `geo:<lat>,<lon>?q=<lat>,<lon>(<label>)` is what phones read for a label and is **not** part of the
//! RFC (the form's tooltip says so); the three map link shapes are the spec's (criterion 27). The texts
//! were not re-fetched for this build.
//!
//! Degrees are never floats: a coordinate is an integer count of micro-degrees (1e-6 degree, about
//! 0.1 m). Text with more than six decimals is rounded half up on its magnitude; a degrees, minutes,
//! seconds value is summed in micro arc-seconds and divided by 3600, rounded half up, so
//! 52 31' 12" is exactly 52.52.

use super::uri::{percent_decode, percent_encode};
use super::{Built, FieldProblem, Payload};

/// What the output is: a `geo:` URI or a link to a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocationMode {
    /// `geo:<lat>,<lon>` (the default).
    Geo,
    /// A link to a map service.
    Map,
}

impl LocationMode {
    /// Every mode, in form order.
    pub const ALL: [Self; 2] = [Self::Geo, Self::Map];

    /// The stored id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Geo => "geo",
            Self::Map => "map",
        }
    }

    /// The mode a stored id names; an unknown id reads as `geo`.
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|mode| mode.id() == id)
            .unwrap_or(Self::Geo)
    }
}

/// The map service of a map link (criterion 27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapChoice {
    /// OpenStreetMap (the default).
    Osm,
    /// Google Maps.
    Google,
    /// Apple Maps.
    Apple,
}

impl MapChoice {
    /// Every service, in form order.
    pub const ALL: [Self; 3] = [Self::Osm, Self::Google, Self::Apple];

    /// The stored id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Osm => "osm",
            Self::Google => "google",
            Self::Apple => "apple",
        }
    }

    /// The service a stored id names; an unknown id reads as OpenStreetMap.
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|map| map.id() == id)
            .unwrap_or(Self::Osm)
    }
}

const MICRO: i64 = 1_000_000;
const LAT_MAX: i64 = 90 * MICRO;
const LON_MAX: i64 = 180 * MICRO;
/// A latitude this far beyond 90 degrees with a plausible latitude in the longitude field reads as a
/// swapped pair (**Proposal**: one degree).
const SWAPPED_BEYOND: i64 = 91 * MICRO;

/// Why a typed coordinate is no number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    Empty,
    /// `52,5200`: a comma where a point belongs.
    Comma,
    NotNumber,
}

/// Digits and an optional point, as micro units; an unsigned magnitude (0.000001 is 1).
fn magnitude(text: &str) -> Option<i64> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if (whole.is_empty() && fraction.is_empty())
        || !whole.chars().all(|c| c.is_ascii_digit())
        || !fraction.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let whole = whole.chars().fold(0_i64, |sum, c| {
        (sum * 10 + i64::from(c as u8 - b'0')).min(1_000_000_000)
    });
    let mut digits = fraction.chars().map(|c| i64::from(c as u8 - b'0'));
    let mut micro = 0;
    for _ in 0..6 {
        micro = micro * 10 + digits.next().unwrap_or(0);
    }
    let round = i64::from(digits.next().unwrap_or(0) >= 5);
    Some(whole * MICRO + micro + round)
}

/// The signed micro-degrees of a typed decimal number.
fn parse(text: &str) -> Result<i64, Fault> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Fault::Empty);
    }
    let (negative, digits) = match text.as_bytes()[0] {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    if let Some(value) = magnitude(digits) {
        return Ok(if negative { -value } else { value });
    }
    let parts: Vec<&str> = digits.split(',').collect();
    let comma = parts.len() == 2
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()));
    Err(if comma {
        Fault::Comma
    } else {
        Fault::NotNumber
    })
}

/// Micro-degrees as text: a point, at most six decimals, trailing zeros trimmed, no `-0`.
fn format_micro(value: i64) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let magnitude = value.abs();
    let (whole, fraction) = (magnitude / MICRO, magnitude % MICRO);
    if fraction == 0 {
        format!("{sign}{whole}")
    } else {
        let fraction = format!("{fraction:06}");
        format!("{sign}{whole}.{}", fraction.trim_end_matches('0'))
    }
}

/// A coordinate field as the problem a form field shows, or its micro-degrees.
fn coordinate(
    key: &'static str,
    prefix: &'static str,
    text: &str,
    limit: i64,
) -> Result<i64, FieldProblem> {
    let id = |suffix: &str| match (prefix, suffix) {
        ("lat", "empty") => "location_lat_empty",
        ("lat", "range") => "location_lat_range",
        ("lon", "empty") => "location_lon_empty",
        _ => "location_lon_range",
    };
    match parse(text) {
        Ok(value) if value.abs() <= limit => Ok(value),
        Ok(_) => Err(FieldProblem::new(key, id("range"))),
        Err(Fault::Empty) => Err(FieldProblem::new(key, id("empty"))),
        Err(Fault::Comma) => Err(FieldProblem::new(key, "location_decimal_comma")),
        Err(Fault::NotNumber) => Err(FieldProblem::new(key, "location_not_number")),
    }
}

/// The text of a place for a label: percent-encoded, so a parenthesis in it cannot end the label.
fn label_text(label: &str) -> String {
    percent_encode(label.trim(), "")
}

/// The payload of a location (criteria 27 to 29).
pub(crate) fn build(
    latitude: &str,
    longitude: &str,
    mode: LocationMode,
    map: MapChoice,
    label: &str,
) -> Built {
    let lat = coordinate("location_lat", "lat", latitude, LAT_MAX);
    let lon = coordinate("location_lon", "lon", longitude, LON_MAX);
    let (lat, lon) = match (lat, lon) {
        (Ok(lat), Ok(lon)) => (lat, lon),
        (lat, lon) => {
            let mut problems = Vec::new();
            match lat {
                // A latitude well beyond 90 (a typo just over it is a range error) next to a
                // longitude that would do as a latitude: the pair is swapped.
                Err(problem)
                    if problem.id == "location_lat_range"
                        && matches!(parse(latitude), Ok(value) if value.abs() > SWAPPED_BEYOND)
                        && matches!(&lon, Ok(value) if value.abs() <= LAT_MAX) =>
                {
                    problems.push(FieldProblem::new("location_lat", "location_swapped"));
                }
                Err(problem) => problems.push(problem),
                Ok(_) => {}
            }
            problems.extend(lon.err());
            return Err(problems);
        }
    };
    let (lat, lon) = (format_micro(lat), format_micro(lon));
    let label = label.trim();
    let text = match (mode, map) {
        (LocationMode::Geo, _) if label.is_empty() => format!("geo:{lat},{lon}"),
        (LocationMode::Geo, _) => {
            format!("geo:{lat},{lon}?q={lat},{lon}({})", label_text(label))
        }
        (LocationMode::Map, MapChoice::Osm) => {
            format!("https://www.openstreetmap.org/?mlat={lat}&mlon={lon}#map=17/{lat}/{lon}")
        }
        (LocationMode::Map, MapChoice::Google) => {
            format!("https://www.google.com/maps?q={lat},{lon}")
        }
        (LocationMode::Map, MapChoice::Apple) if label.is_empty() => {
            format!("https://maps.apple.com/?ll={lat},{lon}")
        }
        (LocationMode::Map, MapChoice::Apple) => {
            format!(
                "https://maps.apple.com/?ll={lat},{lon}&q={}",
                label_text(label)
            )
        }
    };
    Ok(Payload {
        text,
        notes: Vec::new(),
    })
}

/// The pair of a `lat,lon` text of two decimal numbers.
fn pair_of(text: &str) -> Option<(i64, i64)> {
    let (lat, lon) = text.split_once(',')?;
    Some((parse(lat).ok()?, parse(lon).ok()?))
}

/// What a location payload holds: `(latitude, longitude, mode, map, label)`.
pub(crate) type Place = (String, String, LocationMode, MapChoice, String);

fn query_value<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

fn place((lat, lon): (i64, i64), mode: LocationMode, map: MapChoice, label: &str) -> Option<Place> {
    (lat.abs() <= LAT_MAX && lon.abs() <= LON_MAX).then(|| {
        (
            format_micro(lat),
            format_micro(lon),
            mode,
            map,
            label.to_owned(),
        )
    })
}

/// The place a payload holds: a `geo:` URI or one of the three map links; `None` for any other.
pub(crate) fn read(payload: &str) -> Option<Place> {
    let payload = payload.trim();
    let lower = payload.to_ascii_lowercase();
    if lower.starts_with("geo:") {
        let rest = &payload[4..];
        let (coords, query) = rest.split_once('?').unwrap_or((rest, ""));
        let coords = coords.split(';').next().unwrap_or("");
        let mut parts = coords.split(',');
        let pair = (parse(parts.next()?).ok()?, parse(parts.next()?).ok()?);
        // The label of `q=<lat>,<lon>(<label>)`.
        let label = query_value(query, "q")
            .and_then(|q| q.split_once('(').map(|(_, tail)| tail))
            .and_then(|tail| tail.strip_suffix(')'))
            .map(percent_decode)
            .unwrap_or_default();
        return place(pair, LocationMode::Geo, MapChoice::Osm, &label);
    }
    let after_scheme = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let body = &payload[payload.len() - after_scheme.len()..];
    let (path, fragment) = body.split_once('#').unwrap_or((body, ""));
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let host = path.split('/').next().unwrap_or("").to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    if host == "openstreetmap.org" {
        let pair = (
            parse(query_value(query, "mlat")?).ok()?,
            parse(query_value(query, "mlon")?).ok()?,
        );
        return place(pair, LocationMode::Map, MapChoice::Osm, "");
    }
    if host == "google.com" || host == "maps.google.com" {
        let pair = pair_of(&percent_decode(query_value(query, "q")?))?;
        return place(pair, LocationMode::Map, MapChoice::Google, "");
    }
    if host == "maps.apple.com" {
        let pair = pair_of(&percent_decode(query_value(query, "ll")?))?;
        let label = query_value(query, "q")
            .map(percent_decode)
            .unwrap_or_default();
        return place(pair, LocationMode::Map, MapChoice::Apple, &label);
    }
    let _ = fragment;
    None
}

// ---- pasting a position -------------------------------------------------------------------------------

/// A latitude and a longitude as the two fields take them: decimal degrees as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coordinates {
    /// The latitude, decimal degrees with a point.
    pub latitude: String,
    /// The longitude.
    pub longitude: String,
}

/// The two numbers of a plain pair. A comma with a space after it, a semicolon or a tab separates; a
/// lone comma between two whole numbers (`52,5200`) is a decimal comma, not a pair.
fn plain_pair(text: &str) -> Option<(i64, i64)> {
    let parts: Vec<&str> = if text.contains(';') {
        text.split(';').collect()
    } else if text.contains('\t') {
        text.split('\t').collect()
    } else if text.matches(',').count() == 1 {
        let (lat, lon) = text.split_once(',')?;
        let whole = |part: &str| part.trim().chars().all(|c| c.is_ascii_digit() || c == '-');
        if whole(lat) && whole(lon) && !text.contains(", ") {
            return None;
        }
        vec![lat, lon]
    } else {
        text.split_whitespace().collect()
    };
    let [lat, lon] = parts.as_slice() else {
        return None;
    };
    Some((parse(lat).ok()?, parse(lon).ok()?))
}

/// One degrees group of a degrees and minutes or degrees, minutes and seconds text.
fn dms_value(numbers: &[&str]) -> Option<i64> {
    let units: Vec<i64> = numbers
        .iter()
        .map(|n| magnitude(n))
        .collect::<Option<_>>()?;
    let whole = |value: i64| value % MICRO == 0;
    let total = match units[..] {
        [degrees] => return Some(degrees),
        [degrees, minutes] => {
            if !whole(degrees) || minutes >= 60 * MICRO {
                return None;
            }
            degrees * 3600 + minutes * 60
        }
        [degrees, minutes, seconds] => {
            if !whole(degrees) || !whole(minutes) || minutes >= 60 * MICRO || seconds >= 60 * MICRO
            {
                return None;
            }
            degrees * 3600 + minutes * 60 + seconds
        }
        _ => return None,
    };
    Some((total + 1800) / 3600)
}

/// One piece of a pair written with hemisphere letters.
enum Token {
    Number(String),
    Hemisphere(char),
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut found = Vec::new();
    let mut current = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || c == '.' {
            current.push(c);
            continue;
        }
        if !current.is_empty() {
            found.push(Token::Number(std::mem::take(&mut current)));
        }
        match c {
            'N' | 'S' | 'E' | 'W' | 'n' | 's' | 'e' | 'w' => {
                found.push(Token::Hemisphere(c.to_ascii_uppercase()));
            }
            '\u{b0}' | '\u{ba}' | '\'' | '"' | '\u{2032}' | '\u{2033}' | '\u{2019}'
            | '\u{201d}' | ',' | ';' | '\t' | ' ' => {}
            _ => return None,
        }
    }
    Some(found)
}

/// A pair written with the letters N, S, E and W, the letter after its numbers or before them:
/// `52\u{b0} 31.2' N, 13\u{b0} 24.3' E`, `N 52 31 12 E 13 24 18`.
fn hemisphere_pair(text: &str) -> Option<(i64, i64)> {
    let found = tokens(text)?;
    let mut groups: Vec<(char, Vec<String>)> = Vec::new();
    if matches!(found.first(), Some(Token::Hemisphere(_))) {
        for token in found {
            match token {
                Token::Hemisphere(letter) => groups.push((letter, Vec::new())),
                Token::Number(number) => groups.last_mut()?.1.push(number),
            }
        }
    } else {
        let mut numbers = Vec::new();
        for token in found {
            match token {
                Token::Number(number) => numbers.push(number),
                Token::Hemisphere(letter) => groups.push((letter, std::mem::take(&mut numbers))),
            }
        }
        if !numbers.is_empty() {
            return None;
        }
    }
    let [first, second] = groups.as_slice() else {
        return None;
    };
    let value = |(letter, numbers): &(char, Vec<String>)| {
        let numbers: Vec<&str> = numbers.iter().map(String::as_str).collect();
        let degrees = dms_value(&numbers)?;
        Some((
            *letter,
            if matches!(letter, 'S' | 'W') {
                -degrees
            } else {
                degrees
            },
        ))
    };
    let (a, b) = (value(first)?, value(second)?);
    match (a.0, b.0) {
        ('N' | 'S', 'E' | 'W') => Some((a.1, b.1)),
        ('E' | 'W', 'N' | 'S') => Some((b.1, a.1)),
        _ => None,
    }
}

/// The position a pasted text holds, as the two decimal fields: a pair of decimal degrees, degrees
/// with decimal minutes or with minutes and seconds (N, S, E, W), a `geo:` URI or a map link. `None`
/// for anything else, which pastes as text (criterion 29). The values are not range checked: the
/// fields say what is wrong with them.
#[must_use]
pub fn parse_coordinates(text: &str) -> Option<Coordinates> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let pair = if lower.starts_with("geo:") || lower.starts_with("http") {
        let found = read(text)?;
        (parse(&found.0).ok()?, parse(&found.1).ok()?)
    } else {
        let inner = text
            .strip_prefix('(')
            .and_then(|t| t.strip_suffix(')'))
            .or_else(|| text.strip_prefix('[').and_then(|t| t.strip_suffix(']')))
            .unwrap_or(text);
        if inner
            .chars()
            .any(|c| matches!(c.to_ascii_uppercase(), 'N' | 'S' | 'E' | 'W'))
        {
            hemisphere_pair(inner)?
        } else {
            plain_pair(inner)?
        }
    };
    Some(Coordinates {
        latitude: format_micro(pair.0),
        longitude: format_micro(pair.1),
    })
}

/// The text `text` as decimal degrees with a point, when it is one number (a comma read as the
/// point): what the "Use a decimal point" fix writes.
#[must_use]
pub fn with_decimal_point(text: &str) -> String {
    text.trim().replace(',', ".")
}
