//! The material pick of a plotter operation (`specs/0159-cutting-plotter` criteria 58 to 60,
//! `adrs.md` L5, PL24, `ux-notes.md` 21.2): the link read against the library, the numbers the
//! operation runs with, the pick as one step "Use material", and the row's pick and line 3.

use curvyo_cutter_core::{
    CutterMaterial, CutterSettings, KEY_MATERIAL, MaterialLink, MaterialTool, OpKind, SeenSet,
    linked_settings, operation_tool,
};
use curvyo_document_core::{NodeId, OperationSnapshot, SettingsStep, SettingsWrite};
use serde_json::{Map, Value, json};

use super::super::Session;
use super::PlotterPage;

/// The longest `No <tool> set in <material>` line (UX 21.2).
const LINE_CHARS: usize = 70;

/// An operation's link read against the library.
pub(in crate::session) struct OpMaterial<'a> {
    /// The stored link.
    pub(in crate::session) link: MaterialLink,
    /// The material when the library holds it.
    pub(in crate::session) live: Option<&'a CutterMaterial>,
    /// The operation's tool (criterion 58).
    pub(in crate::session) tool: MaterialTool,
    /// The set the operation follows: the live material's, else the one last seen.
    pub(in crate::session) set: Option<SeenSet>,
}

impl OpMaterial<'_> {
    /// The material's name now.
    pub(in crate::session) fn name(&self) -> &str {
        self.live.map_or(&self.link.name, |m| &m.name)
    }

    /// The Design Space text (criterion 60): the setting, else the name.
    pub(in crate::session) fn design_space_text(&self) -> String {
        match self.live {
            Some(m) if !m.design_space_setting.is_empty() => m.design_space_setting.clone(),
            _ => self.name().to_owned(),
        }
    }
}

