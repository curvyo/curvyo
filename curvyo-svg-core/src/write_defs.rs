//! The `<defs>` of a written file (`specs/0024-svg-import-export` criterion 53, `0124` criterion
//! 13, `0067-clipping` criterion 21): every marker, gradient and clip path the elements reference,
//! in first-use order.

use crate::export::{ExportClip, MarkerShape};
use crate::write::{MarkerDef, Writer, hex};

impl Writer<'_> {
    /// The `<defs>` element, when anything is referenced.
    pub(crate) fn defs(&mut self) {
        if self.ids.markers.is_empty() && self.ids.gradients.is_empty() && self.ids.clips.is_empty()
        {
            return;
        }
        self.indent(1);
        self.out.push_str("<defs>\n");
        let ids = self.ids;
        for (i, def) in ids.markers.iter().enumerate() {
            self.marker(i, def);
        }
        for (i, (gradient, element)) in ids.gradients.iter().enumerate() {
            self.gradient(&format!("gradient-{}", i + 1), gradient, *element);
        }
        for clip in &ids.clips {
            self.clip_path(clip);
        }
        self.indent(1);
        self.out.push_str("</defs>\n");
    }

    /// The `i`-th marker definition (`marker1` the first).
    fn marker(&mut self, i: usize, def: &MarkerDef) {
        self.indent(2);
        self.out.push_str("<marker");
        self.attr("id", &format!("marker{}", i + 1));
        self.attr("markerUnits", "strokeWidth");
        self.attr("orient", "auto");
        self.attr("overflow", "visible");
        let (size, view) = match def.shape {
            MarkerShape::Arrow => (("4", "3"), "-2 -1.5 4 3"),
            MarkerShape::Dot => (("3", "3"), "-1.5 -1.5 3 3"),
        };
        self.attr("markerWidth", size.0);
        self.attr("markerHeight", size.1);
        self.attr("viewBox", view);
        self.attr("refX", "0");
        self.attr("refY", "0");
        self.out.push_str(">\n");
        self.indent(3);
        match (def.shape, def.reversed) {
            (MarkerShape::Arrow, false) => {
                self.out.push_str("<path");
                self.attr("d", "M -2 -1.5 L 2 0 L -2 1.5 Z");
            }
            (MarkerShape::Arrow, true) => {
                self.out.push_str("<path");
                self.attr("d", "M 2 -1.5 L -2 0 L 2 1.5 Z");
            }
            (MarkerShape::Dot, _) => {
                self.out.push_str("<circle");
                self.attr("cx", "0");
                self.attr("cy", "0");
                self.attr("r", "1.5");
            }
        }
        self.attr("fill", &hex(def.rgb));
        if def.opacity < 1.0 {
            self.attr_exact("fill-opacity", def.opacity);
        }
        self.attr("stroke", "none");
        self.out.push_str("/>\n");
        self.indent(2);
        self.out.push_str("</marker>\n");
    }

    /// The clip of one clip group: one path, no style, nonzero (ADR 0109 §8).
    fn clip_path(&mut self, clip: &ExportClip) {
        self.indent(2);
        self.out.push_str("<clipPath");
        self.attr_name("id", &clip.id);
        self.attr("clipPathUnits", "userSpaceOnUse");
        self.out.push_str(">\n");
        self.indent(3);
        self.out.push_str("<path d=\"");
        crate::write_leaf::path_data(&clip.path, &mut self.out);
        self.out.push_str("\"/>\n");
        self.indent(2);
        self.out.push_str("</clipPath>\n");
    }
}
