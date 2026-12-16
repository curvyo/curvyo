//! The Operations tab's view as JSON (`specs/0101-laser-operations` criteria 1, 5, 8, 17; ADR 0046
//! §5; `adrs.md` decision 6), with the kind buttons, the entered group, the unfolded row and the
//! Operations view toggle of `specs/0111-laser-operation-tools` (architecture finding 3). The only
//! place that builds this JSON; the shared fixtures in
//! `curvyo-editor-wasm/tests/fixtures/operations_view/` pin its shape.

use std::collections::HashSet;

use curvyo_document_core::NodeId;
use curvyo_laser_core::operations::{
    GroupTick, KindRead, Leaf, OperationKind, OperationList, Section, Summary, summarize,
};
use serde::Serialize;

use super::super::Session;
use super::super::output::STALE_TIME;
use super::ActiveOperations;
use super::assign::{Selection, target_tick};
use super::index::IndexedLeaf;
use super::items::{ItemLists, item_lists};
use super::kind_press::KindButtonView;
use super::settings_view::{
    PickView, SettingsView, SourceView, pick_views, settings_view, source_view,
};

/// The whole Operations tab of the active laser page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OperationsView {
    /// The Cuts last switch; `None` where the family has none (embroidery, CNC: the list order
    /// is the run order, ADR 0098 decision 3).
    pub cuts_last: Option<bool>,
    /// The rows in run order (the list order, sections as the switch shows them).
    pub rows: Vec<RowView>,
    /// The items behind each count of the `0101` summary (criterion 17). The counts themselves
    /// are checks of the output group since `specs/0029` (UX P28).
    pub items: ItemLists,
    /// Whether the page's Operations view toggle is pressed (`specs/0111` criterion 15).
    #[serde(rename = "operations_view")]
    pub view_pressed: bool,
    /// The kind buttons of the Select bar in bar order; `None` while they are hidden
    /// (`specs/0111` criterion 1).
    pub select_bar_kinds: Option<Vec<KindButtonView>>,
    /// The read-only entered group's crumb (`specs/0111` criterion 11); `None` at the root.
    pub entered_group: Option<EnteredGroupView>,
    /// The materials of this machine the Material pick lists (`specs/0028` criterion 25), in the
    /// order of the Materials section; damaged and newer records are not listed.
    pub pick: Vec<PickView>,
    /// The pick "Material for all operations" at the head of the tab (`specs/0150` criteria 30,
    /// 33); `None` on a family page.
    pub all_material: Option<super::all_material::AllMaterialView>,
    /// The Tabs toggle of the Select bar (`specs/0139` UX 4.2): `None` while it is hidden, else
    /// whether it is on.
    pub tabs_tool: Option<bool>,
    /// The width chip of the current tab handle (`specs/0139` criterion 6); `None` without one.
    pub tab_chip: Option<super::tabs::TabChipView>,
    /// On a CNC page, the Profile whose selected items have own tabs: the Select bar's "Operation's
    /// tabs" action after the Tabs toggle (`specs/0161` criterion 51); `None` elsewhere, and
    /// then not written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tabs_back: Option<NodeId>,
}

