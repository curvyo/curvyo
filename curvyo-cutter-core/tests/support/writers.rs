//! The writers of `machine-formats-core` called through the builder's conversion, as the app
//! calls them.

#![allow(dead_code)] // each test file that loads this module uses some of them

use curvyo_cutter_core::{CutterJob, CutterValues, plotter_job, plotter_machine};
use curvyo_document_core::DocumentSize;

/// The HPGL of `job` on a page of `size` for the machine `values` describes.
pub fn hpgl(job: &CutterJob, size: DocumentSize, values: &CutterValues) -> String {
    machine_formats_core::plotter::write_hpgl(
        &plotter_job(job, values, size, "page"),
        &plotter_machine(values),
    )
}

/// The GP-GL of `job` on a page of `size` for the machine `values` describes.
pub fn gpgl(job: &CutterJob, size: DocumentSize, values: &CutterValues) -> String {
    machine_formats_core::plotter::write_gpgl(
        &plotter_job(job, values, size, "page"),
        &plotter_machine(values),
    )
}

/// The DXF of `job` on a page of `size` for the machine `values` describes.
pub fn dxf(job: &CutterJob, size: DocumentSize, values: &CutterValues) -> String {
    machine_formats_core::plotter::write_dxf(&plotter_job(job, values, size, "page"))
}

/// The Design Space SVG of `job` on a sheet of `sheet` size for the machine `values` describes.
pub fn design_space(job: &CutterJob, sheet: DocumentSize, values: &CutterValues) -> String {
    machine_formats_core::plotter::write_design_space(&plotter_job(job, values, sheet, "page"))
}
