//! Which tab of the Properties panel is active, and when it changes by itself
//! (`specs/0043-properties-tabs/` criteria 4 to 8 and 14), plus the strip's
//! entries: names, tooltips and which tab is dimmed. The File tab
//! (`specs/0051-sidebar-and-no-menu/` criteria 2 and 14) is first and never
//! switched automatically.

/// A tab of the Properties panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    /// The project: its file, and the file commands (`specs/0051-sidebar-and-no-menu`).
    File,
    /// The document's own settings.
    Document,
    /// The style of the objects in the active tool's scope.
    Style,
    /// The tree of layers and objects (`specs/0050-layers-and-objects-panel` criterion 1).
    Layers,
    /// The history of every step in the document (`specs/0020-undo-redo` criterion 39).
    History,
    /// The fonts (`specs/0074-text-objects` criterion 15): always present, never dimmed, never
    /// active by itself.
    Fonts,
    /// The document library (`specs/0137-document-library` criterion 1): after Fonts, in both
    /// builds (Frage 341 C); never active by itself.
    Library,
    /// Document snapping settings, retained across selection changes.
    Snapping,
    /// The active page's grid (`specs/0090-grid` criterion 2), retained across selection changes.
    Grid,
    /// Parametric sketch editing and diagnostics.
    Sketches,
    /// Named sketch parameters and formulas.
    Parameters,
    /// Sharing the document and its participants (`specs/0092-cooperative-editing` UX notes
    /// §1): never active by itself.
    Share,
    /// The active manufacturing workbench's tab, drawn from its extension's manifest
    /// (`specs/0093-laser-workbench-shell`, ADR 0032 §2); its label comes from the manifest.
    Workbench,
    /// The laser operations of a laser page (`specs/0101-laser-operations` criterion 1): after
    /// Document, on a laser page with its extension on only; never active by itself.
    Operations,
    /// The materials of a laser page (`specs/0112-test-grid-and-materials` criterion 16): after
    /// Operations, on a laser page only; never active by itself.
    Materials,
    /// The fixtures of an output page (`specs/0113-fixture-sets-and-pins` criterion 1, ADR 0098
    /// decision 2): the laser's sets and job fixtures, on laser and CNC pages; never active by
    /// itself.
    Fixtures,
    /// The CNC tools of a CNC page (`specs/0161-cnc-output`, ADR 0098 decision 2): after
    /// Fixtures; never active by itself.
    Tools,
    /// The fabrics of an embroidery page (`specs/0160-embroidery` criterion 94): in the
    /// Materials tab's place, after Operations; never active by itself.
    Fabrics,
    /// The machines of every enabled family (ADR 0098 decision 4, customer revision 2026-11-28):
    /// on every page, the last of the tabs after Document; never active by itself.
    Machines,
}

/// The tabs after Document on a page of `process`, in strip order (ADR 0098 decision 2,
/// customer revision 2026-11-28): Machines on every page, after the family's own tabs; only
/// Machines for any other process or page (`""` for a drawing or sketch page).
#[must_use]
pub fn output_tabs(process: &str) -> &'static [PanelTab] {
    match process {
        "curvyo.laser" => &[
            PanelTab::Operations,
            PanelTab::Materials,
            PanelTab::Fixtures,
            PanelTab::Machines,
        ],
        "curvyo.cutter" => &[
            PanelTab::Operations,
            PanelTab::Materials,
            PanelTab::Machines,
        ],
        "curvyo.embroidery" => &[PanelTab::Operations, PanelTab::Fabrics, PanelTab::Machines],
        "curvyo.cnc" => &[
            PanelTab::Operations,
            PanelTab::Fixtures,
            PanelTab::Tools,
            PanelTab::Machines,
        ],
        _ => &[PanelTab::Machines],
    }
}

