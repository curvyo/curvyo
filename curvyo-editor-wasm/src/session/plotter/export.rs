//! Export job file of a plotter page (`specs/0159-cutting-plotter` criteria 6, 11, 13, 16, 70, 78, 86):
//! the Design Space SVG, HPGL, GPGL, DXF or `CutcutGo` G-code of the page's job under the laser export's name rule, refused while
//! an item lies outside the cut area or nothing runs.

use curvyo_cutter_core::{
    CutterValues, OutputFormat, design_space_sheet, write_cutcutgo, write_dxf, write_gpgl,
    write_hpgl, write_svg,
};

use super::super::Session;

/// A plotter job file for the save dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlotterExport {
    /// The file's text.
    pub text: String,
    /// The page's name, for the file name.
    pub page: String,
    /// The save dialog's file type ("Design Space SVG").
    pub file_type: &'static str,
    /// The extension without its dot.
    pub extension: &'static str,
}

impl Session {
    /// The job file of the active plotter page; `None` on another page, while an item lies
    /// outside the cut area or when nothing runs (criterion 6). Nothing is written to the
    /// project, so an export is no history step (UX C16).
    #[must_use]
    pub fn plotter_export(&self) -> Option<PlotterExport> {
        let page = self.active_plotter()?;
        let built = self.plotter_job(&page, super::job::JobBuild::Export);
        if !built.outside.is_empty() || built.job.is_empty() {
            return None;
        }
        let values = &page.copy.values;
        let format = values.output_format;
        // A Design Space job counts from the sheet's corner, the work area's margin around the
        // page (the 12 in mat of a Cricut; ADR 0098 decision 1).
        let size = page.page.size;
        let text = match format {
            OutputFormat::DesignSpaceSvg => write_svg(&built.job, design_space_sheet(size)),
            OutputFormat::Hpgl => write_hpgl(&built.job, size, values.origin, values.force),
            OutputFormat::Gpgl => write_gpgl(&built.job, size, values),
            OutputFormat::Dxf => write_dxf(&built.job, size),
            OutputFormat::CutcutGo => write_cutcutgo(&built.job, &page.page.name, values),
        };
        let file_type = file_type(values);
        Some(PlotterExport {
            text,
            page: page.page.name.clone(),
            file_type,
            extension: format.extension(),
        })
    }
}

/// The save dialog's file type of a page of `values` (`ux-notes.md` 22.3, 23): the GPGL maker's
/// word, "DXF R12", else the format's name.
pub(in crate::session) const fn file_type(values: &CutterValues) -> &'static str {
    match values.output_format {
        OutputFormat::Gpgl => values.gpgl.file_type(),
        OutputFormat::Dxf => "DXF R12",
        OutputFormat::CutcutGo => "CutcutGo G-code",
        format => format.label(),
    }
}
