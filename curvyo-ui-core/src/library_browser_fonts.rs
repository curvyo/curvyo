//! The fonts of a stitch font catalogue as browser tiles (`specs/0160-embroidery` criteria 175 to
//! 177, 179, `ux-notes.md` 28.2 and 28.3): the items, and the words of their states.

use curvyo_library_core::SourceKind;

use crate::library_browser::{BrowseItem, BrowseList, FontFacts, ItemKind};
use crate::library_browser_items::item;
use crate::library_online::{FontInstall, OnlineSourceView};
use crate::library_online_text::{licence_line, size_text};

/// The state word of a font item as the maker reads it in the accessible name.
pub(crate) fn install_word(install: &str) -> &'static str {
    match install {
        "installed" => "installed",
        "update" => "update available",
        "gone" => "no longer in the catalogue",
        _ => "not installed",
    }
}

/// The detail bar's line 4: "450 KB · 92 glyphs · Not installed".
pub(crate) fn facts(item: &BrowseItem) -> Vec<String> {
    let mut facts = Vec::new();
    if !item.size.is_empty() {
        facts.push(item.size.clone());
    }
    if item.glyphs > 0 {
        facts.push(format!("{} glyphs", item.glyphs));
    }
    facts.push(
        match item.install.as_str() {
            "installed" => "Installed",
            "update" => "Update available",
            "gone" => "No longer in the catalogue",
            _ => "Not installed",
        }
        .to_owned(),
    );
    facts
}

/// The detail bar's buttons: Install or Update when it applies, then Show stitches (a font that
/// the index no longer lists has neither).
pub(crate) fn actions(item: &BrowseItem) -> Vec<&'static str> {
    match item.install.as_str() {
        "gone" => Vec::new(),
        "installed" => vec!["show_stitches"],
        "update" => vec!["update", "show_stitches"],
        _ => vec!["install", "show_stitches"],
    }
}

/// The fonts of `view`'s index, then the installed ones it no longer lists, as items of source
/// `at`.
pub(crate) fn push_fonts(list: &mut BrowseList, view: &OnlineSourceView<'_>, at: usize) {
    if view.kind != SourceKind::Git {
        return;
    }
    let Some(catalogue) = view.catalogue else {
        return;
    };
    for entry in &catalogue.fonts {
        let install = match view.fonts.get(&entry.path) {
            Some(FontInstall::Installed) => "installed",
            Some(FontInstall::Update { .. } | FontInstall::Failed { update: true, .. }) => "update",
            _ => "install",
        };
        list.items.push(BrowseItem {
            tags: entry.tags.clone(),
            path: entry.path.split('/').map(str::to_owned).collect(),
            size: size_text(entry.ttf_size + entry.stitch_size),
            picture: true,
            licence: entry.licence.clone(),
            author: entry.author.clone(),
            install: install.to_owned(),
            glyphs: entry.glyphs,
            font_facts: FontFacts {
                font_licence: entry
                    .underlying_licence
                    .as_ref()
                    .map(|l| licence_line(Some(l)).0)
                    .unwrap_or_default(),
                credit: entry.credit.clone().unwrap_or_default(),
                sizes: format!("{} to {} %", entry.scale_percent[0], entry.scale_percent[1]),
                files: format!(
                    "{} and {}",
                    size_text(entry.ttf_size),
                    size_text(entry.stitch_size)
                ),
            },
            ..item(ItemKind::Font, &entry.name, at)
        });
    }
    let mut gone: Vec<(&String, &String)> = view
        .fonts
        .iter()
        .filter_map(|(path, state)| match state {
            FontInstall::Gone(name) => Some((path, name)),
            _ => None,
        })
        .collect();
    gone.sort();
    for (path, name) in gone {
        list.items.push(BrowseItem {
            path: path.split('/').map(str::to_owned).collect(),
            install: "gone".to_owned(),
            ..item(ItemKind::Font, name, at)
        });
    }
}

#[cfg(test)]
#[path = "library_browser_fonts_tests.rs"]
mod tests;