impl PanelTab {
    /// The tab's name, which the host sends back on a press.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Document => "document",
            Self::Style => "style",
            Self::Layers => "layers",
            Self::History => "history",
            Self::Fonts => "fonts",
            Self::Library => "library",
            Self::Snapping => "snapping",
            Self::Grid => "grid",
            Self::Sketches => "sketches",
            Self::Parameters => "parameters",
            Self::Share => "share",
            Self::Workbench => "workbench",
            Self::Operations => "operations",
            Self::Materials => "materials",
            Self::Fixtures => "fixtures",
            Self::Tools => "tools",
            Self::Fabrics => "fabrics",
            Self::Machines => "machines",
        }
    }

    /// The tab called `name`; `None` for an unknown name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        TABS.iter()
            .copied()
            .chain([
                Self::Library,
                Self::Workbench,
                Self::Operations,
                Self::Materials,
                Self::Fixtures,
                Self::Tools,
                Self::Fabrics,
                Self::Machines,
            ])
            .find(|tab| tab.name() == name)
    }

    /// The strip entry of this tab with `label`, for the tab a manufacturing workbench takes from
    /// its manifest ([`PanelTab::Workbench`]), which the drawing strip of [`tab_entries_for`]
    /// does not list.
    #[must_use]
    pub const fn entry_labelled(self, label: &'static str, selected: bool) -> PanelTabEntry {
        PanelTabEntry {
            name: self.name(),
            label,
            tooltip: label,
            enabled: true,
            selected,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Document => "Document",
            Self::Style => "Style",
            Self::Layers => "Layers",
            Self::History => "History",
            Self::Fonts => "Fonts",
            Self::Library => "Library",
            Self::Snapping => "Snapping",
            // The panel and its rail entry also carry the rulers' origin corner (criterion 18).
            Self::Grid => "Grid & Rulers",
            Self::Sketches => "Sketches",
            Self::Parameters => "Parameters",
            Self::Share => "Share",
            Self::Workbench => "Workbench",
            Self::Operations => "Operations",
            Self::Materials => "Materials",
            Self::Fixtures => "Fixtures",
            Self::Tools => "Tools and materials",
            Self::Fabrics => "Fabrics",
            Self::Machines => "Machines",
        }
    }

    fn tooltip(self, blocker: Option<StyleBlocker>) -> &'static str {
        match (self, blocker) {
            (Self::File, _) => "File",
            (Self::Document, _) => "Document (Shift+Ctrl+D)",
            (Self::Style, None) => "Style (Shift+Ctrl+F)",
            (Self::Style, Some(blocker)) => blocker.tooltip(),
            (Self::Layers, _) => "Layers (Shift+Ctrl+L)",
            (Self::History, _) => "History (Shift+Ctrl+H)",
            // The browser build has no key (Chrome reserves Ctrl+Shift+T): the host drops the
            // part in brackets there (UX notes §4).
            (Self::Fonts, _) => "Fonts (Shift+Ctrl+T)",
            (Self::Library, _) => "Library",
            (Self::Snapping, _) => "Snapping",
            (Self::Grid, _) => "Grid & Rulers",
            (Self::Sketches, _) => "Sketches",
            (Self::Parameters, _) => "Parameters",
            (Self::Share, _) => "Share",
            (Self::Workbench, _) => "Workbench",
            (Self::Operations, _) => "Operations",
            (Self::Materials, _) => "Materials",
            (Self::Fixtures, _) => "Fixtures",
            (Self::Tools, _) => "Tools and materials",
            (Self::Fabrics, _) => "Fabrics",
            (Self::Machines, _) => "Machines",
        }
    }
}

/// Why the Style tab is dimmed: the tool's style scope holds no object. The
/// tooltip names the right reason (criterion 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleBlocker {
    /// Nothing is selected.
    NothingSelected,
    /// Something is selected, but the Pen tool styles nothing.
    PenTool,
    /// Something is selected, but the Node tool styles paths only and the
    /// selection holds none.
    NodeToolWithoutPath,
}

impl StyleBlocker {
    const fn tooltip(self) -> &'static str {
        match self {
            Self::NothingSelected => "Style: select an object first",
            Self::PenTool => "Style: the Pen tool has nothing to style",
            Self::NodeToolWithoutPath => "Style: the Node tool styles paths only",
        }
    }
}

/// The strip's tabs, in order (`0051` criterion 2). A tab whose feature has not shipped is not
/// built; the order never changes.
const TABS: [PanelTab; 11] = [
    PanelTab::File,
    PanelTab::Document,
    PanelTab::Style,
    PanelTab::Layers,
    PanelTab::History,
    PanelTab::Fonts,
    PanelTab::Snapping,
    PanelTab::Grid,
    PanelTab::Sketches,
    PanelTab::Parameters,
    PanelTab::Share,
];

