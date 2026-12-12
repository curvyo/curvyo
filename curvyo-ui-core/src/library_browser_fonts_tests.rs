//! The fonts of a stitch font catalogue in the library browser (`specs/0160-embroidery`
//! criteria 175 to 177, 179, `ux-notes.md` 28.2 and 28.3), against the converter's fixture index.

use std::collections::{HashMap, HashSet};

use curvyo_library_core::{Catalogue, SourceKind};

use crate::library_browser::{BrowseList, BrowseState, Browser, CardKind, ItemKind};
use crate::library_browser_cards::READY_STITCH_GROUP;
use crate::library_browser_items::browse_list;
use crate::library_online::{FontInstall, OnlineSourceView, OnlineView};

const PATH: &str = "fonts/curvyo_stitch_test";

fn catalogue() -> Catalogue {
    let bytes = std::fs::read(format!(
        "{}/../curvyo-stitchfonts-ctl/tests/fixtures/catalogue/expected/curvyo-catalogue.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let mut catalogue = Catalogue::parse(&bytes).unwrap();
    catalogue.fonts[0].tags = vec!["Script".to_owned()];
    catalogue
}

fn list_with(fonts: &HashMap<String, FontInstall>, offered: bool) -> BrowseList {
    let catalogue = catalogue();
    let (icons, failures) = (HashMap::new(), HashMap::new());
    let (templates, refused) = (HashMap::new(), HashMap::new());
    let view = OnlineSourceView {
        key: "online:https://example.org/fonts/".into(),
        name: "Curvyo stitch fonts",
        address: "https://example.org/fonts/",
        kind: SourceKind::Git,
        token: false,
        failure: None,
        catalogue: Some(&catalogue),
        sets: None,
        set_icons: &icons,
        set_failures: &failures,
        search: None,
        templates: &templates,
        refused: &refused,
        fonts,
    };
    let expanded = HashSet::new();
    browse_list(
        None,
        &OnlineView {
            sources: vec![view],
            ready_offered: false,
            stitch_fonts_offered: offered,
            expanded: &expanded,
            query: "",
        },
    )
}

/// Criterion 175: a font is a tile of its source, with its tags as Category, and its words are
/// the template tile's: licence chip first, source word, tooltip, accessible name.
#[test]
fn c175_a_font_is_a_tile_with_its_words() {
    let mut browser = Browser::new(list_with(&HashMap::new(), false));
    let answer = browser.query(&BrowseState::default());
    let tile = browser.tile(answer.order[0]).unwrap();
    assert_eq!(tile.kind, ItemKind::Font);
    assert_eq!(tile.meta, "Curvyo stitch fonts");
    assert_eq!(tile.install, "install");
    assert_eq!(tile.path.join("/"), PATH);
    assert!(
        tile.tooltip
            .starts_with(&format!("{}\nCurvyo stitch fonts · ", tile.name))
    );
    assert!(tile.label.ends_with(", not installed"), "{}", tile.label);
    assert_eq!(tile.actions, ["install", "show_stitches"]);
    assert!(tile.facts.ends_with("Not installed"), "{}", tile.facts);
    assert!(tile.picture, "the specimen is there to load");
    assert!(
        answer.categories.iter().any(|c| c.label == "Script"),
        "the tags are the Category"
    );
}

/// Criterion 176 and 179: Installed has no button but Show stitches, Update offers Update, and a
/// font the index no longer lists keeps a tile with "No longer in the catalogue".
#[test]
fn c176_c179_the_states_change_the_buttons_and_the_chip() {
    let mut states = HashMap::new();
    states.insert(PATH.to_owned(), FontInstall::Installed);
    states.insert(
        "fonts/old_one".to_owned(),
        FontInstall::Gone("Old One".into()),
    );
    let mut browser = Browser::new(list_with(&states, false));
    let answer = browser.query(&BrowseState::default());
    let words: Vec<_> = answer
        .order
        .iter()
        .map(|i| browser.tile(*i).unwrap())
        .collect();
    let installed = words.iter().find(|w| w.path.join("/") == PATH).unwrap();
    assert_eq!(installed.install, "installed");
    assert_eq!(installed.actions, ["show_stitches"]);
    assert!(installed.facts.ends_with("Installed"));
    let gone = words.iter().find(|w| w.name == "Old One").unwrap();
    assert_eq!(gone.install, "gone");
    assert_eq!(gone.actions, Vec::<&str>::new());
    assert!(gone.facts.contains("No longer in the catalogue"));
    assert!(!gone.picture);
    states.insert(PATH.to_owned(), FontInstall::Update { licence_was: None });
    let mut browser = Browser::new(list_with(&states, false));
    let answer = browser.query(&BrowseState::default());
    let update = browser
        .tile(
            *answer
                .order
                .iter()
                .find(|i| browser.tile(**i).unwrap().path.join("/") == PATH)
                .unwrap(),
        )
        .unwrap();
    assert_eq!(update.actions, ["update", "show_stitches"]);
    assert!(update.facts.ends_with("Update available"));
}

/// Criterion 175: the Sets view has the catalogue's card with its font count and, while the
/// stitch font entry is not added, a ready card that says "Not added".
#[test]
fn c175_the_sets_view_has_a_card_for_the_font_catalogue_and_a_ready_card() {
    let mut browser = Browser::new(list_with(&HashMap::new(), true));
    let list = browser.list();
    let ready = list
        .cards
        .iter()
        .position(|c| c.kind == CardKind::Ready)
        .unwrap();
    let ready = browser.card(u32::try_from(ready).unwrap()).unwrap();
    assert_eq!(
        (ready.name.as_str(), ready.line.as_str()),
        ("Curvyo stitch fonts", "Not added")
    );
    assert!(
        browser
            .list()
            .groups
            .iter()
            .any(|g| g.key == READY_STITCH_GROUP)
    );
    let catalogue = browser
        .list()
        .cards
        .iter()
        .position(|c| c.kind == CardKind::Catalogue)
        .unwrap();
    let words = browser.card(u32::try_from(catalogue).unwrap()).unwrap();
    assert_eq!(words.line, "1 font");
    let _ = browser.query(&BrowseState::default());
}

/// The Frage 515 rows of a font's place (UX notes 28.4): the credit, the size range and the files
/// kept come from the index entry; rows the entry has no value for stay empty.
#[test]
fn f515_the_place_rows_come_from_the_index_entry() {
    let entry = catalogue().fonts[0].clone();
    let mut browser = Browser::new(list_with(&HashMap::new(), false));
    let answer = browser.query(&BrowseState::default());
    let tile = browser.tile(answer.order[0]).unwrap();
    assert_eq!(tile.glyphs, entry.glyphs);
    assert_eq!(
        tile.font_facts.sizes,
        format!("{} to {} %", entry.scale_percent[0], entry.scale_percent[1])
    );
    assert_eq!(tile.font_facts.credit, entry.credit.unwrap_or_default());
    assert!(
        tile.font_facts.files.contains(" and "),
        "{}",
        tile.font_facts.files
    );
}
