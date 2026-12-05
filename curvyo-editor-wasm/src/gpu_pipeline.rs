//! The GPU pipeline's pieces: the draw-list shader, the vertex layout, the
//! per-frame screen transform, and the pipeline and multisampled target
//! built from them. Split out of `gpu.rs` so that file keeps the device,
//! surface and frame submission (`docs/technical-debt.md`, `Session` size
//! item). Compiles for `wasm32` only, like `gpu.rs`.

use curvyo_document_core::ViewTransform;
use curvyo_render_core::{CHECKER_A, CHECKER_B, CheckerGrid, RgbaColor};

use crate::gpu_shader::SHADER_SOURCE;
use crate::gpu_vertex::GpuVertex;

/// The CPU-computed per-frame mapping from document millimetres straight
/// to clip space — a document point's screen pixel position (via
/// [`ViewTransform`]) further mapped to `[-1, 1]` by the canvas's own
/// pixel size, folded into one scale-and-offset per axis so the vertex
/// shader does only a multiply-add (`specs/0002-path-node-editing/adrs.md`:
/// this is the view transform ADR 0011 §3 shares with `ui-core`,
/// applied once, uniformly, here rather than baked into any vertex).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct ScreenTransform {
    scale_x: f32,
    offset_x: f32,
    scale_y: f32,
    offset_y: f32,
    checker_phase: [f32; 2],
    checker_cell: f32,
    checker_pad: f32,
    checker_a: [f32; 4],
    checker_b: [f32; 4],
}

/// A draw-list colour as the shader's normalised `vec4`.
fn shader_colour(colour: RgbaColor) -> [f32; 4] {
    [
        f32::from(colour.r) / 255.0,
        f32::from(colour.g) / 255.0,
        f32::from(colour.b) / 255.0,
        f32::from(colour.a) / 255.0,
    ]
}

impl ScreenTransform {
    /// `css_width`/`css_height` are the canvas's CSS (layout) pixel size
    /// — *not* its backing-buffer resolution. The two differ whenever
    /// `devicePixelRatio` is not `1` (every modern `HiDPI` display): the clip-
    /// space fraction a document point maps to depends only on where it
    /// sits within the canvas's displayed box, so computing this ratio
    /// against the (possibly DPR-scaled) physical buffer size instead
    /// would be wrong by exactly a factor of the device pixel ratio.
    /// [`Gpu::prepare`] is the one caller, and it is the one place the
    /// physical-vs-CSS distinction is resolved — nothing downstream of
    /// this type needs to know about `devicePixelRatio` at all.
    ///
    /// The offset is now a fixed `-1`/`+1`, not derived from `view`'s
    /// origin: every vertex [`crate::gpu_vertex::to_gpu_vertex`] hands the GPU has already
    /// been shifted by that same origin in `f64`, so this uniform no
    /// longer needs to repeat that subtraction (`specs/0004-canvas-
    /// navigation-and-selection/adrs.md`: "the shader is unchanged; only
    /// the offset term changes").
    ///
    /// `grid` is where the document area's checkerboard cells are
    /// ([`curvyo_render_core::checker_grid`]); only a frame whose draw list has
    /// a checkerboard prefix reads it.
    pub(super) fn new(
        view: ViewTransform,
        css_width: f64,
        css_height: f64,
        grid: CheckerGrid,
    ) -> Self {
        let (width, height) = (css_width.max(1.0), css_height.max(1.0));
        let scale_x = 2.0 * view.scale() / width;
        let scale_y = -2.0 * view.scale() / height;
        let (phase_x, phase_y) = grid.phase();
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        Self {
            scale_x: scale_x as f32,
            offset_x: -1.0,
            scale_y: scale_y as f32,
            offset_y: 1.0,
            // The phase is below two cells, which is exact in an `f32`.
            checker_phase: [phase_x as f32, phase_y as f32],
            checker_cell: grid.cell as f32,
            checker_pad: 0.0,
            checker_a: shader_colour(CHECKER_A),
            checker_b: shader_colour(CHECKER_B),
        }
    }