/// The active tab and the one fact the automatic switches need: whether the
/// style scope held objects when the panel was last read. Switches act on the
/// edges of that fact only, so a tab the maker pressed survives every change
/// that is not an edge (criterion 8) and a tab that is never switched
/// automatically (History, later) needs no rule of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelTabs {
    active: PanelTab,
    scope_was_non_empty: bool,
}

impl PanelTabs {
    /// A new session: Document with an empty scope, Style with objects in it
    /// (criterion 5).
    #[must_use]
    pub fn new(non_empty: bool) -> Self {
        Self {
            active: if non_empty {
                PanelTab::Style
            } else {
                PanelTab::Document
            },
            scope_was_non_empty: non_empty,
        }
    }

    /// The active tab.
    #[must_use]
    pub const fn active(&self) -> PanelTab {
        self.active
    }

    /// The scope is now empty or not (criteria 6 to 8): from empty to not
    /// empty Document hands over to Style, from not empty to empty Style hands
    /// over to Document, anything else keeps the tab.
    pub fn observe(&mut self, non_empty: bool) {
        match (self.scope_was_non_empty, non_empty, self.active) {
            (false, true, PanelTab::Document) => self.active = PanelTab::Style,
            (true, false, PanelTab::Style) => self.active = PanelTab::Document,
            _ => {}
        }
        self.scope_was_non_empty = non_empty;
    }

    /// A press on `tab`. `false` and no change for Style with an empty scope
    /// (criterion 4); the caller observes the scope first.
    pub fn press(&mut self, tab: PanelTab, non_empty: bool) -> bool {
        if tab == PanelTab::Style && !non_empty {
            return false;
        }
        self.active = tab;
        true
    }

    /// Shift+Ctrl+F (criterion 14): Style with objects in scope, Document
    /// without.
    pub fn shortcut_style(&mut self, non_empty: bool) {
        self.active = if non_empty {
            PanelTab::Style
        } else {
            PanelTab::Document
        };
    }

    /// Shift+Ctrl+H (`specs/0020-undo-redo` criterion 46): History, whatever the scope.
    pub fn shortcut_history(&mut self) {
        self.active = PanelTab::History;
    }

    /// Shift+Ctrl+L (`specs/0050-layers-and-objects-panel` criterion 2): Layers, whatever the
    /// scope. Like History it is never left or entered by a selection change.
    pub fn shortcut_layers(&mut self) {
        self.active = PanelTab::Layers;
    }

    /// Shift+Ctrl+T or the Text bar's Font button (`specs/0074-text-objects` criterion 11):
    /// the Fonts tab.
    pub const fn shortcut_fonts(&mut self) {
        self.active = PanelTab::Fonts;
    }

    /// Shift+Ctrl+D (criterion 14): Document, whatever the scope.
    pub fn shortcut_document(&mut self) {
        self.active = PanelTab::Document;
    }
}

/// One tab of the strip as the host draws it (criteria 1 to 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelTabEntry {
    /// The name the host sends back on a press.
    pub name: &'static str,
    /// The accessible name.
    pub label: &'static str,
    /// The text-only tooltip.
    pub tooltip: &'static str,
    /// `false` for the dimmed Style tab with nothing in scope.
    pub enabled: bool,
    /// Whether this is the active tab.
    pub selected: bool,
}

/// The strip for the current state, in order. With `non_empty` false the
/// reason is that nothing is selected.
#[must_use]
pub fn tab_entries(active: PanelTab, non_empty: bool) -> Vec<PanelTabEntry> {
    tab_entries_for(
        active,
        (!non_empty).then_some(StyleBlocker::NothingSelected),
    )
}

