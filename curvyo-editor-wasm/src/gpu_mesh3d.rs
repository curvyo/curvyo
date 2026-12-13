//! The CNC 3D preview panel on the GPU (`specs/0161-cnc-output` criteria 116, 119, `adrs.md`
//! CN47; `specs/aavx-cnc-3d-preview-panel` PV1, PV3): pipelines on the panel's `wgpu` device that
//! displace a fixed grid per tile from the height map's atlas, close the board with its walls,
//! draw the toolpath as lines and the tool as lit triangles.
//! Compiles for `wasm32` only, like `gpu.rs`.

use std::sync::Arc;

use wgpu::util::DeviceExt;

use curvyo_cnc_core::height_map::{TILE, atlas_layers, atlas_tile, vertices_per_side};

use crate::gpu_mesh3d_layout::{
    bind_layout, instance_layout, line_layout, tool_layout, wall_layout,
};
use crate::gpu_mesh3d_shader::MESH3D_SHADER;
use crate::gpu_pipeline::DEPTH_FORMAT;
use crate::session::{Frame3d, LineVertex, WallVertex};

/// The strides a tile is drawn at; 64 is the one quad.
const STRIDES: [u32; 7] = [1, 2, 4, 8, 16, 32, 64];
/// Tiles per atlas layer.
const PER_LAYER: usize = 1_024;

/// The scene uniform of the shader.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Scene {
    view_projection: [[f32; 4]; 4],
    light: [f32; 4],
    uncut: [f32; 4],
    shallow: [f32; 4],
    deep: [f32; 4],
    tool: [f32; 4],
    grid: [u32; 4],
    params: [f32; 4],
    board: [f32; 4],
}

/// A colour of the theme as the shader's `vec4`.
const fn rgb(r: u8, g: u8, b: u8) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
}

/// The atlas and what its bind group reads.
struct Atlas {
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    grid: (usize, usize, usize),
}

/// The 3D view's pipelines and buffers.
pub(crate) struct Mesh3d {
    surface: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
    tool: wgpu::RenderPipeline,
    walls: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    scene: wgpu::Buffer,
    /// Per stride, its index buffer and count.
    indices: Vec<(wgpu::Buffer, u32)>,
    atlas: Option<Atlas>,
    /// The toolpath's lines as last uploaded.
    line_buffer: Option<(Arc<[LineVertex]>, wgpu::Buffer)>,
    /// The board's walls as last uploaded.
    wall_buffer: Option<(Arc<[WallVertex]>, wgpu::Buffer)>,
}

fn grid_indices(stride: u32) -> Vec<u32> {
    #[allow(clippy::cast_possible_truncation)] // at most 65 per side
    let side = vertices_per_side(stride as usize) as u32;
    let mut out = Vec::new();
    for j in 0..side - 1 {
        for i in 0..side - 1 {
            let a = j * side + i;
            let (b, c) = (a + 1, a + side);
            out.extend_from_slice(&[a, b, c, b, c + 1, c]);
        }
    }
    out
}

/// Per stride, the index buffer of a tile's grid and its count.
fn tile_indices(device: &wgpu::Device) -> Vec<(wgpu::Buffer, u32)> {
    STRIDES
        .iter()
        .map(|&s| {
            let data = grid_indices(s);
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("curvyo 3d tile indices"),
                contents: bytemuck::cast_slice(&data),
                usage: wgpu::BufferUsages::INDEX,
            });
            #[allow(clippy::cast_possible_truncation)] // at most 24,576
            (buffer, data.len() as u32)
        })
        .collect()
}

