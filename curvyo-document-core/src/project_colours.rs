//! The colours a project keeps for itself: its colour history
//! (`specs/0022-color-management` criteria 59 to 63, ADR pbzb decisions 1, 4 and 7).
//!
//! `colour_history` is one atomic register of the root map, a list of 0 to 24 strings `#RRGGBBAA`,
//! newest first. `project_palettes` is a map under the root, `<palette id> = store text`: the
//! copies of the palettes the project uses (criteria 68 to 72, ADR pbzb decision 2); the texts are
//! opaque here, at most 200 copies of at most 512 KiB are read or written, none is ever removed.
//!
//! Both are written in a commit of their own with the reserved label `project_colours` (no step,
//! no row), so undo, redo and the timeline never see them, and the restore engine skips them
//! (`PROJECT_COLOUR_KEYS`). They are written at save time, not per colour step (ADR pbzb amendment
//! of 2026-12-09): the session keeps what was recorded since the last write and merges it into the
//! registers as they stand then, so another member's saved entries are never overwritten from
//! memory. A project of an older version has neither and reads as empty.

use std::collections::BTreeMap;

use loro::{Container, LoroMap, LoroValue, ValueOrContainer};

use crate::document::{Document, ROOT_MAP};
use crate::history::LABEL_PROJECT_COLOURS;

/// The most entries of the project history (criterion 60).
pub const MAX_PROJECT_HISTORY: usize = 24;
/// The most palette copies a project holds (ADR pbzb decision 2).
pub const MAX_PROJECT_PALETTE_COPIES: usize = 200;
/// The most bytes of one palette copy (ADR pbzb decision 2).
pub const MAX_PALETTE_COPY_BYTES: usize = 512 * 1024;
/// The root register holding the history.
pub(crate) const KEY_COLOUR_HISTORY: &str = "colour_history";
/// The root map holding the copies of the used palettes (ADR pbzb decision 2).
pub(crate) const KEY_PROJECT_PALETTES: &str = "project_palettes";
/// The root keys no undo, redo or go to version touches (ADR pbzb decision 4).
pub(crate) const PROJECT_COLOUR_KEYS: [&str; 2] = [KEY_COLOUR_HISTORY, KEY_PROJECT_PALETTES];

