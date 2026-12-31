//! The session state of the active laser page's output (`specs/0029-laser-job-preview-and-output`;
//! ADR 0064 §9 to §11, ADR 0065): the job built from the page, its caches, the Toolpath view, the
//! play bar, the exports not yet saved.

mod addon_send;
mod commands;
mod cut_keys;
pub(in crate::session) mod effect_cache;
mod entry_ring;
mod export;
mod family_group;
mod fixture_blocks;
mod fixture_pick;
mod focus;
mod frame;
mod gate_facts;
mod input;
pub(in crate::session) use input::select_id;
pub(in crate::session) mod held_job;
pub(in crate::session) mod held_toolpath;
mod job_cache;
mod job_reference_markers;
mod leaf_burn;
mod leaf_geometry;
pub(in crate::session) mod operation_outputs;
mod output_lines;
mod page_leaves;
mod page_points;
pub(in crate::session) use leaf_geometry::leaf_geometry;
pub(in crate::session) use page_leaves::page_maps;
mod pane_picture;
mod pixels;
mod play;
mod raster_picture;
mod raster_view;
mod reference_marks;
pub(in crate::session) mod reference_marks_canvas;
mod send;
mod send_shape;
mod start_point;
mod tab_facts;
#[cfg(test)]
mod tests;
mod toolpath;
mod user_origin;
pub(in crate::session) mod view_json;

use std::collections::HashSet;

use curvyo_document_core::NodeId;

pub(in crate::session) use addon_send::ConnectorAddons;
pub(in crate::session) use cut_keys::CutKey;
pub use export::ExportedJob;
pub use fixture_pick::FixtureOutputView;
pub(in crate::session) use frame::FrameView;
#[cfg(target_arch = "wasm32")]
pub use frame::shape_of;
pub(in crate::session) use job_cache::PageJob;
pub(in crate::session) use page_points::{PointList, ShownPoint, eye_key};
pub(in crate::session) use play::PLAY_WHOLE_MS;
pub use play::PlayView;
pub use send::{SendView, SentJobFile, send_notice};
pub use send_shape::SendShape;
pub use tab_facts::RowRunView;
pub(in crate::session) use toolpath::shifted;
pub(in crate::session) use view_json::STALE_TIME;
pub use view_json::{NumbersLineView, OutputGroupView};

/// What the session keeps for the output group and the Toolpath view: the job and geometry caches,
/// the pressed Toolpath views, the play position and the exported jobs not yet saved.
#[derive(Debug, Default)]
pub(in crate::session) struct OutputState {
    /// The active laser page's job (`job_cache.rs`).
    job: job_cache::JobCache,
    /// The page-mm geometry of the output leaves (`input.rs`).
    geometry: input::GeometryCache,
    /// The working images of the output's image leaves (`pixels.rs`).
    pixels: pixels::PixelCache,
    /// The dot pictures of the raster items (`raster_view.rs`).
    raster: raster_view::RasterCache,
    /// The laser pages whose Toolpath view is pressed: session state, never saved.
    toolpath: HashSet<NodeId>,
    /// The toolpath's draw caches (`toolpath.rs`).
    draw: toolpath::DrawCache,
    /// A family page's Toolpath view as held (`held_toolpath.rs`).
    held_toolpath: std::cell::RefCell<Option<std::sync::Arc<held_toolpath::HeldToolpath>>>,
    /// The play bar (`play.rs`).
    play: play::PlayState,
    /// The jobs handed out for saving, by token (`export.rs`).
    exports: export::Exports,
    /// The one pending send and the link to the connector (`send.rs`).
    send: send::SendState,
    /// The last refusal of the outputs operations switch (`operation_outputs.rs`).
    refusals: operation_outputs::RefusalCache,
    /// The points whose eye is on (`page_points.rs`); session state, never saved.
    pub(in crate::session) shown_points: std::collections::HashSet<ShownPoint>,
    /// The work offset each machine profile record last reported, in the job file's µm
    /// (`adrs.md` P3); session state, never saved. A profile that never reported one is absent.
    pub(in crate::session) work_offsets:
        std::collections::HashMap<String, curvyo_laser_core::job::PointUm>,
    /// The head ring of a running frame (`frame.rs`); session state, never saved.
    frame_head: Option<frame::FrameHead>,
    /// This page's frame runs (`frame.rs`, `set_frame_running`); session state, never saved.
    frame_running: bool,
    /// The target ring of a go to point (`focus.rs`); session state, never saved.
    focus_ring: Option<frame::FrameHead>,
    /// The Continue job's entry ring (`entry_ring.rs`); session state, never saved.
    entry_ring: Option<entry_ring::EntryRing>,
    /// The Continue job's reference markers (`job_reference_markers.rs`); session state, never saved.
    job_reference_markers: job_reference_markers::Markers,
}
