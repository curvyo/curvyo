//! The Operations tab of a plotter, embroidery or CNC page in the laser's view shape (ADR 0098
//! decision 3): the family's rows, Select-bar kinds and unfolded body as `OperationsView`, so the
//! laser components draw every family.

use curvyo_document_core::NodeId;
use curvyo_laser_core::operations::OperationList;
use serde_json::Value;

use super::super::Session;
use super::super::output::{NumbersLineView, RowRunView};
use super::super::output_page::{FamilyBodyView, FamilyPage};
use super::ActiveOperations;
use super::items::ItemLists;
use super::kind_press::KindButtonView;
use super::view_json::{KindView, OperationsView, RowView, SectionView};

/// The view kind of a plotter kind.
const fn plotter_view_kind(kind: curvyo_cutter_core::OpKind) -> KindView {
    use curvyo_cutter_core::OpKind;
    match kind {
        OpKind::Cut => KindView::Cut,
        OpKind::Wavy => KindView::Wavy,
        OpKind::Perforate => KindView::Perforate,
        OpKind::Score => KindView::Score,
        OpKind::Deboss => KindView::Deboss,
        OpKind::EngraveLine => KindView::EngraveLine,
        OpKind::Foil => KindView::Foil,
        OpKind::Draw => KindView::Draw,
    }
}

/// The Select-bar buttons of a family in bar order (ADR 0098 decision 3, UX unify 5); a
/// plotter's kinds whose tool the machine lacks are absent (`specs/0159` criterion 46).
fn bar_kinds(family: &FamilyPage) -> Vec<KindView> {
    match family {
        // `specs/0159` criteria 31, 46: Cut, Wavy, Perforate, Score, Deboss, Engrave, Foil, Draw
        // (Proposal).
        FamilyPage::Plotter(page) => curvyo_cutter_core::OpKind::ALL
            .into_iter()
            .filter(|kind| curvyo_cutter_core::kind_offered(*kind, &page.copy.values))
            .map(plotter_view_kind)
            .collect(),
        FamilyPage::Embroidery(_) | FamilyPage::Cnc(_) => fixed_bar_kinds(family).to_vec(),
    }
}

/// The Select-bar buttons of an embroidery or CNC page in bar order.
const fn fixed_bar_kinds(family: &FamilyPage) -> &'static [KindView] {
    match family {
        FamilyPage::Plotter(_) => &[],
        // `specs/0160` criteria 55, 69, 81, 146 (`ux-notes.md` 20.2, 26.2, E28, E54): row 1
        // Running, Bean, Tatami, Contour, Satin, Satin column; row 2 the rarer kinds in two
        // lines, Manual, Zigzag, E-stitch, Ripple, Pattern stitch, then Guided, Meander,
        // Circular, Gradient, Cross stitch, Tartan, Lettering (criterion 187).
        FamilyPage::Embroidery(_) => &[
            KindView::RunningStitch,
            KindView::BeanStitch,
            KindView::TatamiFill,
            KindView::Contour,
            KindView::Satin,
            KindView::SatinColumn,
            KindView::ManualStitch,
            KindView::ZigzagStitch,
            KindView::EStitch,
            KindView::Ripple,
            KindView::PatternStitch,
            KindView::Guided,
            KindView::Meander,
            KindView::Circular,
            KindView::Gradient,
            KindView::CrossStitch,
            KindView::Tartan,
            KindView::Lettering,
        ],
        // `specs/0161` criteria 33, 52: the three Profile sides, Pocket, Drill, V-carve (N21, N28).
        FamilyPage::Cnc(_) => &[
            KindView::ProfileOutside,
            KindView::ProfileInside,
            KindView::ProfileOnLine,
            KindView::Pocket,
            KindView::Drill,
            KindView::VCarve,
            KindView::Face,
            KindView::Bore,
            KindView::Chamfer,
            KindView::Dogbone,
        ],
    }
}

