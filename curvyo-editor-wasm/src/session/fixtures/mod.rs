//! The laser fixtures of the active laser or CNC page as session state (`specs/0102-laser-fixtures`,
//! ADR 0049, feature `adrs.md` §6; on CNC pages by the customer revision of 2026-11-28): the one
//! feature-owned field the session holds for fixtures.
//! Other session modules reach it only through the methods of this module and its children.

mod apply;
mod chips;
mod commands;
mod drag;
mod draw;
mod edit;
mod entry;
mod entry_fields;
mod feedback;
mod fit;
mod grid_handles;
mod handles;
mod hit;
mod into_slot;
mod into_slot_cue;
mod into_slot_drag;
mod into_slot_ghost;
mod into_slot_place;
mod into_slot_put;
mod jobs;
mod keys;
mod labels;
mod lock;
#[cfg(test)]
mod padding_tests;
mod params;
mod placed;
mod placement;
mod profile_sets;
mod read_cache;
mod reference_point;
mod row_lines;
mod sets;
mod shape;
mod slots;
mod snap;
mod tape_box;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_canvas;
#[cfg(test)]
mod tests_fit;
#[cfg(test)]
mod tests_handles;
#[cfg(test)]
pub(in crate::session) mod tests_into_slot;
#[cfg(test)]
mod tests_into_slot_place;
#[cfg(test)]
mod tests_pins;
#[cfg(test)]
mod tests_profile;
#[cfg(test)]
mod tests_reference_point;
#[cfg(test)]
mod tests_refusal;
#[cfg(test)]
mod tests_select;
#[cfg(test)]
mod tests_sets;
mod view_json;

use curvyo_document_core::NodeId;
use curvyo_laser_core::FixtureKind;

pub use apply::ApplyCandidate;
pub use fit::FitCue;
pub use into_slot::UnitBox;
pub use into_slot_cue::{HolderTargets, SlotTargetRow, SlotTargetsView};
pub use into_slot_drag::SlotDropCue;
pub use into_slot_put::{SlotDrop, SlotSource};
pub(in crate::session) use jobs::FixtureRun;
pub use jobs::{
    AddTarget, FixtureJobsView, JobGroupView, JobKindView, JobRowView, PartRowView, PartsView,
};
pub use labels::FixtureLabel;
pub use view_json::{
    FixtureKindView, FixtureRow, FixturesView, GridValues, RoleToggle, RoundValues, SetView,
    SlotRow, TapesView,
};

use super::Session;
use placed::PageFixtures;
use profile_sets::SetsHome;

/// What a selection of a fixture holds: the fixture, and the slot pressed in its row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Selected {
    fixture: NodeId,
    slot: Option<NodeId>,
}

/// What the session keeps for fixtures. View state only; nothing here is saved.
#[derive(Debug, Default)]
pub(in crate::session) struct FixtureState {
    /// The selected fixture: never part of an object selection (criterion 8).
    selected: Option<Selected>,
    /// The fixture a Delete on the canvas armed (UX notes D17); a second Delete removes it.
    armed: Option<NodeId>,
    /// A move, turn, resize or knob drag of the selected fixture in flight.
    drag: Option<drag::FixtureDrag>,
    /// The handle the last press on a fixture took: a double-click opens its chip.
    last_press_handle: Option<(NodeId, handles::FixtureHandle)>,
    /// The open chip of the selected fixture (`adrs.md` §6a.4).
    entry: Option<entry::FixtureEntry>,
    /// The fit targets and the current fit of a moved item (criteria 25, 26).
    fit: fit::FitState,
    /// The targets and the cue of a library drag (`specs/0154` criterion 1).
    slot_drop: Option<into_slot_drag::SlotDropState>,
    /// The laser page whose slot the release of a library drag aims at, while it is not the
    /// active page; taken by the put that follows (`specs/rdah-page-drop-keeps-active`).
    landing_page: Option<String>,
    /// The filled target slots for the document and page they were computed for (UX notes V16).
    filled_cache: into_slot::FilledCache,
    /// The grid's layout for the parameters it was built from (criterion 35 d).
    grid_cache: draw::GridCache,
    /// The page lists of the last frame for the inputs they were built from.
    lists_cache: draw::ListsCache,
    /// The fixtures read from the document, until a fixture, a set or the page choice changes.
    read_cache: read_cache::ReadCache,
    /// The last notice of a fixture command, until the host takes it.
    notice: Option<String>,
    /// A coarse pointer: the hit tolerance is 12 px instead of 4 (UX notes D12).
    coarse: bool,
    /// The fixture job whose Parts list is open (`specs/0103` criterion 8, ADR 0052).
    job: Option<NodeId>,
    /// The unfolded machine sets (`specs/0113` criterion 7).
    sets: sets::SetFolds,
    /// Armed placement of a job fixture and the Apply preview (`specs/0113` finding 1).
    placement: placement::Placement,
    /// The profile ids new sets, set fixtures and their jobs get (ADR 0060 §1).
    ids: profile_sets::RecordIds,
}

