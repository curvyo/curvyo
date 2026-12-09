//! The `.gpl` text of one palette (`specs/0022-color-management` criteria 25 to 35, 40 and 43 to
//! 55, ADR 1v1w decisions 1, 3 to 5): the plain text file GIMP writes and Inkscape and Ink/Stitch
//! read, and the same text with `# curvyo:` comment lines that carry what `.gpl` cannot hold.
//!
//! Pure: bytes or text in, text out. The first line is `GIMP Palette`; optional `Name:` and
//! `Columns:` lines and `#` comments follow; then one colour per line, three integers 0 to 255
//! separated by blanks and an optional name. The import reader here is tolerant; the strict store
//! reader is `palette_store`, on the same line helpers.

use std::collections::HashSet;
use std::fmt::Write as _;

use crate::colour_swatch::Swatch;
use crate::palette_record::{MAX_PALETTE_ENTRIES, PaletteEntry};
use curvyo_document_core::Color;

/// The largest file read, bytes (criterion 25).
pub const MAX_GPL_BYTES: usize = 256 * 1024;
/// The longest entry name, in characters (criterion 47).
pub const MAX_ENTRY_NAME_CHARS: usize = 40;
/// The longest thread maker, in characters.
pub const MAX_MAKER_CHARS: usize = 40;
/// The longest thread code, in characters.
pub const MAX_CODE_CHARS: usize = 24;

/// Why a file was refused; the texts are the lines the panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GplError {
    /// More than 256 KiB.
    #[error("File is too large.")]
    TooLarge,
    /// Empty, or the first line is not `GIMP Palette`.
    #[error("Not a GIMP palette.")]
    NotAPalette,
    /// No line holds a usable colour.
    #[error("No colors found in the file.")]
    NoColours,
}

/// What a file lost on the way in (criteria 28 to 31, 48, 52): each colour line is counted once, in
/// this order: unreadable, duplicate, beyond the limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GplReport {
    /// Lines that are no colour: not three integers 0 to 255 first.
    pub unreadable: usize,
    /// Colours equal to an earlier usable one (RGBA, maker and code).
    pub duplicates: usize,
    /// Usable colours after the entry limit.
    pub beyond: usize,
    /// Names longer than 40 characters, cut.
    pub names_cut: usize,
}

impl GplReport {
    /// Whether anything was left out or cut.
    #[must_use]
    pub const fn skipped(&self) -> bool {
        self.unreadable + self.duplicates + self.beyond + self.names_cut > 0
    }
}

/// A palette read from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GplPalette {
    /// The `Name:` value, else the file name without its extension; trimming and the length cut
    /// are the import edit's.
    pub name: String,
    /// The usable colours in file order, at most the entry limit.
    pub entries: Vec<PaletteEntry>,
    /// What was left out.
    pub report: GplReport,
}

/// Reads the bytes of a file: at most 256 KiB, UTF-8 decoded lossily (one decode path in both
/// builds), one leading byte order mark dropped.
///
/// # Errors
/// [`GplError`].
pub fn read_gpl(bytes: &[u8], file_name: &str) -> Result<GplPalette, GplError> {
    if bytes.len() > MAX_GPL_BYTES {
        return Err(GplError::TooLarge);
    }
    read_gpl_text(&String::from_utf8_lossy(bytes), file_name)
}

/// One field of a colour line: digits only, 0 to 255.
fn channel(token: &str) -> Option<u8> {
    if token.is_empty() || !token.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    token.parse::<u8>().ok()
}

/// The first blank-separated token of `text` and what follows it.
fn token(text: &str) -> (&str, &str) {
    let text = text.trim_start_matches([' ', '\t']);
    let end = text.find([' ', '\t']).unwrap_or(text.len());
    text.split_at(end)
}

/// The colour a line starts with and the name after it.
pub(crate) fn colour_line(line: &str) -> Option<(Color, &str)> {
    let (r, rest) = token(line);
    let (g, rest) = token(rest);
    let (b, rest) = token(rest);
    Some((
        Color {
            r: channel(r)?,
            g: channel(g)?,
            b: channel(b)?,
        },
        rest.trim(),
    ))
}

/// The file name without its last extension.
fn stem(file_name: &str) -> &str {
    match file_name.rfind('.') {
        Some(at) if at > 0 => &file_name[..at],
        _ => file_name,
    }
}