/// One operation's row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RowView {
    /// The operation's node id, as JSON text.
    pub id: NodeId,
    /// Its name.
    pub name: String,
    /// Its kind; `unknown` for a kind this build does not know (criterion 26).
    pub kind: KindView,
    /// Its section with Cuts last on; `None` for an unknown operation.
    pub section: Option<SectionView>,
    /// The Show switch.
    pub show: bool,
    /// The Output switch.
    pub output: bool,
    /// The Cut-out margin in mm.
    pub margin_mm: f64,
    /// How many items it holds; a legacy clone-member key is not counted (`specs/0111`
    /// criterion 14, Frage 212 A).
    pub items: usize,
    /// How the current selection stands in it: none, some or all of the selection (ticks); a
    /// group by its leaves (`specs/0111` criterion 10).
    pub tick: TickView,
    /// "Group 3" or "2 groups" while selected groups run in it in part (`specs/0111` criterion 10,
    /// UX notes §4.1 and T3); `None` otherwise.
    pub group_in_part: Option<String>,
    /// Whether the row is the unfolded one (`specs/0111` criterion 17).
    pub unfolded: bool,
    /// Its Settings block (`specs/0028` criteria 24 to 26); `None` for a grid row and an
    /// unknown operation.
    pub settings: Option<SettingsView>,
    /// The Tabs row of the item part while selected items run in this unfolded Cut or Cut-out
    /// (`specs/0139` criterion 5, UX 3); `None` otherwise.
    pub item_tabs: Option<super::tabs::ItemTabsView>,
    /// The Path options, Start and Direction rows of the item part (`specs/0139` criteria 19 to
    /// 21, UX 3.2); `None` when `item_tabs` is.
    pub item_path: Option<super::path_options::ItemPathView>,
    /// The Burns strip of the unfolded row (`specs/0166` criterion 4); `None` folded or on a
    /// kind without it.
    pub burn: Option<super::burns::BurnRowView>,
    /// The Burns rows of the item part (`specs/0166` criterion 5); `None` without a selected
    /// item with a stroke in it.
    pub item_burn: Option<super::burns::ItemBurnView>,
    /// The source line of a test grid's derived row (`specs/0112` criterion 12); `None` for any
    /// other row.
    pub source: Option<SourceView>,
    /// Line 2's run ring and time while the row runs (`specs/0029` criterion 2, UX P25, P26);
    /// `None` for a row that does not run (it keeps its plain digit).
    pub run: Option<super::super::output::RowRunView>,
    /// Line 3 (and line 4 of Engrave + Outline): the effective numbers with "typed", on every
    /// row, Output on or off (`specs/0029` criterion 3); `None` for an Unknown kind or damaged
    /// settings; empty for "No settings".
    pub numbers: Option<Vec<super::super::output::NumbersLineView>>,
    /// The name button's accessible name: "Cut 1, run 3, 3 min 21 s" while it runs, else the
    /// name (UX notes §6.1, §11).
    pub accessible_name: String,
    /// The session's line 2 of a CNC row of a kind with detail after its name (Face, Bore, Chamfer,
    /// Dogbone: "Chamfer · Outside · 1 item"); absent on every other row, whose line 2 the
    /// frontend builds from the kind and the count.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line2: Option<String>,
    /// The thread swatch of an embroidery row, "#RRGGBB" (ADR 0098 decision 3); absent on
    /// every other family.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    /// The Pictures part of an unfolded Image row (`specs/cb8k` criterion 31); absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pictures: Option<crate::session::image_adjust::PicturesPartView>,
    /// The unfolded body of a plotter, embroidery or CNC row (ADR 0098 decision 3); absent on a
    /// laser row, which has `settings`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<super::super::output_page::FamilyBodyView>,
}

/// The kinds of the rows; the five known ones and the unknown one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KindView {
    /// Cut.
    Cut,
    /// Score.
    Score,
    /// Engrave.
    Engrave,
    /// Engrave + Outline.
    EngraveOutline,
    /// Cut-out.
    CutOut,
    /// Image (`specs/0123` criterion 47).
    Image,
    /// The plotter's Draw (ADR 0098 decision 3; the plotter's Cut is [`KindView::Cut`], its
    /// Score [`KindView::Score`]).
    Draw,
    /// The plotter's Perforate (`specs/0159` criterion 31).
    Perforate,
    /// The plotter's Wavy (`specs/0159` criterion 46).
    Wavy,
    /// The plotter's Deboss.
    Deboss,
    /// The plotter's Engrave, a scratched centre line (`engrave_line`, not the laser's Engrave).
    EngraveLine,
    /// The plotter's Foil.
    Foil,
    /// The embroidery Running stitch.
    RunningStitch,
    /// The embroidery Bean stitch (`specs/0160` criterion 34).
    BeanStitch,
    /// The embroidery Manual stitch.
    ManualStitch,
    /// The embroidery Zigzag stitch.
    ZigzagStitch,
    /// The embroidery E-stitch (`specs/0160` criterion 46).
    EStitch,
    /// The embroidery Ripple.
    Ripple,
    /// The embroidery Tatami fill.
    TatamiFill,
    /// The embroidery Satin.
    Satin,
    /// The embroidery Satin column (`specs/0160` criterion 55).
    SatinColumn,
    /// The embroidery Contour fill (`specs/0160` criterion 69).
    Contour,
    /// The embroidery Guided fill (`specs/0160` criterion 81).
    Guided,
    /// The embroidery Meander fill.
    Meander,
    /// The embroidery Circular fill.
    Circular,
    /// The embroidery Linear gradient fill ("Gradient").
    Gradient,
    /// The embroidery Pattern stitch (`specs/0160` criterion 146).
    PatternStitch,
    /// The embroidery Cross stitch.
    CrossStitch,
    /// The embroidery Tartan.
    Tartan,
    /// The embroidery Lettering (`specs/0160` criterion 187).
    Lettering,
    /// A CNC Profile with Side Outside.
    ProfileOutside,
    /// A CNC Profile with Side Inside.
    ProfileInside,
    /// A CNC Profile with Side On the line (`specs/0161` criterion 33).
    ProfileOnLine,
    /// A CNC Pocket.
    Pocket,
    /// A CNC Drill.
    Drill,
    /// A CNC V-carve (`specs/0161` criterion 52).
    VCarve,
    /// A CNC Face (`specs/bn46-cnc-flat-and-round-operations`).
    Face,
    /// A CNC Bore.
    Bore,
    /// A CNC Chamfer.
    Chamfer,
    /// A CNC Dogbone slot.
    Dogbone,
    /// A kind this build does not know, or an unreadable record.
    Unknown,
}

