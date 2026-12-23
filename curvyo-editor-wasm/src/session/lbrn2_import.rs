//! Import of a `LightBurn` project (`specs/0179-lbrn2-import` criteria 2, 13 to 16, 18, 19,
//! `adrs.md` decision 5): a new laser page of the selected machine sized to the file, its shapes
//! on it and one operation per used layer, all in one step "Import `LightBurn` file".

use curvyo_document_core::{
    Document, DocumentSize, DrawingNode, NewOperation, NewOutputPage, NodeId, OperationSwitch,
    Page, Vec2,
};
use curvyo_laser_core::lbrn2::LbrnProject;
use curvyo_laser_core::{MachineProfile, ProfileCopy, write_copy};
use curvyo_ui_core::{ImportFaces, Lbrn2Import, Lbrn2Machine, lbrn2_faces_needed, shift_nodes};

use super::Session;

/// The commit label of the one step; its history name is "Import `LightBurn` file".
pub const IMPORT_LBRN2_COMMIT_LABEL: &str = "import_lbrn2";

/// Whether `file_name` names a `LightBurn` project (by extension, case-insensitive; `.lbrn` is
/// not read, Frage 563 A).
#[must_use]
pub fn is_lbrn2_name(file_name: &str) -> bool {
    file_name
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("lbrn2"))
}

/// A project read, converted once the faces of its texts are loaded.
pub(in crate::session) struct Lbrn2Plan {
    /// The new layer's name.
    pub(in crate::session) layer_name: String,
    pub(in crate::session) project: LbrnProject,
    /// The machine the page gets (criterion 19).
    profile: MachineProfile,
    /// The content, once converted.
    pub(in crate::session) import: Option<Lbrn2Import>,
}

/// What [`Lbrn2Plan::write`] made: the layer, its top-level children and the page.
pub(in crate::session) struct Lbrn2Written {
    pub(in crate::session) layer: NodeId,
    pub(in crate::session) children: Vec<NodeId>,
    pub(in crate::session) page: Page,
}

impl Lbrn2Plan {
    /// The anchor ids the content needs.
    pub(in crate::session) fn anchor_count(&self) -> usize {
        self.import
            .as_ref()
            .map_or(0, |import| DrawingNode::anchor_count(&import.nodes))
    }

    /// Writes the plan inside the caller's batch with the anchor ids `anchors`: the laser page
    /// with the machine's copy and the file's size, the content moved onto it as one new layer,
    /// and the operations in layer order with their members, numbers, options and Output.
    pub(in crate::session) fn write(
        &self,
        document: &Document,
        anchors: &[curvyo_document_core::AnchorId],
    ) -> Option<Lbrn2Written> {
        let import = self.import.as_ref()?;
        let manifest = curvyo_ui_core::manifest(curvyo_laser_core::PROCESS_ID)?;
        let workbench = manifest.workbench()?;
        let copy = write_copy(&ProfileCopy::of(&self.profile));
        let page = document
            .add_output_page(NewOutputPage {
                process: curvyo_laser_core::PROCESS_ID,
                label: workbench.label,
                profile: Some(&copy),
                work_area: DocumentSize::new(import.page[0], import.page[1]),
            })
            .ok()?;
        let manufacturing = page.kind.manufacturing()?;
        // A page an import creates has the Reference marks on (`specs/x0k2-continue-job` criterion 35).
        document
            .set_process_register(
                manufacturing,
                curvyo_laser_core::job::REFERENCE_MARKS_FIELD,
                Some(&serde_json::json!({ "on": true })),
                curvyo_document_core::REFERENCE_MARKS_ON_COMMIT_LABEL,
            )
            .ok()?;
        let mut nodes = import.nodes.clone();
        shift_nodes(&mut nodes, Vec2::new(page.origin.x, page.origin.y));
        let (layer, children) = document
            .insert_drawing(&self.layer_name, &nodes, anchors, &[])
            .ok()?;
        let mut leaves = Vec::new();
        leaf_ids(document, &nodes, &children, &mut leaves);
        for (index, op) in import.operations.iter().enumerate() {
            let kind = op.operation.kind?;
            let serde_json::Value::Object(settings) = op.operation.settings.to_value() else {
                return None;
            };
            let members: Vec<Vec<NodeId>> = op
                .leaves
                .iter()
                .filter_map(|leaf| leaves.get(*leaf).map(|id| vec![*id]))
                .collect();
            let new = NewOperation {
                kind: kind.as_str(),
                name: &op.operation.name,
                settings: Some(&settings),
            };
            let id = document
                .add_operation(manufacturing, &new, index, &members)
                .ok()?;
            if let serde_json::Value::Object(options) = op.operation.options.to_value(kind) {
                document.write_operation_options(id, &options).ok()?;
            }
            if !op.operation.output {
                document
                    .set_operation_switch(id, OperationSwitch::Output, false)
                    .ok()?;
            }
        }
        Some(Lbrn2Written {
            layer,
            children,
            page,
        })
    }
}

/// The ids of the leaves of `nodes` (written as `ids`) in document order, groups walked.
fn leaf_ids(document: &Document, nodes: &[DrawingNode], ids: &[NodeId], out: &mut Vec<NodeId>) {
    for (node, id) in nodes.iter().zip(ids) {
        match node {
            DrawingNode::Group { children, .. } => {
                leaf_ids(document, children, &document.children(Some(*id)), out);
            }
            _ => out.push(*id),
        }
    }
}

impl Session {
    /// The project `project` from the file `file_name` planned on the selected laser machine.
    pub(in crate::session) fn plan_lbrn2(
        &self,
        project: LbrnProject,
        file_name: &str,
    ) -> Lbrn2Plan {
        Lbrn2Plan {
            layer_name: curvyo_ui_core::import_layer_name(file_name),
            project,
            profile: self.initial_machine_profile(),
            import: None,
        }
    }

    /// Phase one for `project`: asks the host for the faces its texts need and says whether all
    /// are there.
    pub(in crate::session) fn lbrn2_faces_ready(&self, project: &LbrnProject) -> bool {
        let needs = lbrn2_faces_needed(project, self.fonts.faces());
        for &index in &needs.load {
            self.fonts.request(index);
        }
        let substitute = needs.substitute
            && self
                .fonts
                .fallback(curvyo_document_core::FontKind::Outline)
                .is_some();
        needs.ready(substitute)
    }

    /// Phase two: `plan` converted with the loaded faces for its machine.
    pub(in crate::session) fn convert_lbrn2(&self, plan: &mut Lbrn2Plan) {
        let substitute = self
            .fonts
            .fallback(curvyo_document_core::FontKind::Outline)
            .map(|(key, _)| key);
        let fonts = ImportFaces {
            faces: self.fonts.faces(),
            store: self.fonts.store(),
            substitute,
        };
        let machine = Lbrn2Machine {
            max_feed: plan.profile.values.max_feed,
            work_area: [plan.profile.work_area.width, plan.profile.work_area.height],
        };
        plan.import = Some(curvyo_ui_core::lbrn2_import(&plan.project, &fonts, machine));
    }
}