/// Whether a family kind's button sits in the Select bar's second row (`specs/0160`
/// criterion 55, `ux-notes.md` 20.2): the rarer stitch kinds, and the plotter's kinds after Cut,
/// Score and Draw (UX review 2026-12 P2 20, the same toolbar rule).
fn second_row(kind: KindView) -> bool {
    matches!(
        kind,
        KindView::Wavy
            | KindView::Perforate
            | KindView::Deboss
            | KindView::EngraveLine
            | KindView::Foil
            | KindView::ManualStitch
            | KindView::ZigzagStitch
            | KindView::EStitch
            | KindView::Ripple
            | KindView::Guided
            | KindView::Meander
            | KindView::Circular
            | KindView::Gradient
            | KindView::PatternStitch
            | KindView::CrossStitch
            | KindView::Tartan
            | KindView::Lettering
            | KindView::Face
            | KindView::Bore
            | KindView::Chamfer
            | KindView::Dogbone
    )
}

/// The view kind of a family row as its family view names it.
fn row_kind(family: &FamilyPage, row: &Value) -> KindView {
    let key = |name: &str| row.get(name).and_then(Value::as_str).unwrap_or_default();
    if let FamilyPage::Plotter(_) = family {
        // A test cut's cells run as Cuts (`0159` UX 21.3).
        let kind = match key("kind") {
            curvyo_cutter_core::TEST_CUT_KIND => Some(curvyo_cutter_core::OpKind::Cut),
            other => curvyo_cutter_core::OpKind::parse(other),
        };
        return kind.map_or(KindView::Unknown, plotter_view_kind);
    }
    match (family, key("kind")) {
        (FamilyPage::Embroidery(_), "running") => KindView::RunningStitch,
        (FamilyPage::Embroidery(_), "bean") => KindView::BeanStitch,
        (FamilyPage::Embroidery(_), "manual") => KindView::ManualStitch,
        (FamilyPage::Embroidery(_), "zigzag") => KindView::ZigzagStitch,
        (FamilyPage::Embroidery(_), "e_stitch") => KindView::EStitch,
        (FamilyPage::Embroidery(_), "ripple") => KindView::Ripple,
        (FamilyPage::Embroidery(_), "tatami") => KindView::TatamiFill,
        (FamilyPage::Embroidery(_), "satin") => KindView::Satin,
        (FamilyPage::Embroidery(_), "satin_column") => KindView::SatinColumn,
        (FamilyPage::Embroidery(_), "contour") => KindView::Contour,
        (FamilyPage::Embroidery(_), "guided") => KindView::Guided,
        (FamilyPage::Embroidery(_), "meander") => KindView::Meander,
        (FamilyPage::Embroidery(_), "circular") => KindView::Circular,
        (FamilyPage::Embroidery(_), "gradient") => KindView::Gradient,
        (FamilyPage::Embroidery(_), "pattern_stitch") => KindView::PatternStitch,
        (FamilyPage::Embroidery(_), "cross_stitch") => KindView::CrossStitch,
        (FamilyPage::Embroidery(_), "tartan") => KindView::Tartan,
        (FamilyPage::Embroidery(_), "lettering") => KindView::Lettering,
        (FamilyPage::Cnc(_), "profile_outside") => KindView::ProfileOutside,
        (FamilyPage::Cnc(_), "profile_inside") => KindView::ProfileInside,
        (FamilyPage::Cnc(_), "profile_on_line") => KindView::ProfileOnLine,
        (FamilyPage::Cnc(_), "pocket") => KindView::Pocket,
        (FamilyPage::Cnc(_), "drill") => KindView::Drill,
        (FamilyPage::Cnc(_), "vcarve") => KindView::VCarve,
        (FamilyPage::Cnc(_), "face") => KindView::Face,
        (FamilyPage::Cnc(_), "bore") => KindView::Bore,
        (FamilyPage::Cnc(_), "chamfer") => KindView::Chamfer,
        (FamilyPage::Cnc(_), "dogbone") => KindView::Dogbone,
        _ => KindView::Unknown,
    }
}

