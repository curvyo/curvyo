//! Which machine family the active output page belongs to when it is not the laser (ADR 0098
//! decision 3): the one `match` the shared entry points (Operations tab, output group, play bar,
//! kind press, the unfolded row's fields) dispatch through.

use curvyo_document_core::NodeId;
use serde::Serialize;
use serde_json::Value;

use super::Session;
use super::cnc::CncPage;
use super::embroidery::EmbroideryPage;
use super::plotter::PlotterPage;

/// The active output page of a family with its own view, as read.
#[allow(clippy::large_enum_variant)] // one value per active page, never stored in bulk
pub(in crate::session) enum FamilyPage {
    /// A plotter page.
    Plotter(PlotterPage),
    /// An embroidery page.
    Embroidery(EmbroideryPage),
    /// A CNC page.
    Cnc(CncPage),
}

impl FamilyPage {
    /// The page's manufacturing node.
    pub(in crate::session) const fn manufacturing(&self) -> NodeId {
        match self {
            Self::Plotter(p) => p.id,
            Self::Embroidery(p) => p.id,
            Self::Cnc(p) => p.id,
        }
    }
}

/// The unfolded body of a family row (ADR 0098 decision 3): the row's fields as the family view
/// computes them; data, not a form schema.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "family", rename_all = "snake_case")]
pub enum FamilyBodyView {
    /// A plotter row: `pressure`, `speed`, `passes`, its options and `setsNumbers`.
    Plotter {
        /// The stored kind (`cut`, `perforate`, `score`, `draw`).
        kind: String,
        /// The numbers.
        fields: Value,
    },
    /// An embroidery row: the stitch numbers of its kind and its thread.
    Embroidery {
        /// The stored kind (`running`, `bean`, `manual`, `zigzag`, `e_stitch`, `ripple`,
        /// `tatami`, `satin`).
        kind: String,
        /// The numbers.
        fields: Value,
    },
    /// A CNC row: a Profile's side, direction, depth, tool, feed and plunge; a Pocket's depth,
    /// step-over, direction, tool and feeds; a Drill's depth, peck, tool and plunge.
    Cnc {
        /// The stored kind (`profile`, `pocket`, `drill`).
        kind: String,
        /// The numbers.
        fields: Value,
        /// The page's tools the Tool pick lists, those the kind takes: `[{id, name, line2}]`.
        tools: Value,
    },
}

/// The stored kind a Select-bar button id names on a family page, `None` for another family's
/// button (ADR 0098 decision 3: the ids are the `KindView` names).
fn family_kind<'a>(family: &FamilyPage, button: &'a str) -> Option<&'a str> {
    match (family, button) {
        (
            FamilyPage::Plotter(_),
            "cut" | "wavy" | "perforate" | "score" | "deboss" | "engrave_line" | "foil" | "draw",
        )
        | (FamilyPage::Cnc(_), "pocket" | "drill" | "face" | "bore" | "chamfer" | "dogbone")
        | (
            FamilyPage::Embroidery(_),
            "e_stitch" | "satin_column" | "contour" | "guided" | "meander" | "circular"
            | "gradient" | "pattern_stitch" | "cross_stitch" | "tartan" | "lettering",
        ) => Some(button),
        (FamilyPage::Cnc(_), "v_carve") => Some("vcarve"),
        (FamilyPage::Embroidery(_), "running_stitch") => Some("running"),
        (FamilyPage::Embroidery(_), "bean_stitch") => Some("bean"),
        (FamilyPage::Embroidery(_), "manual_stitch") => Some("manual"),
        (FamilyPage::Embroidery(_), "zigzag_stitch") => Some("zigzag"),
        (FamilyPage::Embroidery(_), "ripple") => Some("ripple"),
        (FamilyPage::Embroidery(_), "tatami_fill") => Some("tatami"),
        (FamilyPage::Embroidery(_), "satin") => Some("satin"),
        (FamilyPage::Cnc(_), "profile_outside") => Some("outside"),
        (FamilyPage::Cnc(_), "profile_inside") => Some("inside"),
        (FamilyPage::Cnc(_), "profile_on_line") => Some("on_line"),
        _ => None,
    }
}