/// The scene uniform's buffer.
fn scene_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("curvyo 3d scene"),
        size: std::mem::size_of::<Scene>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Mesh3d {
    /// The pipelines for a surface of `format` drawn at `sample_count`.
    pub(crate) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        sample_count: u32,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("curvyo 3d shader"),
            source: wgpu::ShaderSource::Wgsl(MESH3D_SHADER.into()),
        });
        let layout = bind_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("curvyo 3d pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |label: &str,
                    entry: (&str, &str),
                    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                    topology: wgpu::PrimitiveTopology,
                    compare: wgpu::CompareFunction| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(entry.0),
                    buffers,
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry.1),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology,
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(compare),
                    stencil: wgpu::StencilState::default(),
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
        };
        let (instance, line, tool) = (instance_layout(), line_layout(), tool_layout());
        let walls = make(
            "curvyo 3d walls",
            ("vs_wall", "fs_wall"),
            &[Some(wall_layout())],
            wgpu::PrimitiveTopology::TriangleList,
            wgpu::CompareFunction::Less,
        );
        let surface = make(
            "curvyo 3d surface",
            ("vs_surface", "fs_surface"),
            &[Some(instance)],
            wgpu::PrimitiveTopology::TriangleList,
            wgpu::CompareFunction::Less,
        );
        let lines = make(
            "curvyo 3d lines",
            ("vs_line", "fs_line"),
            &[Some(line)],
            wgpu::PrimitiveTopology::LineList,
            wgpu::CompareFunction::LessEqual,
        );
        let tool = make(
            "curvyo 3d tool",
            ("vs_tool", "fs_tool"),
            &[Some(tool)],
            wgpu::PrimitiveTopology::TriangleList,
            wgpu::CompareFunction::Less,
        );
        Self {
            surface,
            lines,
            tool,
            walls,
            layout,
            scene: scene_buffer(device),
            indices: tile_indices(device),
            atlas: None,
            line_buffer: None,
            wall_buffer: None,
        }
    }

    /// Frees the atlas and the buffers (a closed panel, criterion 11); the pipelines stay.
    pub(crate) fn release(&mut self) {
        self.atlas = None;
        self.line_buffer = None;
        self.wall_buffer = None;
    }

    /// A zeroed atlas for `frame`'s grid: 2,048 cells wide, as tall as its tiles need, at least
    /// two layers so WebGL makes it an array texture.
    fn new_atlas(&self, device: &wgpu::Device, frame: &Frame3d) -> Atlas {
        let tiles = frame.grid.tile_count();
        let rows = tiles.min(PER_LAYER).div_ceil(32);
        #[allow(clippy::cast_possible_truncation)] // within WebGL 2's texture limits
        let size = wgpu::Extent3d {
            width: (32 * TILE) as u32,
            height: (rows * TILE) as u32,
            depth_or_array_layers: atlas_layers(&frame.grid).max(2) as u32,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("curvyo height map atlas"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..wgpu::TextureViewDescriptor::default()
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("curvyo 3d bind group"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.scene.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
            ],
        });
        Atlas {
            texture,
            bind_group,
            grid: (frame.grid.cols(), frame.grid.rows(), tiles),
        }
    }

    /// Starts the atlas afresh when `frame` asks or its grid changed, then writes its changed
    /// tiles.
    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &Frame3d) {
        let grid = (
            frame.grid.cols(),
            frame.grid.rows(),
            frame.grid.tile_count(),
        );
        if frame.reset || self.atlas.as_ref().is_none_or(|a| a.grid != grid) {
            self.atlas = Some(self.new_atlas(device, frame));
        }
        let Some(atlas) = &self.atlas else {
            return;
        };
        for upload in &frame.uploads {
            let (layer, x, y) = atlas_tile(upload.tile);
            #[allow(clippy::cast_possible_truncation)] // within the atlas
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &atlas.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: x as u32,
                        y: y as u32,
                        z: layer as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&upload.cells),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some((TILE * 4) as u32),
                    rows_per_image: Some(TILE as u32),
                },
                wgpu::Extent3d {
                    width: TILE as u32,
                    height: TILE as u32,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    /// Uploads what changed in `frame` and records its draws into `pass`.
    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &Frame3d,
        pass: &mut wgpu::RenderPass<'_>,
    ) {
        self.upload(device, queue, frame);
        let Some(atlas) = &self.atlas else {
            return;
        };
        #[allow(clippy::cast_possible_truncation)] // the grid is far below 2^32
        let scene = Scene {
            view_projection: frame.view_projection,
            light: [-0.45, -0.55, 0.7, 0.0],
            // `--toolbar-bg`, `--depth-shallow`, `--depth-deep`, `--toolbar-icon`.
            uncut: rgb(0xDC, 0xDC, 0xE0),
            shallow: rgb(0xBC, 0xBC, 0xC0),
            deep: rgb(0x83, 0x83, 0x87),
            tool: rgb(0x3A, 0x3A, 0x3F),
            grid: [
                frame.grid.cols() as u32,
                frame.grid.rows() as u32,
                frame.grid.tiles_x() as u32,
                0,
            ],
            params: [
                frame.grid.cell_mm() as f32,
                frame.deepest,
                frame.px_per_mm,
                0.0,
            ],
            board: [
                frame.grid.origin().0 as f32,
                frame.grid.origin().1 as f32,
                frame.bottom,
                if frame.masked { 1.0 } else { 0.0 },
            ],
        };
        queue.write_buffer(&self.scene, 0, bytemuck::bytes_of(&scene));
        pass.set_bind_group(0, &atlas.bind_group, &[]);
        // The surface: one instanced draw per stride.
        let instances = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("curvyo 3d tiles"),
            contents: bytemuck::cast_slice(&frame.instances),
            usage: wgpu::BufferUsages::VERTEX,
        });
        pass.set_pipeline(&self.surface);
        pass.set_vertex_buffer(0, instances.slice(..));
        let mut start = 0;
        for (k, &stride) in STRIDES.iter().enumerate() {
            let end = start + frame.instances[start..].partition_point(|i| i[1] == stride);
            if end > start {
                let (buffer, count) = &self.indices[k];
                pass.set_index_buffer(buffer.slice(..), wgpu::IndexFormat::Uint32);
                #[allow(clippy::cast_possible_truncation)] // at most a few thousand tiles
                pass.draw_indexed(0..*count, 0, start as u32..end as u32);
            }
            start = end;
        }
        // The board's walls (PV3).
        if self
            .wall_buffer
            .as_ref()
            .is_none_or(|(walls, _)| !Arc::ptr_eq(walls, &frame.walls))
        {
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("curvyo 3d walls"),
                contents: bytemuck::cast_slice(&frame.walls),
                usage: wgpu::BufferUsages::VERTEX,
            });
            self.wall_buffer = Some((Arc::clone(&frame.walls), buffer));
        }
        if let Some((walls, buffer)) = &self.wall_buffer
            && !walls.is_empty()
        {
            pass.set_pipeline(&self.walls);
            pass.set_vertex_buffer(0, buffer.slice(..));
            #[allow(clippy::cast_possible_truncation)] // a board's walls fit a u32
            pass.draw(0..walls.len() as u32, 0..1);
        }
        // The toolpath and the work area's outline.
        if self
            .line_buffer
            .as_ref()
            .is_none_or(|(lines, _)| !Arc::ptr_eq(lines, &frame.lines))
        {
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("curvyo 3d lines"),
                contents: bytemuck::cast_slice(&frame.lines),
                usage: wgpu::BufferUsages::VERTEX,
            });
            self.line_buffer = Some((Arc::clone(&frame.lines), buffer));
        }
        if let Some((lines, buffer)) = &self.line_buffer {
            pass.set_pipeline(&self.lines);
            pass.set_vertex_buffer(0, buffer.slice(..));
            #[allow(clippy::cast_possible_truncation)] // a job's lines fit a u32
            pass.draw(0..lines.len() as u32, 0..1);
        }
        // The tool at the play position.
        if !frame.tool.is_empty() {
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("curvyo 3d tool"),
                contents: bytemuck::cast_slice(&frame.tool),
                usage: wgpu::BufferUsages::VERTEX,
            });
            pass.set_pipeline(&self.tool);
            pass.set_vertex_buffer(0, buffer.slice(..));
            #[allow(clippy::cast_possible_truncation)] // a few thousand vertices
            pass.draw(0..frame.tool.len() as u32, 0..1);
        }
    }
}