/// The set add bar for the unit tests written against the `0102` per-kind add buttons
/// (superseded by `0113` criterion 7): a fixture of `kind` into the first set, "Set 1" made when
/// the page has none.
#[cfg(test)]
pub(in crate::session) fn add_fixture(s: &mut Session, kind: &str) -> Option<NodeId> {
    editable_sets(s);
    let set = match s.active_fixtures()?.sets.first() {
        Some(set) => set.id,
        None => s.add_fixture_set()?,
    };
    s.add_set_fixture(set, kind)
}

/// Makes the active laser page's sets editable for a unit test: a page on Generic laser is saved
/// as a profile first (`0113` criterion 3: sets live in a machine profile).
#[cfg(test)]
pub(in crate::session) fn editable_sets(s: &mut Session) {
    if !s.fixture_sets_editable() {
        s.save_machine_profile([7; 16], 1_000);
    }
}

/// Whether a page of `process` holds the laser's fixtures: a laser or CNC page (customer revision
/// 2026-11-28: CNC fixtures are the laser's pins, screws, clamps and holders).
pub(in crate::session) fn holds_fixtures(process: &str) -> bool {
    process == curvyo_laser_core::PROCESS_ID || process == curvyo_cnc_core::PROCESS_ID
}

impl Session {
    /// The active output page while it holds the laser's fixtures ([`holds_fixtures`]).
    pub(in crate::session) fn active_fixture_page(
        &self,
    ) -> Option<std::sync::Arc<curvyo_document_core::ManufacturingSnapshot>> {
        self.active_output_page()
            .filter(|m| holds_fixtures(&m.process))
    }

    /// The fixtures of the active page while it is a laser or CNC page with its extension on; its set
    /// fixtures keep their place while the profile is not editable here (criterion 46).
    fn active_fixtures(&self) -> Option<PageFixtures> {
        let read = self.active_read()?;
        let (manufacturing, fixtures) = &*read;
        let mut fixtures = fixtures.clone();
        if !matches!(self.sets_home(manufacturing), SetsHome::Editable(_)) {
            for fixture in fixtures.fixtures.iter_mut().filter(|f| f.set.is_some()) {
                fixture.read_only = true;
            }
        }
        Some(fixtures)
    }

    /// The selected fixture, `None` when it is gone, off the bed, hidden, on a page that is not
    /// active, or when objects are selected (criteria 5, 6, 8, 11).
    #[must_use]
    pub fn selected_fixture(&self) -> Option<NodeId> {
        let selected = self.fixtures.selected?;
        if !self.selection.ids().is_empty() {
            return None;
        }
        self.active_fixtures()?
            .get(selected.fixture)
            .filter(|f| f.shown())
            .map(|f| f.id)
    }

    /// The slot selected in the selected fixture's row, if it still exists.
    #[must_use]
    pub fn selected_slot(&self) -> Option<NodeId> {
        let fixture = self.selected_fixture()?;
        let slot = self.fixtures.selected?.slot?;
        let fixtures = self.active_fixtures()?;
        fixtures
            .get(fixture)?
            .slots
            .iter()
            .any(|s| s.id == slot)
            .then_some(slot)
    }

    /// The active laser page's fixtures as its Layers tree lists them, in listing order (sets,
    /// then job fixtures, `0113` criterion 16): id, name, kind, Active, its set on this page, eye
    /// and selected (`specs/0102` criterion 12).
    #[allow(clippy::type_complexity)] // one tuple per row, read once by the page tree
    pub(in crate::session) fn fixture_tree(
        &self,
    ) -> Vec<(NodeId, String, FixtureKind, bool, bool, bool, bool)> {
        let selected = self.selected_fixture();
        self.active_fixtures().map_or_else(Vec::new, |page| {
            page.fixtures
                .iter()
                .map(|f| {
                    (
                        f.id,
                        f.name.clone(),
                        f.kind,
                        f.active,
                        !matches!(
                            f.home,
                            curvyo_laser_core::FixtureHome::Set { on_page: false }
                        ),
                        f.visible,
                        selected == Some(f.id),
                    )
                })
                .collect()
        })
    }