    /// The transform for vertices relative to an anchor `dx`, `dy` mm from the view's origin
    /// (the perf build's `cache-vertices`, `gpu_vertex_upload.rs`); unchanged for `0, 0`.
    pub(super) fn shifted(mut self, dx: f64, dy: f64) -> Self {
        #[allow(clippy::cast_possible_truncation)]
        {
            self.offset_x += (dx * f64::from(self.scale_x)) as f32;
            self.offset_y += (dy * f64::from(self.scale_y)) as f32;
        }
        self
    }
}

/// The buffer/bind-group pair that feeds [`ScreenTransform`] to the vertex
/// shader, plus the layout the pipeline needs to match it. Split out of
/// [`Gpu::attach`] purely to keep that function under the `clippy::
/// too_many_lines` budget — these three objects have no life of their own
/// outside `attach`.
pub(super) struct TransformResources {
    pub(super) buffer: wgpu::Buffer,
    pub(super) bind_group_layout: wgpu::BindGroupLayout,
    pub(super) bind_group: wgpu::BindGroup,
}

pub(super) fn create_transform_resources(device: &wgpu::Device) -> TransformResources {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("curvyo screen transform"),
        size: std::mem::size_of::<ScreenTransform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("curvyo transform layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("curvyo transform bind group"),
        layout: &bind_group_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });

    TransformResources {
        buffer,
        bind_group_layout,
        bind_group,
    }
}

/// The depth attachment's format: 24 bits keep a hundred thousand layers apart
/// ([`curvyo_render_core::DrawList::vertex_depths`]) and the 8 stencil bits hold the nesting depth
/// of clip groups (ADR 0109 §4; core in WebGPU and WebGL2).
pub(super) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24PlusStencil8;

/// The stencil rule of everything drawn inside clip groups: a pixel passes where the stencil
/// equals the reference, the depth of the clip groups open at that point of the list (0 outside
/// any). Nothing is written.
pub(super) fn stencil_inside() -> wgpu::StencilState {
    let face = wgpu::StencilFaceState {
        compare: wgpu::CompareFunction::Equal,
        fail_op: wgpu::StencilOperation::Keep,
        depth_fail_op: wgpu::StencilOperation::Keep,
        pass_op: wgpu::StencilOperation::Keep,
    };
    wgpu::StencilState {
        front: face,
        back: face,
        read_mask: 0xff,
        write_mask: 0,
    }
}

/// The stencil rule of a clip's fill: where the stencil equals the reference, `op` (increment at a
/// clip group's start, decrement at its end).
fn stencil_clip(op: wgpu::StencilOperation) -> wgpu::StencilState {
    let face = wgpu::StencilFaceState {
        compare: wgpu::CompareFunction::Equal,
        fail_op: wgpu::StencilOperation::Keep,
        depth_fail_op: wgpu::StencilOperation::Keep,
        pass_op: op,
    };
    wgpu::StencilState {
        front: face,
        back: face,
        read_mask: 0xff,
        write_mask: 0xff,
    }
}

/// What a pipeline draws: how it treats depth and which fragment entry point
/// colours its pixels.
#[derive(Clone, Copy)]
pub(super) enum PipelineKind {
    /// Artwork: a vertex of layer `k` passes only where nothing of its layer
    /// or a later one was written, and writes its depth. A pixel is therefore
    /// painted at most once per layer (single coverage), and later layers
    /// still paint over earlier ones.
    Artwork,
    /// The checkerboard prefix of the document area: the artwork depth rule,
    /// coloured by the checkerboard shader instead of the vertex colour.
    Checker,
    /// Overlay (editor decorations): always passes, never writes, so
    /// translucent glyphs blend in list order as they always did.
    Overlay,
    /// A clip group's start: its clip's fill adds one to the stencil where it is inside every
    /// clip group open around it; no colour, no depth (ADR 0109 §4).
    ClipAdd,
    /// A clip group's end: the same fill takes the one off again.
    ClipRemove,
}

impl PipelineKind {
    fn depth_rule(self) -> (bool, wgpu::CompareFunction) {
        match self {
            Self::Artwork | Self::Checker => (true, wgpu::CompareFunction::Less),
            Self::Overlay | Self::ClipAdd | Self::ClipRemove => {
                (false, wgpu::CompareFunction::Always)
            }
        }
    }

