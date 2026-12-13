//! The commands of a CNC page's stock (`specs/5mrn-cnc-stock-on-canvas` criteria 1 to 3, 5 and 8,
//! `adrs.md` ST2, ST5): when the Stock toggle shows, Convert to stock, Release stock and the two
//! fields of the Style tab's Stock block, each one step.

use curvyo_cnc_core::{
    LEGACY_STOCK_FIELD, MIN_THICKNESS_MM, STOCK_OBJECT_FIELD, StockRegister, typed_into_bed,
    typed_thickness,
};
use curvyo_document_core::{Length, MovePlan, MoveTarget, NodeId, ObjectSnapshot};
use curvyo_ui_core::{Reach, object_bounds};
use serde_json::{Value, json};

use super::super::{Session, Tool};
use super::CncPage;

const CONVERT_LABEL: &str = "convert_to_stock";
const RELEASE_LABEL: &str = "release_stock";
const THICKNESS_LABEL: &str = "edit_stock_thickness";
const INTO_BED_LABEL: &str = "edit_stock_into_bed";

/// How the Select bar's Stock toggle and the context-menu item show (criterion 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum StockToggle {
    /// Not in the tree: not one closed path or primitive on a CNC page.
    Hidden,
    /// One closed path or primitive that is not the stock: a press converts it.
    Off,
    /// The stock itself: a press releases it.
    Pressed,
}

impl StockToggle {
    /// The code the host reads: `hidden`, `off` or `pressed`.
    #[must_use]
    pub(in crate::session) const fn code(self) -> &'static str {
        match self {
            Self::Hidden => "hidden",
            Self::Off => "off",
            Self::Pressed => "pressed",
        }
    }
}

/// Whether `object` is a shape that can be the stock: one closed outline of a path or a primitive
/// (criterion 1; a compound path is not offered for now).
fn convertible(object: &ObjectSnapshot) -> bool {
    match object {
        ObjectSnapshot::Path(path) => path.closed && path.extra_subpaths.is_empty(),
        ObjectSnapshot::Primitive(primitive) => {
            curvyo_document_core::drawing_outline_of_rotated(&primitive.shape, primitive.rotation)
                .closed
        }
        _ => false,
    }
}

impl Session {
    /// The Stock toggle's state for the current selection (criterion 1).
    #[must_use]
    pub(in crate::session) fn stock_toggle(&self) -> StockToggle {
        self.stock_target()
            .map_or(StockToggle::Hidden, |(page, node)| {
                let current = self.cnc_page_stock(page.id).map(|s| s.node);
                if current == Some(node) {
                    StockToggle::Pressed
                } else {
                    StockToggle::Off
                }
            })
    }