/// The two sections of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionView {
    /// The marking section.
    Marking,
    /// The cutting section.
    Cutting,
}

/// A row's tick over the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TickView {
    /// No selected item is in it, or nothing is selected.
    None,
    /// Some of the selected items are in it (the mixed tick).
    Some,
    /// All of the selected items are in it.
    All,
}

/// The crumb of a read-only entered group: "<page> › <group> · Read-only · Esc: leave".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnteredGroupView {
    /// The page name, the root crumb.
    pub page: String,
    /// The entered groups' names, outermost first.
    pub groups: Vec<String>,
}

/// How many items an operation's `members` hold (`specs/0111` criteria 10, 14): one per node
/// key, where a node inside a group that holds a key of the same operation is part of that group's
/// item and is not counted again; a legacy clone-member path key is not counted.
pub(super) fn item_count(members: &[Vec<NodeId>], leaves: &[IndexedLeaf]) -> usize {
    let nodes: HashSet<NodeId> = members
        .iter()
        .filter_map(|key| match key.as_slice() {
            [node] => Some(*node),
            _ => None,
        })
        .collect();
    if nodes.is_empty() {
        return 0;
    }
    let mut inside = HashSet::new();
    for leaf in leaves {
        // The chain runs from the leaf outward: every member key below an outer member key is
        // inside that one.
        let Some(outer) = leaf
            .chain
            .iter()
            .rposition(|key| matches!(key.as_slice(), [node] if nodes.contains(node)))
        else {
            continue;
        };
        for key in &leaf.chain[..outer] {
            if let [node] = key.as_slice()
                && nodes.contains(node)
            {
                inside.insert(*node);
            }
        }
    }
    nodes.len() - inside.len()
}

/// The view kind of a stored kind.
pub(super) fn kind_view(kind: KindRead) -> KindView {
    kind_view_of(kind.known())
}

/// The view kind of a kind, `None` for an unknown one.
pub(in crate::session) const fn kind_view_of(kind: Option<OperationKind>) -> KindView {
    match kind {
        Some(OperationKind::Cut) => KindView::Cut,
        Some(OperationKind::Score) => KindView::Score,
        Some(OperationKind::Engrave) => KindView::Engrave,
        Some(OperationKind::EngraveOutline) => KindView::EngraveOutline,
        Some(OperationKind::CutOut) => KindView::CutOut,
        Some(OperationKind::Image) => KindView::Image,
        None => KindView::Unknown,
    }
}

fn section_view(section: Section) -> SectionView {
    match section {
        Section::Marking => SectionView::Marking,
        Section::Cutting => SectionView::Cutting,
    }
}

impl Session {
    /// The `0101` summary of the active laser page's operations (the output group's "Runs N
    /// operations, M items."), `None` on another page.
    #[cfg(test)]
    pub(in crate::session) fn operations_summary(&self) -> Option<Summary> {
        self.summary_of(&self.active_operations()?)
    }

    /// The `0101` summary of `active`, the active laser page's operations.
    pub(in crate::session) fn summary_of(&self, active: &ActiveOperations) -> Option<Summary> {
        let manufacturing = self.active_manufacturing()?;
        let list = OperationList::new(&active.operations, active.cuts_last);
        let leaves = self.output_leaves(&manufacturing);
        Some(summarize(
            &list,
            leaves.iter().map(|leaf| Leaf {
                chain: &leaf.chain,
                hidden: leaf.hidden,
                shape: leaf.shape,
            }),
        ))
    }

