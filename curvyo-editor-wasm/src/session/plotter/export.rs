//! Export job file of a plotter page (`specs/0159-cutting-plotter` criteria 6, 11, 13, 16, 70, 78, 86):
//! the Design Space SVG, HPGL, GPGL, DXF or `CutcutGo` G-code of the page's job under the laser export's name rule, refused while
//! an item lies outside the cut area or nothing runs.

use curvyo_cutter_core::{
    CutterValues, OutputFormat, design_space_sheet, plotter_job, plotter_machine,
};
use machine_formats_core::plotter::{
    UNITS_PER_MM, write_cutcutgo, write_design_space, write_dxf, write_gpgl, write_hpgl,
};

use super::super::Session;
use curvyo_connector_core::Dialect;

use super::super::output::{SendShape, SentJobFile};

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
            OutputFormat::DesignSpaceSvg => write_design_space(&plotter_job(
                &built.job,
                values,
                design_space_sheet(size),
                &page.page.name,
            )),
            OutputFormat::Hpgl => write_hpgl(
                &plotter_job(&built.job, values, size, &page.page.name),
                &plotter_machine(values),
            ),
            OutputFormat::Gpgl => write_gpgl(
                &plotter_job(&built.job, values, size, &page.page.name),
                &plotter_machine(values),
            ),
            OutputFormat::Dxf => write_dxf(&plotter_job(&built.job, values, size, &page.page.name)),
            OutputFormat::CutcutGo => write_cutcutgo(
                &plotter_job(&built.job, values, size, &page.page.name),
                &plotter_machine(values),
            ),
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

/// The dialect and mode a page writing `format` sends with (`specs/0159` criterion 96); `None`
/// for the formats that are not sent (Design Space, DXF).
pub(in crate::session) const fn send_shape(format: OutputFormat) -> Option<SendShape> {
    match format {
        OutputFormat::Hpgl => Some(SendShape {
            dialect: Dialect::Hpgl,
            mode: None,
        }),
        OutputFormat::Gpgl => Some(SendShape {
            dialect: Dialect::Gpgl,
            mode: None,
        }),
        // A knife on a GRBL board: the connector's spindle mode (laser mode off).
        OutputFormat::CutcutGo => Some(SendShape::SPINDLE),
        OutputFormat::DesignSpaceSvg | OutputFormat::Dxf => None,
    }
}

impl Session {
    /// The profile id, connector address and job shape of the active plotter page (criteria 92,
    /// 96): its own machine's record names an address and its format is sent; `None` on a
    /// built-in, a Design Space or DXF page and without an address.
    pub(in crate::session) fn plotter_connector(&self) -> Option<(String, String, SendShape)> {
        let page = self.active_plotter()?;
        let shape = send_shape(page.copy.values.output_format)?;
        let id = page.copy.id?;
        let record = self.manufacturing.plotter.find(&id)?;
        let address = record.values.connection.connector_address.trim().to_owned();
        (!address.is_empty()).then_some((id, address, shape))
    }

    /// The plotter step of the active page's job in µm, as its writer used it: HPGL's 25 µm, the
    /// machine's GP-GL step; `None` for `CutcutGo` (`specs/zxzg-machine-maintenance` MM14).
    fn plotter_step_um(&self) -> Option<u32> {
        let values = &self.active_plotter()?.copy.values;
        match values.output_format {
            OutputFormat::Hpgl => u32::try_from(1_000 / UNITS_PER_MM).ok(),
            OutputFormat::Gpgl => Some(u32::from(values.gpgl.step_um())),
            OutputFormat::CutcutGo | OutputFormat::DesignSpaceSvg | OutputFormat::Dxf => None,
        }
    }

    /// Send to machine on a plotter page (criterion 96): exactly the bytes Export job file
    /// writes, with the page's dialect and mode, for the connector of its machine; `None` without
    /// one, while Export is refused or while the connector drives another kind of machine
    /// (criterion 95). Nothing is written to the project.
    pub fn plotter_send_job(&mut self) -> Option<SentJobFile> {
        let (profile_id, address, shape) = self.plotter_connector()?;
        // Greyed for the pairing as on a laser page (`0125` S3), and for the connector's kind.
        if self.family_link_cause().is_some() || self.send_shape_cause(shape).is_some() {
            return None;
        }
        let step_um = self.plotter_step_um();
        let export = self.plotter_export()?;
        Some(SentJobFile {
            bytes: export.text.into_bytes(),
            name: export.page,
            profile_id,
            address,
            token: self.next_send_token(),
            shape,
            step_um,
            plan: None,
            map: None,
            tools: Vec::new(),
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