/// Whether `text` is `#` and 8 hex digits.
fn is_swatch(text: &str) -> bool {
    text.len() == 9 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

impl Document {
    /// The project's colour history, newest first: entries that are not 8-digit hex and repeats
    /// (the first is kept) are dropped, the list is cut at 24; nothing is rewritten on read.
    #[must_use]
    pub fn project_colour_history(&self) -> Vec<String> {
        let root = self.loro().get_map(ROOT_MAP);
        let Some(ValueOrContainer::Value(LoroValue::List(list))) = root.get(KEY_COLOUR_HISTORY)
        else {
            return Vec::new();
        };
        let mut entries: Vec<String> = Vec::new();
        for value in list.iter() {
            if let LoroValue::String(text) = value {
                let upper = text.to_ascii_uppercase();
                if is_swatch(&upper) && !entries.contains(&upper) {
                    entries.push(upper);
                }
            }
        }
        entries.truncate(MAX_PROJECT_HISTORY);
        entries
    }

    /// Writes `entries` as the project's colour history: the entries are read as
    /// [`Document::project_colour_history`] reads them (valid hex, no repeats, at most 24). Nothing
    /// is written when the stored list already is that. Written in a commit of its own with the
    /// reserved label `project_colours`: no undo step, no row of the history list, so undo, redo and
    /// go to version never see it. The session keeps the list while the project is open and writes it
    /// before a save (ADR pbzb decision 3 for the copies, the same for the history).
    /// `true` when the register changed.
    pub fn set_project_colour_history(&self, entries: &[String]) -> bool {
        let mut list: Vec<String> = Vec::new();
        for entry in entries {
            let upper = entry.to_ascii_uppercase();
            if is_swatch(&upper) && !list.contains(&upper) {
                list.push(upper);
            }
        }
        list.truncate(MAX_PROJECT_HISTORY);
        if list == self.project_colour_history() {
            return false;
        }
        // A build that stops below this version cannot read the register: raise the version first.
        self.ensure_current_format();
        let value: Vec<LoroValue> = list
            .into_iter()
            .map(|e| LoroValue::String(e.into()))
            .collect();
        self.commit_reserved(LABEL_PROJECT_COLOURS, |document| {
            let root = document.loro().get_map(ROOT_MAP);
            // invariant: the root map is attached and the value is plain, so this never fails.
            let _ = root.insert(KEY_COLOUR_HISTORY, LoroValue::List(value.into()));
        });
        true
    }

    /// The project's palette copies as `(id, store text)`, in id order: texts over
    /// [`MAX_PALETTE_COPY_BYTES`] and entries beyond the 200th are not read (they stay in the
    /// file as they are); the texts are opaque here, the caller reads them with the store reader.
    #[must_use]
    pub fn project_palette_copies(&self) -> Vec<(String, String)> {
        let Some(map) = self.palette_copy_map() else {
            return Vec::new();
        };
        let mut copies: BTreeMap<String, String> = BTreeMap::new();
        for (id, value) in map.get_value().into_map().iter().flat_map(|m| m.iter()) {
            if let LoroValue::String(text) = value
                && text.len() <= MAX_PALETTE_COPY_BYTES
            {
                copies.insert(id.clone(), text.to_string());
            }
        }
        copies
            .into_iter()
            .take(MAX_PROJECT_PALETTE_COPIES)
            .collect()
    }

    fn palette_copy_map(&self) -> Option<LoroMap> {
        let root = self.loro().get_map(ROOT_MAP);
        match root.get(KEY_PROJECT_PALETTES) {
            Some(ValueOrContainer::Container(Container::Map(map))) => Some(map),
            _ => None,
        }
    }

    /// Writes the copies in `wanted` whose text differs from the stored one, in one commit with the
    /// reserved label `project_colours` (no undo step, no row). A text over
    /// [`MAX_PALETTE_COPY_BYTES`] is not written, and a new id is not written when the project
    /// holds [`MAX_PROJECT_PALETTE_COPIES`] already; nothing is ever removed (ADR pbzb decision 3).
    /// `true` when the register changed.
    pub fn set_project_palette_copies(&self, wanted: &BTreeMap<String, String>) -> bool {
        let held: BTreeMap<String, String> = self.project_palette_copies().into_iter().collect();
        let mut count = held.len();
        let mut changes: Vec<(&String, &String)> = Vec::new();
        for (id, text) in wanted {
            if text.len() > MAX_PALETTE_COPY_BYTES || held.get(id) == Some(text) {
                continue;
            }
            if !held.contains_key(id) {
                if count >= MAX_PROJECT_PALETTE_COPIES {
                    continue;
                }
                count += 1;
            }
            changes.push((id, text));
        }
        if changes.is_empty() {
            return false;
        }
        self.ensure_current_format();
        self.commit_reserved(LABEL_PROJECT_COLOURS, |document| {
            let root = document.loro().get_map(ROOT_MAP);
            // invariant: the root map is attached and every value is plain, so these never fail.
            let map = match document.palette_copy_map() {
                Some(map) => map,
                None => match root.insert_container(KEY_PROJECT_PALETTES, LoroMap::new()) {
                    Ok(map) => map,
                    Err(_) => return,
                },
            };
            for (id, text) in changes {
                let _ = map.insert(id, text.as_str());
            }
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_history_is_written_normalised_and_only_when_it_changes() {
        let d = Document::new(1);
        assert_eq!(d.project_colour_history(), Vec::<String>::new());
        let many: Vec<String> = (0..30u8).map(|n| format!("#{n:02X}0000ff")).collect();
        assert!(d.set_project_colour_history(&many));
        let history = d.project_colour_history();
        assert_eq!(history.len(), 24);
        assert_eq!(history[0], "#000000FF");
        assert!(
            !d.set_project_colour_history(&many),
            "the same list changes nothing"
        );
        let messy = [
            "#112233FF".to_owned(),
            "nope".to_owned(),
            "#112233ff".to_owned(),
        ];
        assert!(d.set_project_colour_history(&messy));
        assert_eq!(d.project_colour_history(), ["#112233FF"]);
    }

    #[test]
    fn copies_are_written_only_when_they_change_and_never_removed() {
        let d = Document::new(1);
        assert_eq!(d.project_palette_copies(), Vec::<(String, String)>::new());
        let mut wanted = BTreeMap::new();
        wanted.insert("b".to_owned(), "text b".to_owned());
        wanted.insert("a".to_owned(), "text a".to_owned());
        assert!(d.set_project_palette_copies(&wanted));
        assert_eq!(
            d.project_palette_copies(),
            [
                ("a".to_owned(), "text a".to_owned()),
                ("b".to_owned(), "text b".to_owned())
            ]
        );
        assert!(!d.set_project_palette_copies(&wanted), "nothing changed");
        wanted.remove("b");
        wanted.insert("a".to_owned(), "newer a".to_owned());
        assert!(d.set_project_palette_copies(&wanted));
        assert_eq!(d.project_palette_copies()[1].1, "text b", "never removed");
        assert_eq!(d.project_palette_copies()[0].1, "newer a");
    }

    #[test]
    fn the_copy_limits_hold() {
        let d = Document::new(1);
        let mut wanted = BTreeMap::new();
        for n in 0..210 {
            wanted.insert(format!("id{n:03}"), "t".to_owned());
        }
        wanted.insert("big".to_owned(), "x".repeat(MAX_PALETTE_COPY_BYTES + 1));
        assert!(d.set_project_palette_copies(&wanted));
        let held = d.project_palette_copies();
        assert_eq!(held.len(), MAX_PROJECT_PALETTE_COPIES);
        assert!(held.iter().all(|(id, _)| id != "big"));
    }

    #[test]
    fn a_damaged_register_reads_what_is_valid() {
        let d = Document::new(1);
        let list = vec![
            LoroValue::String("#112233FF".into()),
            LoroValue::String("nope".into()),
            LoroValue::I64(3),
            LoroValue::String("#112233ff".into()),
            LoroValue::String("#AABBCCDD".into()),
        ];
        d.loro()
            .get_map(ROOT_MAP)
            .insert(KEY_COLOUR_HISTORY, LoroValue::List(list.into()))
            .unwrap();
        assert_eq!(d.project_colour_history(), ["#112233FF", "#AABBCCDD"]);
    }
}

#[cfg(test)]
mod goldens {
    //! `CURVYO_WRITE_FIXTURES=1` rewrites the two goldens of `tests/fixtures/`: a project with a
    //! damaged history entry and a damaged palette copy (ADR pbzb), and one with a stale and a
    //! damaged thread link (ADR 92ty). `tests/colour_goldens_0022.rs` reads them back.

    use super::*;
    use crate::path_model::Color;
    use crate::primitive_model::RectBounds;
    use crate::units::{Length, Point};

    const GOOD_COPY: &str = "GIMP Palette\nName: Good\nColumns: 10\n# curvyo: palette format_version=2 id=6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f created=1 modified=2\n#\n 17  34  51\t112233\n";

    fn fixture(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    #[test]
    fn write_the_damaged_project_golden() {
        if std::env::var_os("CURVYO_WRITE_FIXTURES").is_none() {
            return;
        }
        let d = Document::new(1);
        d.ensure_current_format();
        let root = d.loro().get_map(ROOT_MAP);
        let list = vec![
            LoroValue::String("#112233FF".into()),
            LoroValue::String("nope".into()),
            LoroValue::I64(3),
            LoroValue::String("#112233ff".into()),
            LoroValue::String("#AABBCCDD".into()),
        ];
        root.insert(KEY_COLOUR_HISTORY, LoroValue::List(list.into()))
            .unwrap();
        let copies = root
            .insert_container(KEY_PROJECT_PALETTES, LoroMap::new())
            .unwrap();
        copies
            .insert("6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f", GOOD_COPY)
            .unwrap();
        copies
            .insert("0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c", "garbage")
            .unwrap();
        d.loro().commit();
        std::fs::write(
            fixture("project_damaged_v110.curvyo"),
            crate::pack(&d, "0.1.0").unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn write_the_stale_and_damaged_link_golden() {
        if std::env::var_os("CURVYO_WRITE_FIXTURES").is_none() {
            return;
        }
        let d = Document::new(1);
        d.ensure_current_format();
        let link = |rgb: Color| crate::ThreadLink {
            maker: "Acme".into(),
            code: "1147".into(),
            name: Some("Red".into()),
            palette: "test.charts/threads".into(),
            rgb,
        };
        // A style edit after each square keeps the step labels apart (`0020` criterion 36).
        let square = |x: f64| {
            let id = d.create_rect(RectBounds {
                origin: Point::new(x, 0.0),
                width: Length::from_mm(10.0),
                height: Length::from_mm(10.0),
            });
            d.edit_style(
                &[id],
                &crate::StyleEdit::StrokeColor(Color {
                    r: 200,
                    g: 10,
                    b: 20,
                }),
            )
            .unwrap();
            id
        };
        let red = Color {
            r: 200,
            g: 10,
            b: 20,
        };
        let (good, stale, damaged) = (square(0.0), square(20.0), square(40.0));
        d.edit_style(&[good, stale, damaged], &crate::StyleEdit::StrokeColor(red))
            .unwrap();
        let meta = |id| d.style_meta_of(id).unwrap();
        meta(good)
            .insert("stroke_thread", link(red).to_value())
            .unwrap();
        // Stale: the link names a colour the stroke no longer has.
        meta(stale)
            .insert("stroke_thread", link(Color { r: 1, g: 2, b: 3 }).to_value())
            .unwrap();
        meta(damaged)
            .insert("stroke_thread", LoroValue::I64(7))
            .unwrap();
        d.loro().commit();
        std::fs::write(
            fixture("thread_link_edge_v110.curvyo"),
            crate::pack(&d, "0.1.0").unwrap(),
        )
        .unwrap();
    }
}
