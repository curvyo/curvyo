//! The host JSON of the page rows (`pages_json`).

use curvyo_document_core::{NodeId, Page};

use super::Session;

impl Session {
    /// The sketch facts of a sketch page's row (`specs/0099` criteria 10, 14, 16): its state, how
    /// many clones follow it and whether it has something to draw; `null` for other kinds.
    fn sketch_row_json(&self, page: &Page) -> serde_json::Value {
        let Some(state) = self.sketch_row_state(page) else {
            return serde_json::Value::Null;
        };
        let owner = self.document.page_sketch(&page.id);
        let usage = owner.map(|id| self.sketch_usage(id)).unwrap_or_default();
        serde_json::json!({
            "state": state,
            "clones": usage.clones,
            "pages": usage.pages,
            "drawable": owner.is_some_and(|id| self.sketch_has_geometry(id)),
        })
    }
    /// The slot where Add page puts the next page (`specs/7v46-add-page-plus` criteria 1 to 3,
    /// 17; ADR items 1 to 3): the rectangle `add_page_origin` gives for a page of the last page's
    /// size, among the pages `pages_json` draws, in mm and in screen pixels as a row of
    /// `pages_json`. `null` without a page, in a view-only document and while a page or object
    /// drag runs (UX notes §2: the plus returns at the release, in the new slot).
    #[must_use]
    pub fn add_page_slot_json(&self) -> String {
        if self.document.is_view_only() || self.page_drag.is_some() || self.select.drag_in_flight()
        {
            return "null".to_owned();
        }
        let pages = self
            .document_preview()
            .map_or_else(|| self.shown_pages(), |p| p.pages.clone());
        let Some(last) = pages.last() else {
            return "null".to_owned();
        };
        let size = last.size;
        let origin = curvyo_document_core::add_page_origin(&pages, size);
        let view = self.view();
        let (x, y) = view.document_to_screen(origin);
        serde_json::json!({
            "x": origin.x,
            "y": origin.y,
            "width": size.width.as_mm(),
            "height": size.height.as_mm(),
            "screenX": x,
            "screenY": y,
            "screenWidth": size.width.as_mm() * view.scale(),
            "screenHeight": size.height.as_mm() * view.scale(),
        })
        .to_string()
    }

    /// Shows the Add page slot whole (`specs/7v46-add-page-plus` criteria 5, 36; UX notes §2): a
    /// view change only, no history step. A slot that is on screen at least `min_width` x
    /// `min_height` px keeps the zoom (it is moved into view, zooming out only when it must);
    /// a smaller one is fitted as Fit page fits a page. `free_left` and `free_top` (CSS px from the
    /// canvas's top-left corner) keep the tool rail and the top toolbar clear.
    pub fn show_add_page_slot(
        &mut self,
        min_width: f64,
        min_height: f64,
        free_left: f64,
        free_top: f64,
    ) {
        let Ok(slot) = serde_json::from_str::<serde_json::Value>(&self.add_page_slot_json()) else {
            return;
        };
        let get = |key: &str| slot[key].as_f64();
        let (Some(x), Some(y), Some(w), Some(h), Some(sw), Some(sh)) = (
            get("x"),
            get("y"),
            get("width"),
            get("height"),
            get("screenWidth"),
            get("screenHeight"),
        ) else {
            return;
        };
        let min = curvyo_document_core::Point::new(x, y);
        let max = curvyo_document_core::Point::new(x + w, y + h);
        if sw >= min_width && sh >= min_height {
            self.viewport.show_area(min, max, free_left, free_top);
        } else {
            self.viewport.fit_area(min, max, free_left, free_top);
        }
    }

    /// Page rows and screen rectangles, formatted for the host.
    #[must_use]
    pub fn pages_json(&self) -> String {
        let active = self.active_page().id;
        let drop_target = self.row_drag_target();
        // The pages a move-only selection belongs to: semibold labels (`specs/0106` UX §2).
        let homes = self.home_page_ids();
        let pages = self
            .document_preview()
            .map_or_else(|| self.shown_pages(), |p| p.pages.clone());
        let rows:Vec<_>=pages.iter().map(|p| {
            let (x,y)=self.view().document_to_screen(p.origin);
            let chip = self.kind_chip(&p.kind);
            let sketch = self.sketch_row_json(p);
            // The Operations view toggle of a laser page's label (`specs/0111` criterion 15).
            let operations_view = p
                .kind
                .manufacturing()
                .filter(|&m| self.manufacturing_available(m))
                .map(|m| self.operations_view_pressed(m) && !self.toolpath_view_pressed(m));
            // The Toolpath view toggle of the same label (`specs/0029` criterion 8), exclusive with
            // the Operations view (UX P2).
            let toolpath_view = p
                .kind
                .manufacturing()
                .filter(|&m| self.manufacturing_available(m))
                .map(|m| self.toolpath_view_pressed(m));
            serde_json::json!({"operationsView":operations_view,"toolpathView":toolpath_view,"id":p.id,"name":p.name,"active":p.id==active,"frameOnly":self.frame_moves_alone(p),"kind":chip.kind,"kindWord":chip.word,"kindIcon":chip.icon,"kindOff":chip.off,"fixedSize":p.kind.fixed_size(),"manufacturing":p.kind.manufacturing().map(NodeId::full_id),"machine":self.machine_name_of(&p.kind),"size":curvyo_ui_core::format_size(p.size,self.display_unit()),"x":p.origin.x,"y":p.origin.y,"screenX":x,"screenY":y,"screenWidth":p.size.width.as_mm()*self.view().scale(),"screenHeight":p.size.height.as_mm()*self.view().scale(),"sketch":sketch,"dropTarget":drop_target==Some(p.id.as_str()),"home":homes.contains(&p.id),"cameFrom":self.document.page_came_from(&p.id).map(|r| curvyo_ui_core::library_index_text::came_from_text(&r))})
        }).collect();
        serde_json::to_string(&rows).unwrap_or_else(|_| "[]".to_owned())
    }
}