/// The description of a family kind button from the family view's `kinds` entry.
fn description(view: &Value, kind: KindView) -> String {
    let wanted = match kind {
        KindView::Cut => "cut",
        KindView::Draw => "draw",
        KindView::Score => "score",
        KindView::Perforate => "perforate",
        KindView::Wavy => "wavy",
        KindView::Deboss => "deboss",
        KindView::EngraveLine => "engrave_line",
        KindView::Foil => "foil",
        KindView::RunningStitch => "running",
        KindView::BeanStitch => "bean",
        KindView::ManualStitch => "manual",
        KindView::ZigzagStitch => "zigzag",
        KindView::EStitch => "e_stitch",
        KindView::Ripple => "ripple",
        KindView::TatamiFill => "tatami",
        KindView::Satin => "satin",
        KindView::SatinColumn => "satin_column",
        KindView::Contour => "contour",
        KindView::Guided => "guided",
        KindView::Meander => "meander",
        KindView::Circular => "circular",
        KindView::Gradient => "gradient",
        KindView::PatternStitch => "pattern_stitch",
        KindView::CrossStitch => "cross_stitch",
        KindView::Tartan => "tartan",
        KindView::Lettering => "lettering",
        KindView::ProfileOutside => "profile_outside",
        KindView::ProfileInside => "profile_inside",
        KindView::ProfileOnLine => "profile_on_line",
        KindView::Pocket => "pocket",
        KindView::Drill => "drill",
        KindView::VCarve => "vcarve",
        KindView::Face => "face",
        KindView::Bore => "bore",
        KindView::Chamfer => "chamfer",
        KindView::Dogbone => "dogbone",
        _ => "",
    };
    view["kinds"]
        .as_array()
        .and_then(|kinds| kinds.iter().find(|k| k["kind"] == wanted))
        .and_then(|k| k["description"].as_str())
        .unwrap_or_default()
        .to_owned()
}

/// `operations` with a plotter's Perforate and Wavy read as the laser's Cut kind, so the laser's
/// run and reorder rules keep them in the cutting section with Cut (`specs/0159` criteria 37, 46);
/// the copy is only read, never written.
fn as_laser_sections(
    family: &FamilyPage,
    mut operations: Vec<curvyo_document_core::OperationSnapshot>,
) -> Vec<curvyo_document_core::OperationSnapshot> {
    if matches!(family, FamilyPage::Plotter(_)) {
        let cutting = |kind: Option<&str>| {
            kind.and_then(curvyo_cutter_core::OpKind::parse)
                .is_some_and(curvyo_cutter_core::OpKind::is_cutting)
        };
        for op in &mut operations {
            if cutting(op.kind.as_deref()) {
                op.kind = Some(curvyo_cutter_core::OpKind::Cut.key().to_owned());
            }
        }
    }
    operations
}

/// The unfolded body of a family row.
fn body(family: &FamilyPage, row: &Value, view: &Value) -> Option<FamilyBodyView> {
    let fields = row.get("numbers").filter(|n| !n.is_null())?.clone();
    let kind = row["kind"].as_str().unwrap_or_default().to_owned();
    Some(match family {
        FamilyPage::Plotter(_) => {
            // The Speed bar ends at the machine's Max speed (customer 2026-11-29, Frage 438 A).
            let mut fields = fields;
            if let Some(map) = fields.as_object_mut() {
                map.insert("maxSpeed".to_owned(), view["profile"]["maxSpeed"].clone());
            }
            FamilyBodyView::Plotter { kind, fields }
        }
        FamilyPage::Embroidery(_) => {
            let mut fields = fields;
            if let Some(map) = fields.as_object_mut() {
                map.insert("thread".to_owned(), row["thread"].clone());
                // `ux-notes.md` 19.4: "Placed: 3 lines" under a Ripple's Lines.
                map.insert("placed".to_owned(), row["placed"].clone());
                // `ux-notes.md` 22.4: the fabric's values and the typed keys.
                map.insert("fabric".to_owned(), row["fabric"].clone());
                // `ux-notes.md` 21.5: the Pattern pick's tiles with their preview lines.
                if kind == "circular" {
                    map.insert("itemCentre".to_owned(), row["itemCentre"].clone());
                }
                // `ux-notes.md` 23.2 and 23.5: the Order block and the item part.
                map.insert("sewing".to_owned(), row["sewing"].clone());
                map.insert("itemSewing".to_owned(), row["itemSewing"].clone());
                // `ux-notes.md` 26.3, 26.5 and 26.7: the Motif row, the Pattern group, the sett.
                for key in [
                    "motif",
                    "motifCause",
                    "fillPattern",
                    "sett",
                    "holdsOutlineText",
                ] {
                    if let Some(value) = row.get(key) {
                        map.insert(key.to_owned(), value.clone());
                    }
                }
                if kind == "meander" {
                    map.insert(
                        "tiles".to_owned(),
                        super::super::embroidery::tile_previews(),
                    );
                }
            }
            FamilyBodyView::Embroidery { kind, fields }
        }
        FamilyPage::Cnc(page) => {
            // The "4 passes" line beside Depth (`0161` 6.3): from Depth and the tool's step-down;
            // the Depth bar ends at the machine's Z travel (Frage 438 A), with Stock on at Thickness plus
            // Into the bed (criterion 126).
            let mut fields = fields;
            if let Some(map) = fields.as_object_mut() {
                map.insert("passes".to_owned(), row["passes"].clone());
                // The Output row after Step-down (`specs/bkdk` S2b-C1), absent where it is not shown.
                if let Some(output) = row.get("machine_output") {
                    map.insert("machineOutput".to_owned(), output.clone());
                }
                // A V-carve's own limit (its bit's cutting length) is already in its numbers.
                map.entry("maxDepth".to_owned())
                    .or_insert_with(|| Value::from(page.depth_limit_mm()));
            }
            // The Tool pick lists the kinds the operation takes (`0161` criterion 35).
            FamilyBodyView::Cnc {
                kind: row["opKind"].as_str().unwrap_or_default().to_owned(),
                fields,
                tools: row["tools"].clone(),
            }
        }
    })
}