    /// The Operations tab of the active output page of any family (ADR 0098 decision 3), `None`
    /// on another page.
    #[must_use]
    pub fn operations_view(&self) -> Option<OperationsView> {
        if let Some(family) = self.active_family() {
            return Some(self.family_operations_view(&family));
        }
        let active = self.active_operations()?;
        let manufacturing = self.active_manufacturing()?;
        let list = OperationList::new(&active.operations, active.cuts_last);
        let leaves = self.output_leaves(&manufacturing);
        let job = self.job_with_facts(Some(&active));
        let stale = job.as_ref().is_some_and(|(_, stale)| *stale);
        let facts = job.as_ref().and_then(|(job, _)| job.tab.get());
        let selection = self.selection_targets();
        let pick = pick_views(self);
        let unfolded = self.operations.tools.unfolded();
        let mut sources = super::settings_view::SourceCache::new();
        let page = super::settings_view::PageFacts::of(self);
        let rows = list
            .sequence()
            .iter()
            .map(|&at| {
                let op = &active.operations[at];
                let kind = KindRead::of(op.kind.as_deref());
                let (tick, group_in_part) = row_tick(self, &selection, &list, at, &leaves);
                let run = facts
                    .and_then(|f| f.runs.get(&op.id).cloned())
                    .map(|mut run| {
                        if stale {
                            STALE_TIME.clone_into(&mut run.time);
                        }
                        run
                    });
                let accessible_name = run.as_ref().map_or_else(
                    || op.name.clone(),
                    |run| format!("{}, run {}, {}", op.name, run.digit, run.time),
                );
                RowView {
                    id: op.id,
                    name: op.name.clone(),
                    kind: kind_view(kind),
                    section: kind.known().map(|k| section_view(k.section())),
                    show: op.show,
                    output: op.output,
                    margin_mm: op.margin.as_mm(),
                    items: item_count(&op.members, &leaves),
                    tick,
                    group_in_part,
                    unfolded: unfolded == Some(op.id),
                    item_tabs: (unfolded == Some(op.id))
                        .then(|| self.item_tabs_view(op.id))
                        .flatten(),
                    item_path: (unfolded == Some(op.id))
                        .then(|| self.item_path_view(op.id))
                        .flatten(),
                    burn: (unfolded == Some(op.id))
                        .then(|| self.burn_row_view(op.id))
                        .flatten(),
                    item_burn: (unfolded == Some(op.id))
                        .then(|| self.item_burn_view(op.id))
                        .flatten(),
                    pictures: (unfolded == Some(op.id))
                        .then(|| self.pictures_part_view(op.id, &op.name))
                        .flatten(),
                    settings: settings_view(self, op, &pick, &page),
                    source: source_view(self, op, &mut sources),
                    run,
                    // A legacy test grid row (`op_grid`) is never read for numbers, so it has
                    // no line 3 (`specs/0150` adrs.md decision 3).
                    numbers: if op.grid {
                        None
                    } else {
                        facts.filter(|_| !stale).map_or_else(
                            || self.row_numbers(op),
                            |f| f.numbers.get(&op.id).cloned().flatten(),
                        )
                    },
                    accessible_name,
                    line2: None,
                    thread: None,
                    body: None,
                }
            })
            .collect();
        Some(OperationsView {
            cuts_last: Some(active.cuts_last),
            rows,
            items: item_lists(&list, &leaves),
            view_pressed: self.operations_view_pressed(manufacturing.id)
                && !self.toolpath_view_pressed(manufacturing.id),
            select_bar_kinds: self.select_bar_kinds(&active),
            entered_group: self.entered_group_view(),
            all_material: self.all_material_view(&pick),
            pick,
            tabs_tool: self.tabs_view().0,
            tabs_back: None,
            tab_chip: self.current_tab_chip(),
        })
    }

    /// The Operations tab as JSON, `null` on another page (the host's contract, as the
    /// manufacturing view).
    #[must_use]
    pub fn operations_view_json(&self) -> String {
        serde_json::to_string(&self.operations_view()).unwrap_or_else(|_| "null".to_owned())
    }
}

/// The tick of row `at` over the selection, and the line-2 words of the groups in part.
pub(super) fn row_tick(
    session: &Session,
    selection: &Selection,
    list: &OperationList,
    at: usize,
    leaves: &[IndexedLeaf],
) -> (TickView, Option<String>) {
    let mut checked = 0;
    let mut mixed: Vec<NodeId> = Vec::new();
    for &target in &selection.targets {
        match target_tick(selection, target, list, at, leaves) {
            GroupTick::Checked => checked += 1,
            GroupTick::Mixed => mixed.push(target),
            GroupTick::Unchecked => {}
        }
    }
    let tick = match (checked, mixed.len()) {
        (0, 0) => TickView::None,
        (n, 0) if n == selection.targets.len() => TickView::All,
        _ => TickView::Some,
    };
    let in_part = match mixed.as_slice() {
        [] => None,
        [group] => Some(session.group_name(*group)),
        several => Some(format!("{} groups", several.len())),
    };
    (tick, in_part)
}

impl Session {
    /// A group's name in the tab and the crumb: its own name, else "Group <short id>" as the
    /// Layers tab names it.
    fn group_name(&self, group: NodeId) -> String {
        self.document
            .node_registers(group)
            .and_then(|registers| registers.name)
            .unwrap_or_else(|| format!("Group {}", group.short_id()))
    }

    /// The crumb of the read-only entered group, `None` at the root or on another page.
    fn entered_group_view(&self) -> Option<EnteredGroupView> {
        if !self.in_read_only_group() {
            return None;
        }
        let groups: Vec<String> = self
            .context_chain()
            .into_iter()
            .map(|group| self.group_name(group))
            .collect();
        (!groups.is_empty()).then(|| EnteredGroupView {
            page: self.active_page().name,
            groups,
        })
    }
}
