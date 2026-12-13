//! The markers of the active CNC page's map warnings on the 2D canvas (`specs/0161-cnc-output`
//! criterion 110, `ux-notes.md` 24.3), in canvas CSS px.

use super::super::Session;

/// A warning's marker on the map (UX 24.3), in canvas CSS px.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct MaterialMarker {
    /// Its centre.
    pub x: f64,
    /// Its centre.
    pub y: f64,
    /// The check text (its tooltip).
    pub text: String,
    /// The move a press moves the slider to.
    #[serde(rename = "move")]
    pub move_index: usize,
}

impl Session {
    /// The warnings' markers while the Toolpath view and Material are on (criterion 110).
    #[must_use]
    pub fn cnc_material_markers(&self) -> Vec<MaterialMarker> {
        let Some(page) = self.active_cnc() else {
            return Vec::new();
        };
        if !self.toolpath_view_pressed(page.id) || !self.cnc_material_on(&page) {
            return Vec::new();
        }
        let view = self.held_cnc_job(&page);
        let (origin, height) = (page.page.origin, page.page.size.height.as_mm());
        let transform = self.view();
        self.cnc_material_warnings(&page, &view)
            .into_iter()
            .map(|(w, line)| {
                let (x, y) = transform.document_to_screen(curvyo_document_core::Point::new(
                    origin.x + w.at.x(),
                    origin.y + height - w.at.y(),
                ));
                MaterialMarker {
                    x,
                    y,
                    text: w.text(line),
                    move_index: w.move_index,
                }
            })
            .collect()
    }

    /// [`Session::cnc_material_markers`] as JSON (`[{"x", "y", "text", "move"}]`).
    #[must_use]
    pub fn cnc_material_markers_json(&self) -> String {
        serde_json::to_string(&self.cnc_material_markers()).unwrap_or_else(|_| "[]".to_owned())
    }
}