/// The session's line 2 of a CNC Face, Bore, Chamfer or Dogbone row: it holds the kind's detail
/// (Side, Style, Work area) that the frontend's kind-and-count line lacks.
fn flat_line2(row: &Value) -> Option<String> {
    matches!(
        row["opKind"].as_str(),
        Some("face" | "bore" | "chamfer" | "dogbone")
    )
    .then(|| row["line2"].as_str().map(str::to_owned))
    .flatten()
}

impl Session {
    /// The operations of the active output page of any family, for the commands a row of the
    /// shared Operations tab sends (rename, delete, Show, Output, reorder, ticks, unfold):
    /// Cuts last on a laser and a plotter page. A plotter's `cut` is the laser Cut kind text and
    /// its `draw` reads as no laser kind, which sits in the Marking section, so the laser's run
    /// rule keeps Draw before Cut.
    pub(in crate::session) fn active_row_operations(&self) -> Option<ActiveOperations> {
        if let Some(active) = self.active_operations() {
            return Some(active);
        }
        let family = self.active_family()?;
        let manufacturing = family.manufacturing();
        Some(ActiveOperations {
            manufacturing,
            operations: as_laser_sections(&family, self.document.operations(manufacturing).ok()?),
            cuts_last: self.family_cuts_last(&family).unwrap_or(false),
        })
    }

    /// The Cuts last switch of a plotter page; `None` on an embroidery or CNC page, whose list
    /// order is the run order (UX unify 6).
    pub(in crate::session) fn family_cuts_last(&self, family: &FamilyPage) -> Option<bool> {
        let FamilyPage::Plotter(_) = family else {
            return None;
        };
        self.document
            .manufacturing(family.manufacturing())
            .map(|m| super::super::plotter::cuts_last(&m))
    }

    /// Whether `id` is an operation of the active output page of any family.
    pub(in crate::session) fn is_active_row_operation(&self, id: NodeId) -> bool {
        self.active_row_operations()
            .is_some_and(|active| active.operations.iter().any(|op| op.id == id))
    }