impl Session {
    /// The active page when it is a plotter, embroidery or CNC page with its extension on.
    pub(in crate::session) fn active_family(&self) -> Option<FamilyPage> {
        if let Some(page) = self.active_plotter() {
            // The look and chips read an operation that lacks its tool as Output off (`0159`
            // criterion 50); rows read the stored Output from the document.
            return Some(FamilyPage::Plotter(page.gated()));
        }
        if let Some(page) = self.active_embroidery() {
            return Some(FamilyPage::Embroidery(page));
        }
        self.active_cnc().map(FamilyPage::Cnc)
    }

    /// The family view of `family` as the MVP builds it (rows, checks, total, play).
    pub(in crate::session) fn family_view(&self, family: &FamilyPage) -> Option<Value> {
        match family {
            FamilyPage::Plotter(_) => self.plotter_view(),
            FamilyPage::Embroidery(_) => self.embroidery_view(),
            FamilyPage::Cnc(_) => self.cnc_view(),
        }
    }

    /// A press on the Select-bar button `button` of a family page, `shift` held or not: the
    /// family's own press (ADR 0098 decision 3). `None` on a laser page, for another family's
    /// button, or when nothing changes.
    #[allow(clippy::option_option)] // outer: a family page or not; inner: the operation written
    pub(in crate::session) fn press_family_kind(
        &mut self,
        button: &str,
        shift: bool,
    ) -> Option<Option<NodeId>> {
        let family = self.active_family()?;
        let Some(kind) = family_kind(&family, button) else {
            return Some(None);
        };
        Some(match family {
            FamilyPage::Plotter(_) => self.press_plotter_kind(kind, shift),
            FamilyPage::Embroidery(_) => self.press_embroidery_kind(kind, shift),
            FamilyPage::Cnc(_) => self.press_cnc_profile(kind, shift),
        })
    }