    /// The Stock toggle's state as the host reads it: `hidden`, `off` or `pressed`.
    #[must_use]
    pub fn stock_toggle_code(&self) -> &'static str {
        self.stock_toggle().code()
    }

    /// The active CNC page and the one selected object the toggle acts on, `None` when it is
    /// hidden.
    fn stock_target(&self) -> Option<(CncPage, NodeId)> {
        if self.tool != Tool::Select {
            return None;
        }
        let page = self.active_cnc()?;
        let [node] = self.selection.ids() else {
            return None;
        };
        let read = self.document_read();
        if read.guides.contains(node) || self.document.clone_links().contains_key(node) {
            return None;
        }
        let object = read.leaves.iter().find(|o| o.id() == *node)?;
        let on_page = self.page_membership().is_member(
            &page.page,
            *node,
            object_bounds(object),
            Reach::Touches,
        );
        (on_page && convertible(object)).then_some((page, *node))
    }

    /// The toggle's press: Convert to stock, or Release stock on the stock (criteria 2, 8).
    /// Whether anything was written.
    pub fn toggle_stock(&mut self) -> bool {
        match self.stock_toggle() {
            StockToggle::Hidden => false,
            StockToggle::Off => self.convert_to_stock(),
            StockToggle::Pressed => self.release_stock(),
        }
    }

    /// Convert to stock (criteria 2, 3, ST2): in one step the selected object becomes the page's
    /// stock, leaves every operation's members and goes to the back of its layer, out of any
    /// group; a previous stock becomes a plain object where it is. Its style is kept untouched,
    /// for Release.
    fn convert_to_stock(&mut self) -> bool {
        let Some((page, node)) = self.stock_target() else {
            return false;
        };
        let value = StockRegister::new(node.to_text()).write();
        let layer = {
            let outermost = self
                .document
                .ancestor_groups(node)
                .last()
                .copied()
                .unwrap_or(node);
            self.document.parent_node(outermost)
        };
        let at_back = self.document.children(layer).first() == Some(&node);
        self.recording(|this| {
            this.document.batch(CONVERT_LABEL, |doc| {
                for op in &page.operations {
                    let _ = doc.set_operation_members(op.id, &[vec![node]], false);
                }
                if !at_back {
                    let _ = doc.move_nodes(&MovePlan {
                        nodes: vec![node],
                        target: MoveTarget::BackOf(layer),
                    });
                }
                // An old record an older build wrote goes too, so no open turns it into a stock
                // again (review 5).
                let _ = doc.set_process_register(page.id, LEGACY_STOCK_FIELD, None, CONVERT_LABEL);
                doc.set_process_register(page.id, STOCK_OBJECT_FIELD, Some(&value), CONVERT_LABEL)
                    .unwrap_or(false)
            })
        })
    }

    /// Release stock (criterion 8): the page has no stock; the object stays where it is, a plain
    /// object in no operation. One step.
    fn release_stock(&mut self) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        self.recording(|this| {
            this.document.batch(RELEASE_LABEL, |doc| {
                // An old record goes too: a later open would turn it into a stock (review 5).
                let old = doc
                    .set_process_register(page.id, LEGACY_STOCK_FIELD, None, RELEASE_LABEL)
                    .unwrap_or(false);
                doc.set_process_register(page.id, STOCK_OBJECT_FIELD, None, RELEASE_LABEL)
                    .unwrap_or(false)
                    || old
            })
        })
    }

    /// The selected stock's register, when the selection is the stock alone.
    fn selected_stock(&self) -> Option<(CncPage, StockRegister)> {
        if self.stock_toggle() != StockToggle::Pressed {
            return None;
        }
        let page = self.active_cnc()?;
        let m = self.document.manufacturing(page.id)?;
        let read = super::stock::page_register(&m, &page)?;
        Some((page, read.register))
    }

    /// The Style tab's Stock block (criterion 5): `null` unless the stock alone is selected;
    /// else Thickness and Into the bed with the ranges of their bars.
    #[must_use]
    pub fn stock_style_json(&self) -> String {
        let Some((page, register)) = self.selected_stock() else {
            return "null".to_owned();
        };
        json!({
            "thickness": register.thickness.as_mm(),
            "thicknessMin": MIN_THICKNESS_MM,
            "thicknessMax": page.copy.values.z_travel.as_mm(),
            "intoBed": register.into_bed.as_mm(),
            "intoBedMax": curvyo_cnc_core::MAX_INTO_BED_MM,
        })
        .to_string()
    }

    /// Thickness of the selected stock to the typed `text`, one step "Edit thickness" (criterion 5).
    ///
    /// # Errors
    /// "Thickness is 0.1 to 80 mm." for a value out of range; nothing is written.
    pub fn edit_stock_thickness(&mut self, text: &str) -> Result<bool, String> {
        let (page, register) = self.selected_stock().ok_or_else(String::new)?;
        let thickness = typed_thickness(text, page.copy.values.z_travel)?;
        Ok(self.write_stock_values(
            &page,
            &register,
            thickness,
            register.into_bed,
            THICKNESS_LABEL,
        ))
    }

    /// Into the bed of the selected stock to the typed `text`, one step "Edit into the bed".
    ///
    /// # Errors
    /// "Into the bed is 0 to 2.0 mm." for a value out of range; nothing is written.
    pub fn edit_stock_into_bed(&mut self, text: &str) -> Result<bool, String> {
        let (page, register) = self.selected_stock().ok_or_else(String::new)?;
        let into_bed = typed_into_bed(text)?;
        Ok(self.write_stock_values(
            &page,
            &register,
            register.thickness,
            into_bed,
            INTO_BED_LABEL,
        ))
    }

    /// Writes the register with `thickness` and `into_bed`: a register touches no node, so the
    /// drawing read is kept (`0161` criterion 131).
    fn write_stock_values(
        &mut self,
        page: &CncPage,
        register: &StockRegister,
        thickness: Length,
        into_bed: Length,
        label: &str,
    ) -> bool {
        let edited = StockRegister {
            node: register.node.clone(),
            thickness,
            into_bed,
        };
        if edited == *register {
            return false;
        }
        let value: Value = edited.write();
        let id = page.id;
        self.recording(|this| {
            this.keeping_read(|this| {
                this.document
                    .set_process_register(id, STOCK_OBJECT_FIELD, Some(&value), label)
                    .unwrap_or(false)
            })
        })
    }
}