/// The strip when the Style tab is dimmed for `blocker` (`None`: it is not).
#[must_use]
pub fn tab_entries_for(active: PanelTab, blocker: Option<StyleBlocker>) -> Vec<PanelTabEntry> {
    TABS.iter()
        .map(|&tab| PanelTabEntry {
            name: tab.name(),
            label: tab.label(),
            tooltip: tab.tooltip(blocker),
            enabled: tab != PanelTab::Style || blocker.is_none(),
            selected: tab == active,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR 0098 decision 2 with the customer revision of 2026-11-28: Machines on every page,
    /// Fixtures on laser and CNC pages only.
    #[test]
    fn every_page_has_machines_and_the_families_their_tabs_in_strip_order() {
        use PanelTab::{Fabrics, Fixtures, Machines, Materials, Operations, Tools};
        assert_eq!(
            output_tabs("curvyo.laser"),
            [Operations, Materials, Fixtures, Machines]
        );
        assert_eq!(
            output_tabs("curvyo.cutter"),
            [Operations, Materials, Machines]
        );
        assert_eq!(
            output_tabs("curvyo.embroidery"),
            [Operations, Fabrics, Machines]
        );
        assert_eq!(
            output_tabs("curvyo.cnc"),
            [Operations, Fixtures, Tools, Machines]
        );
        assert_eq!(output_tabs("curvyo.unknown"), [Machines]);
        assert_eq!(output_tabs(""), [Machines]);
        assert_eq!(PanelTab::from_name("machines"), Some(Machines));
        assert_eq!(PanelTab::from_name("tools"), Some(Tools));
    }
    use PanelTab::{Document, Style};

    /// One step of the table: what happens to the scope or what the maker does.
    #[derive(Clone, Copy)]
    enum Step {
        /// The scope becomes empty (`false`) or not empty (`true`).
        Scope(bool),
        Press(PanelTab),
        ShortcutStyle,
        ShortcutDocument,
    }
    use Step::{Press, Scope, ShortcutDocument, ShortcutStyle};

    /// Criteria 5 to 8 and 14, row by row: the start state, the steps, the
    /// tab after each step.
    #[test]
    fn the_active_tab_follows_the_rules_of_criteria_5_to_8_and_14() {
        let rows: &[(bool, &[(Step, PanelTab)])] = &[
            // 5: a new session.
            (false, &[]),
            (true, &[]),
            // 6: the edges while the tab follows the scope.
            (
                false,
                &[
                    (Scope(true), Style),
                    (Scope(false), Document),
                    (Scope(true), Style),
                ],
            ),
            // 7: a change that stays not empty keeps the tab.
            (
                true,
                &[
                    (Scope(true), Style),
                    (Press(Document), Document),
                    (Scope(true), Document),
                ],
            ),
            // 8: a pressed Document survives non-empty to non-empty and falls
            // back to Style at the next empty to non-empty edge.
            (
                true,
                &[
                    (Press(Document), Document),
                    (Scope(true), Document),
                    (Scope(false), Document),
                    (Scope(true), Style),
                ],
            ),
            // 8: Style cannot be pressed with nothing in scope.
            (false, &[(Press(Style), Document)]),
            // 14: the shortcuts.
            (
                true,
                &[
                    (Press(Document), Document),
                    (ShortcutStyle, Style),
                    (ShortcutDocument, Document),
                ],
            ),
            (
                false,
                &[(ShortcutStyle, Document), (ShortcutDocument, Document)],
            ),
        ];
        for (start_non_empty, steps) in rows {
            let mut tabs = PanelTabs::new(*start_non_empty);
            let mut scope = *start_non_empty;
            let expected_start = if *start_non_empty { Style } else { Document };
            assert_eq!(tabs.active(), expected_start, "start {start_non_empty}");
            for (step, want) in *steps {
                match *step {
                    Scope(next) => {
                        scope = next;
                        tabs.observe(next);
                    }
                    Press(tab) => {
                        tabs.press(tab, scope);
                    }
                    ShortcutStyle => tabs.shortcut_style(scope),
                    ShortcutDocument => tabs.shortcut_document(),
                }
                assert_eq!(tabs.active(), *want, "start {start_non_empty}");
            }
        }
    }

    /// The History and File tabs are never switched automatically and are pressable with an
    /// empty scope (`0051` criterion 14: File is sticky like History).
    #[test]
    fn the_history_and_file_tabs_stay_through_every_scope_change() {
        for tab in [PanelTab::History, PanelTab::File] {
            let mut tabs = PanelTabs::new(false);
            assert!(tabs.press(tab, false));
            for scope in [true, false, true, true, false] {
                tabs.observe(scope);
                assert_eq!(tabs.active(), tab);
            }
        }
        let mut tabs = PanelTabs::new(false);
        tabs.shortcut_history();
        assert_eq!(tabs.active(), PanelTab::History);
    }

    /// Criterion 4: the refused press reports it.
    #[test]
    fn pressing_style_with_an_empty_scope_is_refused() {
        let mut tabs = PanelTabs::new(false);
        assert!(!tabs.press(Style, false));
        assert!(tabs.press(Document, false));
        let mut with_objects = PanelTabs::new(true);
        assert!(with_objects.press(Style, true));
    }

    /// The entry called `name`; the tests never address a tab by its position (`0051` criterion 45).
    fn entry<'a>(entries: &'a [PanelTabEntry], name: &str) -> &'a PanelTabEntry {
        entries.iter().find(|e| e.name == name).unwrap()
    }

    /// `0051` criterion 2 and `0043` criterion 4: names, order, tooltips, the dimmed tab.
    #[test]
    fn the_strip_has_eleven_tabs_with_tooltips_and_a_dimmed_style() {
        let empty = tab_entries(Document, false);
        let names: Vec<_> = empty.iter().map(|e| (e.name, e.label)).collect();
        assert_eq!(
            names,
            [
                ("file", "File"),
                ("document", "Document"),
                ("style", "Style"),
                ("layers", "Layers"),
                ("history", "History"),
                ("fonts", "Fonts"),
                ("snapping", "Snapping"),
                ("grid", "Grid & Rulers"),
                ("sketches", "Sketches"),
                ("parameters", "Parameters"),
                ("share", "Share")
            ]
        );
        assert_eq!(entry(&empty, "file").tooltip, "File");
        assert_eq!(entry(&empty, "parameters").tooltip, "Parameters");
        assert!(entry(&empty, "parameters").enabled);
        assert!(!entry(&empty, "parameters").selected);
        assert!(entry(&tab_entries(PanelTab::Parameters, false), "parameters").selected);
        assert_eq!(entry(&empty, "layers").tooltip, "Layers (Shift+Ctrl+L)");
        assert!(entry(&empty, "layers").enabled, "Layers is never dimmed");
        assert_eq!(entry(&empty, "history").tooltip, "History (Shift+Ctrl+H)");
        assert_eq!(entry(&empty, "document").tooltip, "Document (Shift+Ctrl+D)");
        assert_eq!(
            entry(&empty, "style").tooltip,
            "Style: select an object first"
        );
        let state = |entries: &[PanelTabEntry]| {
            ["file", "document", "style", "history"]
                .map(|name| (entry(entries, name).enabled, entry(entries, name).selected))
        };
        assert_eq!(
            state(&empty),
            [(true, false), (true, true), (false, false), (true, false)]
        );
        let full = tab_entries(Style, true);
        assert_eq!(entry(&full, "style").tooltip, "Style (Shift+Ctrl+F)");
        assert_eq!(
            state(&full),
            [(true, false), (true, false), (true, true), (true, false)]
        );
    }

    /// Criterion 4: the tooltip names the reason the tab is dimmed.
    #[test]
    fn the_dimmed_tooltip_names_the_right_reason() {
        let tip = |blocker| entry(&tab_entries_for(Document, Some(blocker)), "style").tooltip;
        assert_eq!(
            tip(StyleBlocker::NothingSelected),
            "Style: select an object first"
        );
        assert_eq!(
            tip(StyleBlocker::PenTool),
            "Style: the Pen tool has nothing to style"
        );
        assert_eq!(
            tip(StyleBlocker::NodeToolWithoutPath),
            "Style: the Node tool styles paths only"
        );
        assert_eq!(
            entry(&tab_entries_for(Style, None), "style").tooltip,
            "Style (Shift+Ctrl+F)"
        );
    }

    #[test]
    fn names_round_trip() {
        assert_eq!(PanelTab::from_name("style"), Some(Style));
        assert_eq!(PanelTab::from_name("document"), Some(Document));
        assert_eq!(PanelTab::from_name("history"), Some(PanelTab::History));
        assert_eq!(PanelTab::from_name("file"), Some(PanelTab::File));
        assert_eq!(
            PanelTab::from_name("operations"),
            Some(PanelTab::Operations)
        );
        assert_eq!(PanelTab::from_name("unknown"), None);
    }
}
