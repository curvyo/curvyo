//! The stitch font rows of a Git catalogue in the Online group (`specs/0160-embroidery`
//! criteria 175, 176, 179, `ux-notes.md` 28.1).

use curvyo_library_core::{Failure, FontCatalogueEntry, Licence};

use crate::library_online::{
    InstallAll, InstallItem, OnlineExtra, OnlineSourceView, OnlineView, kind_glyph,
};
use crate::library_online_text::{licence_line, size_text, size_words};
use crate::library_tree::{LibraryRow, RowKind, matched, plain_row, row_key};

/// What the maker's font library says of one catalogue font.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontInstall {
    /// Installed and equal to the index's files.
    Installed,
    /// Installed, and the index names other files; the installed font's licence when the update
    /// changes it (Frage 515 A, "Licence was X").
    Update {
        /// The licence the installed `.ttf` states, when the index now names another.
        licence_was: Option<String>,
    },
    /// The last Install (`update` false) or Update failed.
    Failed {
        /// Why.
        failure: Failure,
        /// Whether the font is installed and it was an Update.
        update: bool,
    },
    /// Installed from this source, and the index no longer lists it; the font's name.
    Gone(String),
}

/// The rows of the fonts of one Git source: those the index lists, then the installed ones it no
/// longer lists.
pub(crate) fn push_fonts(
    rows: &mut Vec<LibraryRow>,
    source: &OnlineSourceView<'_>,
    view: &OnlineView<'_>,
) {
    let Some(catalogue) = source.catalogue else {
        return;
    };
    for entry in catalogue.fonts.iter().filter(|e| kept(e, view.query)) {
        push_font(rows, source, view, entry);
    }
    let mut gone: Vec<(&String, &String)> = source
        .fonts
        .iter()
        .filter_map(|(path, state)| match state {
            FontInstall::Gone(name) => Some((path, name)),
            _ => None,
        })
        .collect();
    gone.sort();
    for (path, name) in gone {
        if view.query.trim().is_empty() || matched(name, view.query).is_some() {
            let label = format!("{name}, stitch font, installed, no longer in the catalogue");
            rows.push(row(
                source,
                path,
                name,
                "No longer in the catalogue",
                "installed",
                &label,
                None,
            ));
        }
    }
}

/// Install all of a source row: the fonts the search shows that are not installed, offered while
/// there are at least two (`specs/0160-embroidery` criterion 185).
pub(crate) fn install_all(source: &OnlineSourceView<'_>, query: &str) -> Option<InstallAll> {
    let catalogue = source.catalogue?;
    let todo: Vec<&FontCatalogueEntry> = catalogue
        .fonts
        .iter()
        .filter(|e| kept(e, query))
        .filter(|e| {
            matches!(
                source.fonts.get(&e.path),
                None | Some(FontInstall::Failed { update: false, .. })
            )
        })
        .collect();
    if todo.len() < 2 {
        return None;
    }
    let bytes: u64 = todo.iter().map(|e| e.ttf_size + e.stitch_size).sum();
    Some(InstallAll {
        count: todo.len(),
        size: size_text(bytes),
        label: format!("{} fonts, {}", todo.len(), size_words(bytes)),
        items: todo
            .iter()
            .map(|e| InstallItem {
                path: e.path.clone(),
                name: e.name.clone(),
            })
            .collect(),
    })
}

fn kept(entry: &FontCatalogueEntry, query: &str) -> bool {
    query.trim().is_empty()
        || matched(&entry.name, query).is_some()
        || entry.tags.iter().any(|t| matched(t, query).is_some())
}

fn row(
    source: &OnlineSourceView<'_>,
    path: &str,
    name: &str,
    line: &str,
    action: &str,
    label: &str,
    entry: Option<&FontCatalogueEntry>,
) -> LibraryRow {
    let segments: Vec<String> = path.split('/').map(str::to_owned).collect();
    let key = row_key(RowKind::Font, &source.key, &segments, None);
    let (licence, licence_url) = licence_line(entry.and_then(|e| e.licence.as_ref()));
    LibraryRow {
        line: line.to_owned(),
        path: segments,
        label: label.to_owned(),
        online: Some(OnlineExtra {
            glyph: kind_glyph(source.kind).to_owned(),
            author: entry.map(|e| e.author.clone()).unwrap_or_default(),
            licence,
            licence_url,
            size: entry
                .map(|e| size_text(e.ttf_size + e.stitch_size))
                .unwrap_or_default(),
            font_action: action.to_owned(),
            ..OnlineExtra::default()
        }),
        ..plain_row(key, RowKind::Font, 1, name, &source.key)
    }
}

fn push_font(
    rows: &mut Vec<LibraryRow>,
    source: &OnlineSourceView<'_>,
    view: &OnlineView<'_>,
    entry: &FontCatalogueEntry,
) {
    let state = source.fonts.get(&entry.path);
    let (licence, _) = licence_line(entry.licence.as_ref());
    let size = size_text(entry.ttf_size + entry.stitch_size);
    let mut parts = vec![licence.clone()];
    if !entry.author.is_empty() {
        parts.push(entry.author.clone());
    }
    parts.push(size);
    let (line, action, word) = match state {
        Some(FontInstall::Installed) => (parts.join(" · "), "installed", "installed"),
        Some(FontInstall::Update { licence_was }) => {
            if let Some(was) = licence_was {
                parts.push(format!("Licence was {was}"));
            }
            (parts.join(" · "), "update", "update available")
        }
        Some(FontInstall::Failed { failure, update }) => (
            failure_line(*failure),
            if *update { "update" } else { "install" },
            if *update {
                "update available"
            } else {
                "not installed"
            },
        ),
        _ => (parts.join(" · "), "install", "not installed"),
    };
    let by = if entry.author.is_empty() {
        String::new()
    } else {
        format!(" by {}", entry.author)
    };
    let label = format!(
        "{}, stitch font{by}, licence {licence}, {}, {word}",
        entry.name,
        size_words(entry.ttf_size + entry.stitch_size)
    );
    let mut built = row(
        source,
        &entry.path,
        &entry.name,
        &line,
        action,
        &label,
        Some(entry),
    );
    built.matched = matched(&entry.name, view.query);
    built.unreadable = matches!(state, Some(FontInstall::Failed { .. }));
    rows.push(built);
}

/// The licence an Update changes away from (Frage 515 A): the installed `.ttf`'s stated licence
/// `installed` when the index's licence `listed` names another (the converter writes the same
/// name into both, `specs/0160-embroidery` criterion 172); `None` when equal or not stated.
#[must_use]
pub fn licence_was(installed: Option<&str>, listed: Option<&Licence>) -> Option<String> {
    let installed = installed.map(str::trim).filter(|l| !l.is_empty())?;
    let (now, _) = licence_line(listed);
    (installed != now).then(|| installed.to_owned())
}

/// The second line of a row whose Install or Update failed (`ux-notes.md` 28.1).
#[must_use]
pub fn failure_line(failure: Failure) -> String {
    match failure {
        Failure::Mismatch => "Does not match its catalogue entry.".to_owned(),
        Failure::Offline => "Offline.".to_owned(),
        _ => "Could not be installed.".to_owned(),
    }
}