    /// Selects the fixture `id` of the active laser page alone (its row in the Fixtures block,
    /// criterion 10): the object selection is cleared. `false` for anything else.
    pub fn select_fixture(&mut self, id: NodeId) -> bool {
        let Some(fixtures) = self.active_fixtures() else {
            return false;
        };
        self.select_fixture_of(&fixtures, id)
    }

    /// [`Self::select_fixture`] with the active laser page's fixtures `fixtures` already read
    /// (a canvas press reads them once).
    fn select_fixture_of(&mut self, fixtures: &PageFixtures, id: NodeId) -> bool {
        if !fixtures.get(id).is_some_and(placed::PlacedFixture::shown) {
            return false;
        }
        self.selection.clear();
        self.node.clear_selection();
        if self.fixtures.selected.is_none_or(|s| s.fixture != id) {
            self.fixtures.entry = None;
        }
        self.fixtures.selected = Some(Selected {
            fixture: id,
            slot: None,
        });
        self.fixtures.armed = None;
        true
    }

    /// Selects the slot `slot` in its holder's row; the holder is the canvas selection.
    pub fn select_slot(&mut self, slot: NodeId) -> bool {
        let Some(fixtures) = self.active_fixtures() else {
            return false;
        };
        let Some(holder) = fixtures
            .fixtures
            .iter()
            .find(|f| f.slots.iter().any(|s| s.id == slot))
            .map(|f| f.id)
        else {
            return false;
        };
        if !self.select_fixture(holder) {
            return false;
        }
        self.fixtures.selected = Some(Selected {
            fixture: holder,
            slot: Some(slot),
        });
        true
    }

    /// Ends the fixture selection: an object press, Select all, a page switch or Escape.
    pub(in crate::session) fn clear_fixture_selection(&mut self) -> bool {
        self.fixtures.armed = None;
        self.fixtures.drag = None;
        self.fixtures.entry = None;
        self.fixtures.last_press_handle = None;
        self.fixtures.selected.take().is_some()
    }

    /// The fixture or slot of the active laser page named by its full id text.
    #[must_use]
    pub fn fixture_part_named(&self, name: &str) -> Option<NodeId> {
        let fixtures = self.active_fixtures()?;
        let manufacturing = self.document.manufacturing(fixtures.manufacturing)?;
        manufacturing.fixtures.iter().find_map(|f| {
            if f.id.full_id() == name {
                return Some(f.id);
            }
            f.slots
                .iter()
                .find(|s| s.id.full_id() == name)
                .map(|s| s.id)
        })
    }

    /// Posts a fixture notice from another part of the session (a profile pick that removed
    /// fixtures, criterion 29).
    pub(in crate::session) fn post_fixture_notice(&mut self, text: &str) {
        self.fixtures.notice = Some(text.to_owned());
    }

    /// The notice of the last fixture command, once: a clamped value, a slot past its board,
    /// the grid's Delete (criteria 13, 15, 19, 20).
    pub fn take_fixture_notice(&mut self) -> Option<String> {
        self.fixtures.notice.take()
    }

    /// Whether the pointer is coarse (touch): the outline hit grows to 12 px (UX notes D12).
    pub fn set_coarse_pointer(&mut self, coarse: bool) {
        self.fixtures.coarse = coarse;
    }
}

/// A fixture of the active CNC page as the keep-out check reads it.
pub(in crate::session) struct FixtureBox {
    /// Its node.
    pub id: NodeId,
    /// Its name.
    pub name: String,
    /// Its kind.
    pub kind: FixtureKind,
    /// The corners of its box in page-local mm (Y down from the page's top-left corner), the
    /// rotated rectangle when the fixture is turned.
    pub corners: [curvyo_document_core::Point; 4],
}

impl Session {
    /// The fixtures of the active CNC page that lie on the bed and are shown, as boxes in
    /// page-local mm: what the Tool change view places on the machine, the route check keeps the
    /// changer's legs out of and the toolpath check reads (`specs/3q0n` S9-C3, S15-C4).
    pub(in crate::session) fn active_fixture_boxes(&self) -> Vec<FixtureBox> {
        let Some(fixtures) = self.active_fixtures() else {
            return Vec::new();
        };
        let origin = fixtures.page.origin;
        fixtures
            .fixtures
            .iter()
            .filter(|f| f.shown())
            .map(|f| FixtureBox {
                id: f.id,
                name: f.name.clone(),
                kind: f.kind,
                corners: f
                    .corners(&fixtures.page)
                    .map(|p| curvyo_document_core::Point::new(p.x - origin.x, p.y - origin.y)),
            })
            .collect()
    }
}
