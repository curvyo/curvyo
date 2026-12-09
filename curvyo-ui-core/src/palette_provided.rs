//! The palettes the enabled extensions provide, as palette records (`specs/0022-color-management`
//! criteria 73 to 76, ADR r5pn decisions 3 and 4).

use curvyo_document_core::Color;
use curvyo_extension_core::{Extension, ProvidedPalette};

use crate::colour_swatch::Swatch;
use crate::extensions::{ExtensionSettings, extensions};
use crate::palette_record::{PaletteEntry, PaletteRecord};
use crate::palette_store::{MAX_COPY_ENTRIES, read_copy, write_store};

/// One provided palette, ready for the chooser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvidedList {
    /// The palette as a record: the full id `<extension id>/<palette id>`, `created` and
    /// `modified` 0, every entry carrying the palette's maker.
    pub record: PaletteRecord,
    /// The extension's name, for "Provided by `<name>`" (criterion 73).
    pub extension_name: &'static str,
}

/// The record of `palette` of the extension `extension_id`, or `None` when the data breaks the
/// rules of ADR r5pn decision 3 (1 to 1024 entries, names and codes in range, no two entries
/// equal in RGBA, maker and code): the text it writes must read back as the same record.
#[must_use]
pub fn provided_record(extension_id: &str, palette: &ProvidedPalette) -> Option<PaletteRecord> {
    let id = format!("{extension_id}/{}", palette.id);
    if palette.id.is_empty()
        || id.chars().any(|c| c.is_whitespace() || c.is_control())
        || palette.entries.is_empty()
        || palette.entries.len() > MAX_COPY_ENTRIES
    {
        return None;
    }
    let entries: Vec<PaletteEntry> = palette
        .entries
        .iter()
        .map(|entry| {
            let [r, g, b, alpha] = entry.rgba;
            PaletteEntry {
                swatch: Swatch {
                    color: Color { r, g, b },
                    alpha,
                },
                name: entry.name.map(str::to_owned),
                maker: palette.maker.map(str::to_owned),
                code: entry.code.map(str::to_owned),
            }
        })
        .collect();
    let record = PaletteRecord {
        id,
        created: 0,
        modified: 0,
        name: palette.name.to_owned(),
        entries,
    };
    let read = read_copy(&record.id, &write_store(&record)).ok()?;
    let distinct = record
        .entries
        .iter()
        .enumerate()
        .all(|(n, a)| record.entries[..n].iter().all(|b| !a.same_as(b)));
    (read == record && distinct).then_some(record)
}

/// The provided palettes of the extensions in `list` that `settings` leaves enabled, in list
/// order; a palette that breaks the rules is left out (a test over every compiled-in extension
/// makes that a CI failure, never a start problem).
#[must_use]
pub fn provided_from(list: &[&dyn Extension], settings: &ExtensionSettings) -> Vec<ProvidedList> {
    let mut out = Vec::new();
    for extension in list {
        let manifest = extension.manifest();
        if !settings.is_enabled(manifest.id) {
            continue;
        }
        for palette in extension.palettes() {
            if let Some(record) = provided_record(manifest.id, palette) {
                out.push(ProvidedList {
                    record,
                    extension_name: manifest.name,
                });
            }
        }
    }
    out
}

/// The provided palettes of the compiled-in extensions `settings` leaves enabled.
#[must_use]
pub fn provided_palettes(settings: &ExtensionSettings) -> Vec<ProvidedList> {
    provided_from(&extensions(), settings)
}

/// Every provided palette of the compiled-in extensions that breaks the rules, as its full id.
#[must_use]
pub fn broken_provided_palettes() -> Vec<String> {
    let mut broken = Vec::new();
    for extension in extensions() {
        let id = extension.manifest().id;
        for palette in extension.palettes() {
            if provided_record(id, palette).is_none() {
                broken.push(format!("{id}/{}", palette.id));
            }
        }
    }
    broken
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_extension_core::{Manifest, ProvidedEntry};

    const fn entry(rgba: [u8; 4], code: Option<&'static str>) -> ProvidedEntry {
        ProvidedEntry {
            rgba,
            name: None,
            code,
        }
    }

    static TWO: [ProvidedEntry; 2] = [
        ProvidedEntry {
            rgba: [200, 10, 20, 255],
            name: Some("Red"),
            code: Some("1147"),
        },
        entry([10, 20, 30, 255], Some("1005")),
    ];
    static SAME: [ProvidedEntry; 2] = [
        entry([1, 2, 3, 255], Some("1")),
        entry([1, 2, 3, 255], Some("1")),
    ];
    static CHARTS: [ProvidedPalette; 3] = [
        ProvidedPalette {
            id: "chart",
            name: "Test chart",
            maker: Some("Acme"),
            entries: &TWO,
        },
        ProvidedPalette {
            id: "twice",
            name: "Twice",
            maker: None,
            entries: &SAME,
        },
        ProvidedPalette {
            id: "empty",
            name: "Empty",
            maker: None,
            entries: &[],
        },
    ];

    /// The test extension that provides palettes (criterion 76).
    struct Charts;
    impl Extension for Charts {
        fn manifest(&self) -> Manifest {
            Manifest {
                id: "test.charts",
                name: "Charts",
                version: "0",
                licence: "MIT",
                contributions: Vec::new(),
            }
        }
        fn palettes(&self) -> &'static [ProvidedPalette] {
            &CHARTS
        }
    }

    #[test]
    fn a_test_extension_provides_its_palette_and_a_bad_chart_is_left_out() {
        let list = provided_from(&[&Charts], &ExtensionSettings::default());
        assert_eq!(list.len(), 1, "a duplicate and an empty chart are left out");
        let chart = &list[0];
        assert_eq!(chart.extension_name, "Charts");
        assert_eq!(chart.record.id, "test.charts/chart");
        assert_eq!(chart.record.entries[0].maker.as_deref(), Some("Acme"));
        assert_eq!(chart.record.entries[0].code.as_deref(), Some("1147"));
        assert_eq!(chart.record.entries[1].swatch.hex(), "#0A141EFF");
    }

    #[test]
    fn a_disabled_extension_provides_nothing() {
        let mut settings = ExtensionSettings::default();
        settings.set_enabled("test.charts", false);
        assert_eq!(provided_from(&[&Charts], &settings).len(), 0);
    }

    #[test]
    fn the_compiled_in_extensions_provide_only_palettes_that_follow_the_rules() {
        assert_eq!(broken_provided_palettes(), Vec::<String>::new());
        assert_eq!(
            provided_palettes(&ExtensionSettings::default()).len(),
            0,
            "no maker's chart ships until its licence is checked (Frage f6mp A)"
        );
    }
}
