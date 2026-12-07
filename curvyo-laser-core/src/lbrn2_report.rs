//! The lines of the report after a `LightBurn` import with something to act on (`ux-notes.md`
//! section 3, criteria 8, 12, 15, 16 and 19). A clean import has none.

use curvyo_document_core::Length;

use super::Skipped;

/// The most fonts or layer names a report names before "and N more".
const LISTED: usize = 3;

/// One line per missing font up to three, then "and 2 more fonts not found." (criterion 8):
/// `used` is the face drawn instead, `None` when the text was kept as paths.
#[must_use]
pub fn font_kept_as_paths_line(family: &str) -> String {
    format!("Font {family} not found, text kept as paths.")
}

/// "Font Arial Rounded not found, used Source Sans 3." (criterion 8).
#[must_use]
pub fn font_used_line(family: &str, used: &str) -> String {
    format!("Font {family} not found, used {used}.")
}

/// "Skipped: 3 barcodes, 1 array, 2 unknown elements." (criterion 12); `None` for nothing.
#[must_use]
pub fn skipped_line(skipped: &[(Skipped, u32)]) -> Option<String> {
    let mut kinds: Vec<(Skipped, u32)> = skipped.iter().copied().filter(|(_, n)| *n > 0).collect();
    kinds.sort_by_key(|(kind, _)| *kind);
    if kinds.is_empty() {
        return None;
    }
    let words: Vec<String> = kinds.iter().map(|(kind, n)| kind.words(*n)).collect();
    Some(format!("Skipped: {}.", words.join(", ")))
}

/// "Offset Fill read as Fill: C02, C05." (criterion 15); `None` for no layer.
#[must_use]
pub fn offset_fill_line(layers: &[String]) -> Option<String> {
    (!layers.is_empty()).then(|| format!("Offset Fill read as Fill: {}.", listed(layers)))
}

/// "Min power dropped on 2 layers." (criterion 16); `None` for none.
#[must_use]
pub fn min_power_dropped_line(layers: usize) -> Option<String> {
    (layers > 0).then(|| format!("Min power dropped on {}.", layers_word(layers)))
}

/// "Speed or power limited to the machine on 2 layers." (`adrs.md` decision 3, Proposal);
/// `None` for none.
#[must_use]
pub fn clamped_line(layers: usize) -> Option<String> {
    (layers > 0).then(|| {
        format!(
            "Speed or power limited to the machine on {}.",
            layers_word(layers)
        )
    })
}

/// "Work area differs: file 600 x 400 mm, machine 430 x 390 mm." (criterion 19), whole
/// millimetres; `None` when they agree to the millimetre.
#[must_use]
pub fn work_area_line(file: [Length; 2], machine: [Length; 2]) -> Option<String> {
    let whole = |[w, h]: [Length; 2]| (w.as_mm().round(), h.as_mm().round());
    let (file, machine) = (whole(file), whole(machine));
    (file != machine).then(|| {
        format!(
            "Work area differs: file {} x {} mm, machine {} x {} mm.",
            file.0, file.1, machine.0, machine.1
        )
    })
}

fn layers_word(count: usize) -> String {
    if count == 1 {
        "1 layer".to_owned()
    } else {
        format!("{count} layers")
    }
}

/// Names, the first three and "and 2 more".
fn listed(names: &[String]) -> String {
    let shown = names
        .iter()
        .take(LISTED)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    match names.len().saturating_sub(LISTED) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}

/// The font lines of a report: one per family in `missing` up to three, then "and 2 more fonts
/// not found."; each family with the face used instead, `None` when kept as paths.
#[must_use]
pub fn font_lines(missing: &[(String, Option<String>)]) -> Vec<String> {
    let mut lines: Vec<String> = missing
        .iter()
        .take(LISTED)
        .map(|(family, used)| match used {
            Some(used) => font_used_line(family, used),
            None => font_kept_as_paths_line(family),
        })
        .collect();
    match missing.len().saturating_sub(LISTED) {
        0 => {}
        1 => lines.push("and 1 more font not found.".to_owned()),
        more => lines.push(format!("and {more} more fonts not found.")),
    }
    lines
}