    /// The Operations tab of the family page `family` in the laser's shape.
    pub(in crate::session) fn family_operations_view(&self, family: &FamilyPage) -> OperationsView {
        let view = self.family_view(family).unwrap_or(Value::Null);
        let manufacturing = family.manufacturing();
        let operations = self.document.operations(manufacturing).unwrap_or_default();
        let cuts_last = self.family_cuts_last(family);
        let sections = as_laser_sections(family, operations.clone());
        let list = OperationList::new(&sections, cuts_last.unwrap_or(false));
        let leaves = self.document.manufacturing(manufacturing).map_or_else(
            || std::sync::Arc::from(Vec::new()),
            |m| self.output_leaves(&m),
        );
        let selection = self.selection_targets();
        let unfolded = self.operations.tools.unfolded();
        let rows = view["operations"].as_array().cloned().unwrap_or_default();
        let rows = operations
            .iter()
            .enumerate()
            .map(|(at, op)| {
                let row = rows.get(at).cloned().unwrap_or(Value::Null);
                let (tick, group_in_part) =
                    super::view_json::row_tick(self, &selection, &list, at, &leaves);
                let digit = u32::try_from(at + 1).unwrap_or(u32::MAX);
                let time = row["time"].as_str().map(str::to_owned);
                let run = (op.output && time.is_some()).then(|| RowRunView {
                    digit,
                    time: time.clone().unwrap_or_default(),
                });
                let line3 = row["line3"].as_str().unwrap_or_default().to_owned();
                RowView {
                    id: op.id,
                    name: op.name.clone(),
                    kind: row_kind(family, &row),
                    section: cuts_last
                        .filter(|on| *on)
                        .map(|_| match row_kind(family, &row) {
                            KindView::Cut | KindView::Perforate | KindView::Wavy => {
                                SectionView::Cutting
                            }
                            _ => SectionView::Marking,
                        }),
                    show: op.show,
                    output: op.output,
                    margin_mm: op.margin.as_mm(),
                    items: super::view_json::item_count(&op.members, &leaves),
                    tick,
                    group_in_part,
                    unfolded: unfolded == Some(op.id),
                    settings: None,
                    item_tabs: None,
                    item_path: None,
                    // Burns is a laser setting (`specs/0166`): a family row has none.
                    burn: None,
                    item_burn: None,
                    source: None,
                    accessible_name: run.as_ref().map_or_else(
                        || op.name.clone(),
                        |run| format!("{}, run {}, {}", op.name, run.digit, run.time),
                    ),
                    run,
                    numbers: Some(vec![NumbersLineView {
                        text: line3,
                        typed: Vec::new(),
                    }]),
                    pictures: None,
                    line2: flat_line2(&row),
                    thread: row["thread"].as_str().map(str::to_owned),
                    body: (row["unfolds"] == true)
                        .then(|| body(family, &row, &view))
                        .flatten(),
                }
            })
            .collect();
        // A CNC page's Profiles take the laser's Tabs toggle and chip (`0161` criterion 51).
        let (tabs_tool, tabs_back) = self.tabs_view();
        let select_bar_kinds = if self.family_bar_shown() {
            Some(
                bar_kinds(family)
                    .iter()
                    .map(|&kind| KindButtonView {
                        kind,
                        description: description(&view, kind),
                        second_row: second_row(kind),
                    })
                    .collect(),
            )
        } else {
            self.face_alone(family)
        };
        OperationsView {
            cuts_last,
            rows,
            items: ItemLists::default(),
            view_pressed: self.operations_view_pressed(manufacturing)
                && !self.toolpath_view_pressed(manufacturing),
            select_bar_kinds,
            entered_group: None,
            pick: Vec::new(),
            all_material: None,
            tabs_tool,
            tab_chip: self.current_tab_chip(),
            tabs_back,
        }
    }

    /// Face alone while nothing is selected on a CNC page, in the Select tool outside an entered
    /// group: a press makes a Face for the work area (`specs/bn46` criterion 6, UX 1.3).
    fn face_alone(&self, family: &FamilyPage) -> Option<Vec<KindButtonView>> {
        let FamilyPage::Cnc(page) = family else {
            return None;
        };
        let alone = self.selection.ids().is_empty()
            && self.tool == super::super::Tool::Select
            && !self.in_read_only_group();
        alone.then(|| {
            vec![KindButtonView {
                kind: KindView::Face,
                description: format!(
                    "Creates {} for the work area",
                    page.next_name(curvyo_cnc_core::OpKind::Face)
                ),
                second_row: false,
            }]
        })
    }

    /// Whether the family kind buttons show in the Select bar: something is selected in the
    /// edit scope (`specs/0111` criterion 1).
    fn family_bar_shown(&self) -> bool {
        !self.selection.ids().is_empty() && self.edit_scope() == curvyo_ui_core::Scope::Edit
    }
}
