//! The colour block's view of a session as JSON (`specs/0022-color-management`): the old and
//! current colour of both paints, the histories and the palettes in their groups.

use curvyo_document_core::{NodeId, ThreadLink};
use curvyo_ui_core::colour_swatch::Swatch;
use curvyo_ui_core::palette_record::{MAX_PALETTE_ENTRIES, PaletteEntry};
use curvyo_ui_core::palettes::PaletteRefusal;
use serde_json::{Value, json};

use super::Session;
use super::colour_memory::{ColourSide, Column, uniform};
use super::palette_sources::Origin;

/// The caption of the group of the maker's own palettes.
const MY_PALETTES: &str = "My palettes";
/// The caption of the group of the copies a project keeps.
const IN_PROJECT: &str = "In this project";

/// The thread of a paint over the selected objects: the link they all share (maker and code), or
/// `(None, true)` when some carry a link and the links differ or some have none (UX notes U30).
fn one_thread(links: &[Option<ThreadLink>]) -> (Option<ThreadLink>, bool) {
    let Some(first) = links.first() else {
        return (None, false);
    };
    if links.iter().all(Option::is_none) {
        return (None, false);
    }
    let same = first.as_ref().is_some_and(|f| {
        links.iter().all(|l| {
            l.as_ref()
                .is_some_and(|l| l.maker == f.maker && l.code == f.code)
        })
    });
    if same {
        (first.clone(), false)
    } else {
        (None, true)
    }
}

/// A link as the panel shows it: the thread, its name and the RGB it was applied with.
fn thread_json(link: &ThreadLink) -> Value {
    json!({
        "maker": link.maker,
        "code": link.code,
        "name": link.name,
        "rgb": format!("#{:02X}{:02X}{:02X}", link.rgb.r, link.rgb.g, link.rgb.b),
    })
}

fn entries_json(entries: &[PaletteEntry]) -> Vec<Value> {
    entries
        .iter()
        .map(|entry| {
            json!({
                "hex": entry.swatch.hex(),
                "name": entry.name,
                "maker": entry.maker,
                "code": entry.code,
            })
        })
        .collect()
}

impl Session {
    /// Why "Add current color" is inert for the colour `column` shows, empty when it acts.
    fn add_cause(&self, column: &Column) -> String {
        if let Some(extra) = self.viewed_extra() {
            return extra.cause();
        }
        let Some(active) = self.palettes.library.active_id() else {
            return PaletteRefusal::NoPalette.to_string();
        };
        let Some(swatch) = uniform(column) else {
            return "The selected colors differ".to_owned();
        };
        self.palettes
            .library
            .add_refusal(active, &PaletteEntry::plain(swatch))
            .map_or_else(String::new, |refusal| refusal.to_string())
    }

    /// Why Pick color into palette is inert, empty when it acts.
    fn pick_cause(&self) -> String {
        if let Some(extra) = self.viewed_extra() {
            return extra.cause();
        }
        let Some(active) = self.palettes.library.active_id() else {
            return PaletteRefusal::NoPalette.to_string();
        };
        let full = self
            .palettes
            .library
            .palette(active)
            .is_some_and(|p| p.entries.len() >= MAX_PALETTE_ENTRIES);
        if full {
            PaletteRefusal::Full.to_string()
        } else {
            String::new()
        }
    }

    /// The old and current colour of one paint.
    fn side_json(&self, side: ColourSide) -> Value {
        let current = self.colour_column(side);
        let old = &self.palettes.old[side.index()];
        let shown_old = uniform(old);
        let differs = current.iter().any(|(id, now, _)| {
            old.iter()
                .find(|(old_id, ..)| old_id == id)
                .is_some_and(|(_, was, _)| was != now)
        });
        let ids: Vec<NodeId> = current.iter().map(|(id, ..)| *id).collect();
        let (thread, threads_differ) = one_thread(&self.document.thread_links(&ids, side.paint()));
        let old_links: Vec<Option<ThreadLink>> = old
            .iter()
            .map(|(id, ..)| self.palettes.old_links[side.index()].get(id).cloned())
            .collect();
        let (old_thread, _) = one_thread(&old_links);
        json!({
            "thread": thread.map(|link| thread_json(&link)),
            "threadsDiffer": threads_differ,
            "oldThread": old_thread.map(|link| thread_json(&link)),
            "old": shown_old.map(Swatch::hex),
            "oldMixed": !old.is_empty() && shown_old.is_none(),
            "differs": differs,
            "current": uniform(&current).map(Swatch::hex),
            "currentMixed": !current.is_empty() && uniform(&current).is_none(),
            "addCause": self.add_cause(&current),
        })
    }

    /// The palettes in their groups: the maker's own, the copies of this project, then the
    /// extensions' (UX notes U30), each with its caption; and how many project copies were unreadable.
    fn palettes_json(&self) -> (Vec<Value>, usize) {
        let mut palettes: Vec<Value> = self
            .palettes
            .library
            .shown()
            .into_iter()
            .map(|palette| {
                json!({
                    "id": palette.id,
                    "name": palette.name,
                    "origin": "library",
                    "group": MY_PALETTES,
                    "entries": entries_json(&palette.entries),
                })
            })
            .collect();
        let (extras, unreadable) = self.extra_palettes();
        for project in [true, false] {
            for extra in extras
                .iter()
                .filter(|e| matches!(e.origin, Origin::Project) == project)
            {
                palettes.push(json!({
                    "id": extra.record.id,
                    "name": extra.record.name,
                    "origin": if project { "project" } else { "provided" },
                    "group": match extra.origin {
                        Origin::Project => IN_PROJECT.to_owned(),
                        Origin::Provided(_) => extra.cause(),
                    },
                    "cause": extra.cause(),
                    "entries": entries_json(&extra.record.entries),
                }));
            }
        }
        (palettes, unreadable)
    }

    /// The colour block's view for both paints, the history and the palettes, as JSON; takes the
    /// old colours first when the selection changed.
    pub fn colour_blocks_json(&mut self) -> String {
        self.refresh_colour_old();
        let (palettes, unreadable_copies) = self.palettes_json();
        let library = &self.palettes.library;
        let active = self
            .viewed_extra()
            .map(|extra| extra.record.id)
            .or_else(|| library.active_id().map(str::to_owned));
        json!({
            "stroke": self.side_json(ColourSide::Stroke),
            "fill": self.side_json(ColourSide::Fill),
            "history": self.palettes.history.entries().iter().map(|s| s.hex()).collect::<Vec<_>>(),
            "projectHistory": self.project_colour_history(),
            "palettes": palettes,
            "active": active,
            "unreadable": library.unreadable() + unreadable_copies,
            "atCap": library.at_cap(),
            "pickTarget": self.colour_pick_target().map_or_else(String::new, curvyo_ui_core::PaintTarget::name),
            "pickCause": self.pick_cause(),
        })
        .to_string()
    }
}