    /// Types `text` into the field `field` of family operation `id`'s unfolded row (the
    /// family's field names; `thread` on embroidery takes "#RRGGBB"). One step of the family's
    /// edit. `Ok(false)` on a laser page or when nothing changes.
    ///
    /// # Errors
    /// The field message of a value that does not read.
    pub fn edit_operation_field(
        &mut self,
        id: NodeId,
        field: &str,
        text: &str,
    ) -> Result<bool, String> {
        match self.active_family() {
            // `specs/0159` criterion 59: the unfolded row's material pick, `""` for own numbers.
            Some(FamilyPage::Plotter(_)) if field == "material" => {
                Ok(self.use_cutter_material(&[id], text))
            }
            Some(FamilyPage::Plotter(_)) => self.edit_plotter_setting(id, field, text),
            Some(FamilyPage::Embroidery(_)) if field == "thread" => {
                Ok(self.set_embroidery_thread(id, text))
            }
            // `specs/0160` UX 21.7: the item part's Reset centre, its own step.
            Some(FamilyPage::Embroidery(_)) if field == "reset_centre" => {
                Ok(self.reset_selection_centres(id))
            }
            // `specs/0160` UX 23.2, 23.4, 23.6: the item part and the page's Trim over.
            Some(FamilyPage::Embroidery(_))
                if field.starts_with("item_") || field == "trim_over_mm" =>
            {
                self.edit_embroidery_sewing(id, field, text)
            }
            Some(FamilyPage::Embroidery(_)) => self.edit_embroidery_setting(id, field, text),
            Some(FamilyPage::Cnc(_)) => self.edit_cnc_setting(id, field, text),
            None => Ok(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Point, RectBounds};

    use super::super::operations::KindView;
    use super::*;

    fn tab_names(s: &Session) -> Vec<&'static str> {
        s.panel_view().tabs.iter().map(|t| t.name).collect()
    }

    fn square(s: &mut Session) -> NodeId {
        let page = s.active_page();
        let (x, y) = (
            page.origin.x + page.size.width.as_mm() / 2.0,
            page.origin.y + page.size.height.as_mm() / 2.0,
        );
        s.document.create_rect(RectBounds::from_corners(
            Point::new(x - 10.0, y - 10.0),
            Point::new(x + 10.0, y + 10.0),
        ))
    }

    #[test]
    fn the_button_ids_map_to_each_familys_stored_kind() {
        let mut s = Session::new(98_003);
        s.add_page_of_kind("curvyo.embroidery", None).unwrap();
        let family = s.active_family().unwrap();
        assert_eq!(family_kind(&family, "tatami_fill"), Some("tatami"));
        assert_eq!(family_kind(&family, "cut"), None);
        s.add_page_of_kind("curvyo.cnc", None).unwrap();
        let family = s.active_family().unwrap();
        assert_eq!(family_kind(&family, "profile_inside"), Some("inside"));
    }

    /// ADR 0098 decision 2: every family page has Operations, Fixtures and Machines after
    /// Document; Tools only on CNC; Materials only on the laser; Fabrics only on embroidery
    /// (`0160` criterion 94).
    #[test]
    fn every_family_page_has_the_output_tabs_of_its_process() {
        let mut s = Session::new(98_004);
        // Customer revision 2026-11-28: Fixtures on laser and CNC pages only; `0159` criterion 56
        // (slice 5): Materials on plotter pages too.
        for (process, tools, materials, fixtures) in [
            ("curvyo.cutter", false, true, false),
            ("curvyo.embroidery", false, false, false),
            ("curvyo.cnc", true, false, true),
            ("curvyo.laser", false, true, true),
        ] {
            s.add_page_of_kind(process, None).unwrap();
            let tabs = tab_names(&s);
            let at = tabs.iter().position(|t| *t == "document").unwrap();
            assert_eq!(tabs[at + 1], "operations", "{process}");
            assert!(tabs.contains(&"machines"), "{process}");
            assert_eq!(tabs.contains(&"fixtures"), fixtures, "{process}");
            assert_eq!(tabs.contains(&"tools"), tools, "{process}");
            assert_eq!(tabs.contains(&"materials"), materials, "{process}");
            assert!(s.press_panel_tab("machines"), "{process}");
            assert_eq!(s.press_panel_tab("tools"), tools, "{process}");
            let embroidery = process == "curvyo.embroidery";
            assert_eq!(tabs.contains(&"fabrics"), embroidery, "{process}");
            if embroidery {
                assert_eq!(tabs[at + 2], "fabrics", "in the Materials tab's place");
            }
            if process == "curvyo.cutter" {
                assert_eq!(
                    tabs[at + 2],
                    "materials",
                    "after Operations, before Machines"
                );
            }
        }
    }

    /// ADR 0098 decision 3: a family page answers the laser's Operations tab, Select bar and
    /// output group, and a Select-bar press assigns with the family's kind.
    #[test]
    fn an_embroidery_page_answers_the_shared_views() {
        let mut s = Session::new(98_005);
        s.add_page_of_kind("curvyo.embroidery", None).unwrap();
        let a = square(&mut s);
        s.selection.set(&[a]);
        let view = s.operations_view().unwrap();
        let kinds: Vec<KindView> = view
            .select_bar_kinds
            .unwrap()
            .iter()
            .map(|k| k.kind)
            .collect();
        assert_eq!(
            kinds,
            [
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
                KindView::Lettering
            ]
        );
        assert_eq!(view.cuts_last, None);
        let op = s.press_operation_kind("tatami_fill", false).unwrap();
        let view = s.operations_view().unwrap();
        assert_eq!(view.rows.len(), 1);
        assert_eq!(view.rows[0].kind, KindView::TatamiFill);
        assert!(view.rows[0].thread.is_some() && view.rows[0].body.is_some());
        assert!(s.rename_operation(op, "Leaves"));
        assert!(s.unfold_operation_row(op));
        assert!(s.operations_view().unwrap().rows[0].unfolded);
        let group = s.output_group_view().unwrap();
        assert_eq!(group.machine, "W6 EU7 · DST");
        assert_eq!(group.export.extension, "dst");
        assert!(group.export.enabled, "{:?}", group.checks);
        assert_eq!((group.start, group.frame), (None, None));
        assert_eq!(
            s.edit_operation_field(op, "row_spacing_mm", "0.6"),
            Ok(true)
        );
        assert!(s.delete_operation(op));
        assert_eq!(s.operations_view().unwrap().rows.len(), 0);
    }

    /// Browser check 2026-11-28 (UX unify 6): every family row with numbers carries the body
    /// the shared row unfolds, each field commit is one step "Edit settings" (the thread "Set
    /// thread colour"), and a Design Space row has no body, so it stays folded (`0159` C13).
    #[test]
    fn every_family_row_with_numbers_unfolds_and_each_commit_is_one_step() {
        use curvyo_document_core::Direction;
        let hpgl = curvyo_cutter_core::GENERIC_HPGL_CUTTER.id;
        for (process, profile, kind, field, typed, name) in [
            (
                "curvyo.cutter",
                Some(hpgl),
                "cut",
                "pressure",
                "55",
                "Edit settings",
            ),
            (
                "curvyo.embroidery",
                None,
                "satin",
                "zigzag_spacing_mm",
                "0.5",
                "Edit settings",
            ),
            (
                "curvyo.embroidery",
                None,
                "running_stitch",
                "thread",
                "#123456",
                "Set thread colour",
            ),
            (
                "curvyo.cnc",
                None,
                "profile_outside",
                "depth_mm",
                "4",
                "Edit settings",
            ),
        ] {
            let mut s = Session::new(98_010);
            s.add_page_of_kind(process, profile).unwrap();
            let a = square(&mut s);
            s.selection.set(&[a]);
            let op = s.press_operation_kind(kind, false).unwrap();
            let row = &s.operations_view().unwrap().rows[0];
            assert!(
                row.body.is_some() && row.settings.is_none(),
                "{process} {kind}"
            );
            let steps = s.undo_len();
            assert_eq!(
                s.edit_operation_field(op, field, typed),
                Ok(true),
                "{process}"
            );
            assert_eq!(s.undo_len(), steps + 1, "{process} {field}");
            assert_eq!(
                s.history_target_name(Direction::Undo).as_deref(),
                Some(name),
                "{process} {field}"
            );
        }
        let mut s = Session::new(98_011);
        s.add_page_of_kind("curvyo.cutter", None).unwrap();
        let a = square(&mut s);
        s.selection.set(&[a]);
        let cut = s.press_operation_kind("cut", false).unwrap();
        // `0159` criterion 48: a Design Space Cut unfolds for its Blade strip only.
        assert!(
            s.operations_view().unwrap().rows[0].body.is_some(),
            "Design Space"
        );
        assert_eq!(s.edit_operation_field(cut, "blade", "deep_point"), Ok(true));
    }

    /// Frage 438 A: a Value field's bar ends at the machine's limit, so the plotter body carries
    /// the profile's Max speed and the CNC body the machine's Z travel.
    #[test]
    fn the_family_bodies_carry_the_machine_limits_of_their_bars() {
        let hpgl = curvyo_cutter_core::GENERIC_HPGL_CUTTER.id;
        for (process, profile, kind, key) in [
            ("curvyo.cutter", Some(hpgl), "cut", "maxSpeed"),
            ("curvyo.cnc", None, "profile_outside", "maxDepth"),
        ] {
            let mut s = Session::new(98_012);
            s.add_page_of_kind(process, profile).unwrap();
            let a = square(&mut s);
            s.selection.set(&[a]);
            s.press_operation_kind(kind, false).unwrap();
            let body = s.operations_view().unwrap().rows[0].body.clone().unwrap();
            let fields = match body {
                FamilyBodyView::Plotter { fields, .. } | FamilyBodyView::Cnc { fields, .. } => {
                    fields
                }
                FamilyBodyView::Embroidery { .. } => unreachable!(),
            };
            assert!(
                fields[key].as_f64().is_some_and(|v| v > 0.0),
                "{process}: {fields}"
            );
        }
    }

    /// ADR 0098 decision 3: the canvas play bar plays a CNC page on the planner's time.
    #[test]
    fn a_cnc_page_plays_on_the_shared_play_bar() {
        let mut s = Session::new(98_006);
        s.add_page_of_kind("curvyo.cnc", None).unwrap();
        let a = square(&mut s);
        s.selection.set(&[a]);
        s.press_operation_kind("profile_outside", false).unwrap();
        let page = s.active_page().id;
        assert!(s.toggle_toolpath_view(&page));
        let play = s.play_view().unwrap();
        assert!(play.enabled && play.readout.contains(" of "));
        s.set_play_position(0.5);
        let half = s.play_view().unwrap();
        assert!((half.fraction - 0.5).abs() < 0.01, "{}", half.fraction);
    }
}