/// The stored `op_settings` map of `op`.
pub(in crate::session) fn stored_settings(op: &OperationSnapshot) -> Map<String, Value> {
    op.settings
        .as_ref()
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// `text` cut with an ellipsis so it keeps `LINE_CHARS` characters.
fn ellipsis(text: &str) -> String {
    if text.chars().count() <= LINE_CHARS {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(LINE_CHARS - 1).collect();
    cut.push('…');
    cut
}

impl Session {
    /// The link of operation `op` of `kind` on `page`, with whether a stored link was damaged.
    pub(in crate::session) fn op_material(
        &self,
        page: &PlotterPage,
        kind: OpKind,
        op: &OperationSnapshot,
    ) -> (Option<OpMaterial<'_>>, bool) {
        // A DXF page has no materials (criterion 77): a stored link is kept and unused.
        if !page.copy.values.output_format.has_materials() {
            return (None, false);
        }
        let (link, damaged) = MaterialLink::read(&stored_settings(op));
        let Some(link) = link else {
            return (None, damaged);
        };
        let (options, _) = PlotterPage::options_of(kind, op);
        let tool = operation_tool(kind, &options, page.copy.values.output_format);
        let live = self.manufacturing.plotter.materials.find(&link.id);
        let set = match live {
            Some(m) => m.set_of(tool).map(SeenSet::of),
            None => link.seen,
        };
        (
            Some(OpMaterial {
                link,
                live,
                tool,
                set,
            }),
            damaged,
        )
    }

    /// The numbers operation `op` of `kind` runs with (criterion 59), with how many stored values
    /// read as their default: its own, or the material's set of its tool where not typed.
    pub(in crate::session) fn plotter_run_settings(
        &self,
        page: &PlotterPage,
        kind: OpKind,
        op: &OperationSnapshot,
    ) -> (CutterSettings, usize) {
        let (own, damaged) = page.settings_of(kind, op);
        let (material, bad_link) = self.op_material(page, kind, op);
        let settings = material.map_or(own, |m| {
            linked_settings(own, m.set, &m.link.overrides, page.copy.values.max_speed)
        });
        (settings, damaged + usize::from(bad_link))
    }

    /// The material pick (criterion 59, UX 21.2): the operations `ids` of the active plotter page
    /// link to the cutter material `id` (`""`: own numbers) in one step "Use material"; a pick
    /// clears the overrides. Whether anything changed.
    pub fn use_cutter_material(&mut self, ids: &[NodeId], id: &str) -> bool {
        let Some(page) = self.active_plotter() else {
            return false;
        };
        let material = if id.is_empty() {
            None
        } else {
            match self.manufacturing.plotter.materials.find(id) {
                Some(m) => Some(m.clone()),
                None => return false,
            }
        };
        let writes: Vec<SettingsWrite> = page
            .operations
            .iter()
            .filter(|op| ids.contains(&op.id))
            .filter_map(|op| {
                let kind = PlotterPage::kind_of(op)?;
                let mut map = stored_settings(op);
                match &material {
                    Some(m) => {
                        let (options, _) = PlotterPage::options_of(kind, op);
                        let tool = operation_tool(kind, &options, page.copy.values.output_format);
                        let link = MaterialLink::picked(&m.id, &m.name, m.modified, m.set_of(tool));
                        map.insert(KEY_MATERIAL.to_owned(), link.write());
                    }
                    None => {
                        map.remove(KEY_MATERIAL)?;
                    }
                }
                (Some(&map) != op.settings.as_ref().and_then(Value::as_object)).then_some(
                    SettingsWrite {
                        operation: op.id,
                        value: Some(map),
                    },
                )
            })
            .collect();
        if writes.is_empty() {
            return false;
        }
        self.recording_unguarded(|this| {
            this.document
                .write_operation_settings(SettingsStep::UseMaterial, &writes)
                .unwrap_or(false)
        })
    }

    /// The links whose material the library holds with other values than last seen, with the
    /// values now (`adrs.md` L5, criterion 65): the refresh at a material edit and at a save,
    /// so a file opened without the material runs with the numbers last seen.
    pub(in crate::session) fn cutter_link_refreshes(&self) -> Vec<SettingsWrite> {
        let mut writes = Vec::new();
        for manufacturing in self.document.manufacturings() {
            let Some(mut page) = super::plotter_page(&manufacturing) else {
                continue;
            };
            page.operations = self
                .document
                .operations(manufacturing.id)
                .unwrap_or_default();
            for op in &page.operations {
                let Some(kind) = PlotterPage::kind_of(op) else {
                    continue;
                };
                let (Some(m), _) = self.op_material(&page, kind, op) else {
                    continue;
                };
                let Some(live) = m.live else {
                    continue;
                };
                let mut now = MaterialLink::picked(&live.id, &live.name, live.modified, None);
                now.seen = m.set;
                now.overrides.clone_from(&m.link.overrides);
                if now != m.link {
                    let mut map = stored_settings(op);
                    map.insert(KEY_MATERIAL.to_owned(), now.write());
                    writes.push(SettingsWrite {
                        operation: op.id,
                        value: Some(map),
                    });
                }
            }
        }
        writes
    }

    /// The refresh of [`Self::cutter_link_refreshes`] in the reserved commit, no step.
    pub(in crate::session) fn refresh_cutter_links(&mut self) {
        let writes = self.cutter_link_refreshes();
        if !writes.is_empty() {
            let _ = self.document.refresh_material_numbers(&writes);
        }
    }

    /// A row's material part (UX 21.2): the pick's value and entries, the material's numbers
    /// and the typed fields; `None` off the pick (an unknown kind).
    pub(in crate::session) fn row_material(
        &self,
        page: &PlotterPage,
        kind: OpKind,
        op: &OperationSnapshot,
    ) -> Value {
        let (material, _) = self.op_material(page, kind, op);
        let (options, _) = PlotterPage::options_of(kind, op);
        let tool = operation_tool(kind, &options, page.copy.values.output_format);
        let entries: Vec<Value> = self
            .cutter_materials_of(page.copy.id.as_deref())
            .into_iter()
            .map(|m| {
                json!({
                    "id": m.id,
                    "name": m.name,
                    "thicknessMm": m.thickness.map_or(0.0, curvyo_cutter_core::Thickness::mm),
                    "kinds": [],
                    "disabled": (!page.copy.values.output_format.sets_numbers()
                        && m.set_of(tool).is_none())
                        .then(|| format!("No {} set", tool.label())),
                })
            })
            .collect();
        let Some(m) = material else {
            return json!({
                "value": "Own numbers",
                "currentId": Value::Null,
                "entries": entries,
            });
        };
        json!({
            "value": m.name(),
            "currentId": m.link.id,
            "entries": entries,
            "missing": m.live.is_none(),
            "set": m.set.map(|s| json!({
                "pressure": s.pressure.get(),
                "speed": s.speed.on_machine(page.copy.values.max_speed).get(),
                "passes": s.passes.get(),
            })),
            "overrides": m.link.overrides.iter().map(|f| match f {
                curvyo_cutter_core::Field::Pressure => "pressure",
                curvyo_cutter_core::Field::Speed => "speed",
                curvyo_cutter_core::Field::Passes => "passes",
            }).collect::<Vec<_>>(),
        })
    }

    /// The row's line 3 with a material (UX 21.2), `None` without one: on HPGL `No <tool> set
    /// in <material>` when the material has no set of the tool; on Design Space the tool word
    /// when it is not the kind's default, then `Set in Design Space: <setting>`.
    pub(in crate::session) fn material_line3(
        &self,
        page: &PlotterPage,
        kind: OpKind,
        op: &OperationSnapshot,
        tool_word: Option<&str>,
    ) -> Option<String> {
        let (material, _) = self.op_material(page, kind, op);
        let m = material?;
        if !page.copy.values.output_format.sets_numbers() {
            return m
                .set
                .is_none()
                .then(|| ellipsis(&format!("No {} set in {}", m.tool.label(), m.name())));
        }
        let setting = format!("Set in Design Space: {}", m.design_space_text());
        Some(match tool_word {
            Some(word) => format!("{word} · {setting}"),
            None => setting,
        })
    }
}