/// The colour flattened onto white (criterion 54), integer arithmetic so every build writes the
/// same bytes: per channel `(c * a + 255 * (255 - a) + 127) / 255`.
#[must_use]
pub fn flatten(swatch: Swatch) -> Color {
    let a = u32::from(swatch.alpha);
    let mix = |c: u8| {
        let value = (u32::from(c) * a + 255 * (255 - a) + 127) / 255;
        u8::try_from(value.min(255)).unwrap_or(255)
    };
    Color {
        r: mix(swatch.color.r),
        g: mix(swatch.color.g),
        b: mix(swatch.color.b),
    }
}

/// The 6-digit hex of a colour, upper case, no `#`: the name of an unnamed entry.
pub(crate) fn hex6(color: Color) -> String {
    format!("{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}

/// Percent-encodes a maker or code: `%`, blank, `=` and control characters.
fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        if c == '%' || c == ' ' || c == '=' || c.is_control() {
            let mut buf = [0u8; 4];
            for byte in c.encode_utf8(&mut buf).bytes() {
                let _ = write!(out, "%{byte:02X}");
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Undoes [`encode`]; `None` for a bad escape or a result that is not UTF-8.
fn decode(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = value.get(at + 1..at + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// What a `# curvyo: entry` line says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct EntryLine {
    pub rgba: Option<Swatch>,
    pub maker: Option<String>,
    pub code: Option<String>,
}

/// Reads `# curvyo: entry rgba=... maker=... code=...`; keys in any order for the import reader,
/// `None` when the line is no entry line or a key or value is bad.
pub(crate) fn entry_line(line: &str) -> Option<EntryLine> {
    let rest = line.strip_prefix("# curvyo: entry")?;
    let mut parsed = EntryLine::default();
    for pair in rest.split(' ').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=')?;
        match key {
            "rgba" => {
                let hex = format!("#{value}");
                parsed.rgba = Some(Swatch::from_hex(&hex)?);
            }
            "maker" => parsed.maker = Some(decode(value)?),
            "code" => parsed.code = Some(decode(value)?),
            _ => return None,
        }
    }
    Some(parsed)
}

/// An entry line's text; empty when the entry needs none (opaque, no maker, no code).
fn entry_line_text(entry: &PaletteEntry) -> String {
    let mut text = String::new();
    if entry.swatch.alpha < 255 {
        let s = entry.swatch;
        let _ = write!(
            text,
            " rgba={:02X}{:02X}{:02X}{:02X}",
            s.color.r, s.color.g, s.color.b, s.alpha
        );
    }
    if let Some(maker) = &entry.maker {
        let _ = write!(text, " maker={}", encode(maker));
    }
    if let Some(code) = &entry.code {
        let _ = write!(text, " code={}", encode(code));
    }
    if text.is_empty() {
        text
    } else {
        format!("# curvyo: entry{text}\n")
    }
}

/// `value` cut to `max` characters; whether it was cut.
fn cut(value: &str, max: usize) -> (String, bool) {
    let cut: String = value.chars().take(max).collect();
    let was_cut = cut.chars().count() < value.chars().count();
    (cut.trim_end().to_owned(), was_cut)
}

/// What makes two entries one: RGBA, maker and code.
type EntryKey = ([u8; 4], Option<String>, Option<String>);

fn entry_key(entry: &PaletteEntry) -> EntryKey {
    let s = entry.swatch;
    (
        [s.color.r, s.color.g, s.color.b, s.alpha],
        entry.maker.clone(),
        entry.code.clone(),
    )
}

/// Reads the text of a file (a byte order mark is dropped, CRLF is accepted). The identity and
/// the version of a `# curvyo: palette` line are ignored: an import always makes a new palette.
///
/// # Errors
/// [`GplError::NotAPalette`] for an empty text or another first line, [`GplError::NoColours`]
/// when no line holds a usable colour.
pub fn read_gpl_text(text: &str, file_name: &str) -> Result<GplPalette, GplError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("GIMP Palette") {
        return Err(GplError::NotAPalette);
    }
    let mut name: Option<String> = None;
    let mut seen_colour = false;
    let mut report = GplReport::default();
    // Keyed by the whole entry, so a file of 20 000 distinct lines is one linear pass.
    let mut seen: HashSet<EntryKey> = HashSet::new();
    let mut entries: Vec<PaletteEntry> = Vec::new();
    let mut pending: Option<EntryLine> = None;
    for line in lines {
        let line = line.trim();
        let held = pending.take();
        if line.is_empty() {
            continue;
        }
        if let Some(entry) = entry_line(line) {
            pending = Some(entry);
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        // `Name:` and `Columns:` are header lines only before the first colour.
        if !seen_colour {
            if let Some(value) = line.strip_prefix("Name:") {
                name = Some(value.trim().to_owned());
                continue;
            }
            if line.starts_with("Columns:") {
                continue;
            }
        }
        let Some((color, colour_name)) = colour_line(line) else {
            report.unreadable += 1;
            continue;
        };
        seen_colour = true;
        let entry = entry_of(color, colour_name, held, &mut report);
        let key = entry_key(&entry);
        if seen.insert(key) {
            if entries.len() >= MAX_PALETTE_ENTRIES {
                report.beyond += 1;
            } else {
                entries.push(entry);
            }
        } else {
            report.duplicates += 1;
        }
    }
    if entries.is_empty() {
        return Err(GplError::NoColours);
    }
    Ok(GplPalette {
        name: name.unwrap_or_else(|| stem(file_name).to_owned()),
        entries,
        report,
    })
}

/// The entry a colour line makes, with the entry line before it when that is honoured: its
/// `rgba` must flatten to the colour line's colour, else the whole line is ignored (ADR 1v1w
/// decision 3).
fn entry_of(
    color: Color,
    column: &str,
    held: Option<EntryLine>,
    report: &mut GplReport,
) -> PaletteEntry {
    let honoured = held.filter(|line| line.rgba.is_none_or(|rgba| flatten(rgba) == color));
    let swatch = honoured
        .as_ref()
        .and_then(|line| line.rgba)
        .unwrap_or(Swatch { color, alpha: 255 });
    let (named, was_cut) = cut(column, MAX_ENTRY_NAME_CHARS);
    report.names_cut += usize::from(was_cut);
    // A name that is the entry's own hex is no name (ADR 1v1w decision 1).
    let name =
        (!named.is_empty() && !named.eq_ignore_ascii_case(&hex6(swatch.color))).then_some(named);
    let (maker, code) = honoured.map_or((None, None), |line| (line.maker, line.code));
    PaletteEntry {
        swatch,
        name,
        maker,
        code,
    }
}

/// A written file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GplFile {
    /// The text: LF endings, UTF-8, no byte order mark.
    pub text: String,
    /// Entries whose alpha was below FF and were flattened onto white (criterion 55).
    pub flattened: usize,
}

/// The text of a palette for export (criterion 34): `GIMP Palette`, `Name:`, `Columns: 10`, `#`,
/// then per entry an entry line where it needs one and the colour line, red, green and blue
/// right-aligned in width 3, a tab, the name (an unnamed entry is named by its 6-digit hex). The
/// colour is flattened onto white. A control character in a name becomes a space.
#[must_use]
pub fn write_gpl(name: &str, entries: &[PaletteEntry]) -> GplFile {
    write_text(name, None, entries)
}

/// The text of a palette for the store: as [`write_gpl`] with the identity line after `Columns:`.
pub(crate) fn write_text(name: &str, identity: Option<&str>, entries: &[PaletteEntry]) -> GplFile {
    let single = |text: &str| -> String {
        text.chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect()
    };
    let mut text = format!("GIMP Palette\nName: {}\nColumns: 10\n", single(name));
    if let Some(identity) = identity {
        let _ = writeln!(text, "{identity}");
    }
    text.push_str("#\n");
    let mut flattened = 0;
    for entry in entries {
        flattened += usize::from(entry.swatch.alpha < 255);
        text.push_str(&entry_line_text(entry));
        let color = flatten(entry.swatch);
        let label = entry
            .name
            .as_deref()
            .map_or_else(|| hex6(entry.swatch.color), single);
        let _ = writeln!(
            text,
            "{:>3} {:>3} {:>3}\t{label}",
            color.r, color.g, color.b
        );
    }
    GplFile { text, flattened }
}

/// The file name the save dialog proposes: `<name>.gpl` with `/ \ : * ? " < > |` and control
/// characters replaced by `_`.
#[must_use]
pub fn gpl_file_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if "/\\:*?\"<>|".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    format!("{safe}.gpl")
}