    fn stencil(self) -> wgpu::StencilState {
        match self {
            Self::Artwork | Self::Checker => stencil_inside(),
            Self::Overlay => wgpu::StencilState::default(),
            Self::ClipAdd => stencil_clip(wgpu::StencilOperation::IncrementClamp),
            Self::ClipRemove => stencil_clip(wgpu::StencilOperation::DecrementClamp),
        }
    }

    const fn colour_writes(self) -> wgpu::ColorWrites {
        match self {
            Self::ClipAdd | Self::ClipRemove => wgpu::ColorWrites::empty(),
            Self::Artwork | Self::Checker | Self::Overlay => wgpu::ColorWrites::ALL,
        }
    }

    const fn fragment_entry(self) -> &'static str {
        match self {
            Self::Artwork | Self::Overlay | Self::ClipAdd | Self::ClipRemove => "fs_main",
            Self::Checker => "fs_checker",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Artwork => "curvyo artwork pipeline",
            Self::Checker => "curvyo checkerboard pipeline",
            Self::Overlay => "curvyo overlay pipeline",
            Self::ClipAdd => "curvyo clip start pipeline",
            Self::ClipRemove => "curvyo clip end pipeline",
        }
    }
}

/// The layout of [`GpuVertex`]: position, colour, layer depth.
fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x2,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 8,
                shader_location: 1,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32,
                offset: 24,
                shader_location: 2,
            },
        ],
    }
}

/// The layout of vertex buffer 1: per vertex `(u, v, first stop, signed count)`
/// (`curvyo_render_core::DrawList::gradient_attributes`, ADR 0067 §2).
fn gradient_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<[f32; 4]>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 0,
            shader_location: 3,
        }],
    }
}

/// Builds a render pipeline for the draw-list triangle list, transformed by
/// the `transform_bind_group_layout` uniform and reading the stop table of
/// `stop_table_layout`, targeting `surface_format`, as the `kind` of pipeline.
/// Split out of [`Gpu::attach`] for the same `clippy::too_many_lines` reason as
/// [`create_transform_resources`].
pub(super) fn create_pipeline(
    device: &wgpu::Device,
    transform_bind_group_layout: &wgpu::BindGroupLayout,
    stop_table_layout: &wgpu::BindGroupLayout,
    surface_format: wgpu::TextureFormat,
    sample_count: u32,
    kind: PipelineKind,
) -> wgpu::RenderPipeline {
    let (depth_write_enabled, depth_compare) = kind.depth_rule();
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("curvyo draw-list shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER_SOURCE.into()),
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("curvyo pipeline layout"),
        bind_group_layouts: &[Some(transform_bind_group_layout), Some(stop_table_layout)],
        immediate_size: 0,
    });

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(kind.label()),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[Some(vertex_layout()), Some(gradient_layout())],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(kind.fragment_entry()),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: kind.colour_writes(),
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(depth_write_enabled),
            depth_compare: Some(depth_compare),
            stencil: kind.stencil(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: sample_count,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        multiview_mask: None,
        cache: None,
    })
}

/// (Re)creates the offscreen multisampled color target
/// [`Gpu::draw`] draws into when `sample_count > 1` — must be called
/// after every [`wgpu::Surface::configure`] that changes `config.width`/
/// `height`, since the two textures must match size exactly. `None` when
/// `sample_count` is `1`: `wgpu` refuses a "multisampled" texture with a
/// sample count of `1`, and there is nothing to resolve from in that
/// case anyway — [`Gpu::draw`] renders directly into the surface
/// texture instead (see [`choose_sample_count`]'s own doc comment).
pub(super) fn create_msaa_view(
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
    sample_count: u32,
) -> Option<wgpu::TextureView> {
    if sample_count <= 1 {
        return None;
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("curvyo msaa color target"),
        size: wgpu::Extent3d {
            width: config.width.max(1),
            height: config.height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format: config.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    Some(texture.create_view(&wgpu::TextureViewDescriptor::default()))
}

/// (Re)creates the depth attachment for the current surface size, with the
/// same sample count as the color target (a render pass refuses a mismatch).
/// Must be called wherever [`create_msaa_view`] is. Roughly doubles the
/// render target memory (`docs/technical-debt.md`, "MSAA x `HiDPI` memory").
pub(super) fn create_depth_view(
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
    sample_count: u32,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("curvyo depth target"),
        size: wgpu::Extent3d {
            width: config.width.max(1),
            height: config.height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: sample_count.max(1),
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
