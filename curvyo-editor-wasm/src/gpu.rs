//! Owns the `wgpu` device/surface and GPU submission (ADR 0001 §3, §4):
//! the one piece of this crate that is not plain, host-independent Rust,
//! and therefore the one piece `cargo test` cannot exercise. Takes
//! [`curvyo_render_core::DrawList`] in, submits triangles out — no
//! editing logic lives here, matching this crate's one job.
//!
//! `wgpu` is a `wasm32`-only dependency (`Cargo.toml`): this whole module
//! only compiles for that target, so `cargo test`/`cargo clippy` on the
//! host never needs a GPU driver.

use curvyo_document_core::ViewTransform;
use curvyo_render_core::{DrawList, checker_grid};
use wasm_bindgen::JsValue;
use web_sys::HtmlCanvasElement;

use crate::gpu_gradient_buffer::GradientAttributes;
use crate::gpu_images::{GpuImages, ImageDraws};
use crate::gpu_info::describe;
use crate::gpu_mesh3d::Mesh3d;
use crate::gpu_pipeline::{
    DEPTH_FORMAT, PipelineKind, ScreenTransform, TransformResources, create_depth_view,
    create_msaa_view, create_pipeline, create_transform_resources,
};
use crate::gpu_stops::{StopTable, create_stop_table_layout};
use crate::gpu_variant::{GpuVariant, current as current_variant};
use crate::gpu_vertex_upload::VertexUpload;
use crate::session::FrameImages;

/// `--pasteboard-bg` (`docs/design-system.md`): cleared behind every frame's
/// geometry. The document rectangle in `--canvas-bg` is the bottom artwork
/// layer of the draw list (`curvyo_render_core::build_document_area`), so the
/// clear colour is what shows outside the document edge. One value, owned by
/// `curvyo-render-core`'s theme.
#[allow(clippy::cast_lossless)]
const CLEAR_COLOUR: wgpu::Color = wgpu::Color {
    r: curvyo_render_core::PASTEBOARD_BG.r as f64 / 255.0,
    g: curvyo_render_core::PASTEBOARD_BG.g as f64 / 255.0,
    b: curvyo_render_core::PASTEBOARD_BG.b as f64 / 255.0,
    a: 1.0,
};

/// The multisample count every draw-list triangle (node glyphs, handle
/// lines and every `lyon`-tessellated stroke are flat-colored polygon
/// edges with no AA of their own) is rendered at, in descending order of
/// preference — [`choose_sample_count`] picks the first one the
/// adapter's own surface format actually supports
/// (`TextureFormatFeatureFlags::supported_sample_counts`), rather than
/// assuming one. WebGL2 itself guarantees at least 4x (the spec's
/// `MAX_SAMPLES` floor), but 8x is backend/driver-dependent — some
/// downlevel GL stacks cap lower. `1` (no MSAA) is the last resort and
/// is handled as a genuinely different code path ([`Gpu::draw`] skips
/// the offscreen multisampled target entirely when `sample_count == 1`,
/// since `wgpu` refuses a multisampled texture with `sample_count: 1`).
///
/// 4x was this slice's first fix (a real improvement over the previous
/// `count: 1` bug — no multisampling at all — which is what made some
/// axis-aligned strokes outright invisible). 8x is this one's: a real,
/// if smaller, further improvement when the adapter supports it, because
/// MSAA only resolves *edge coverage* at a fixed number of sample
/// positions per pixel — it has a ceiling this crate's technique cannot
/// cross no matter the count (and 8 is the practical ceiling for this
/// `wgpu`/GL stack specifically, not just this slice's own choice — see
/// the `WebGPU note` below). Inkscape's Cairo backend uses an analytic/
/// coverage-based software rasterizer, computed on a much finer subpixel
/// grid than any fixed sample count — not literally unlimited, but far
/// more coverage levels than 8x MSAA samples — which is why it stays
/// visibly crisper even at the same logical line width; matching that
/// exactly would mean a different rendering technique (supersampling, or
/// a shader-side analytic/distance-based edge fringe — both named, with
/// their trade-offs, in `docs/technical-debt.md`), which is a follow-up
/// story, not this fix.
///
/// **WebGPU note:** this crate's `wgpu::Instance` only requests
/// `Backends::GL` today, so this 8x finding is specific to that backend/
/// adapter. The WebGPU spec itself guarantees only `sampleCount` 1 and 4
/// everywhere; anything above 4x is adapter-optional, gated behind the
/// `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` feature. Adding
/// `Backends::BROWSER_WEBGPU` as a target later needs this reconsidered —
/// either cap the preference list at 4x on that backend, or request
/// `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` explicitly in
/// `request_device` and keep querying as today — not assumed to keep
/// working unexamined.
const PREFERRED_SAMPLE_COUNTS: [u32; 2] = [8, 4];

/// Picks the first of [`PREFERRED_SAMPLE_COUNTS`] `flags` (the surface
/// format's own [`wgpu::TextureFormatFeatureFlags`], from
/// `adapter.get_texture_format_features`) actually supports, or `1` (no
/// MSAA) if none of them are — the genuinely-unsupported-anywhere case,
/// kept as a real fallback rather than an assumed-unreachable default,
/// since a downlevel/software GL stack is exactly the kind of adapter
/// this product's `WebKitGTK` target can hand back.
///
/// `asked` (the perf build's `samples-N` variant, `gpu_variant.rs`) replaces the preference list
/// when the adapter supports it.
fn choose_sample_count(
    asked: Option<u32>,
    color: wgpu::TextureFormatFeatureFlags,
    depth: wgpu::TextureFormatFeatureFlags,
) -> u32 {
    let supported =
        |count: u32| color.sample_count_supported(count) && depth.sample_count_supported(count);
    if let Some(count) = asked.filter(|&count| count == 1 || supported(count)) {
        return count;
    }
    PREFERRED_SAMPLE_COUNTS
        .into_iter()
        .find(|&count| supported(count))
        .unwrap_or(1)
}

/// The `wgpu` state for one attached canvas.
pub struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Draws the artwork prefix of the draw list with single coverage per
    /// layer (depth test "less", depth writes on).
    artwork_pipeline: wgpu::RenderPipeline,
    /// Draws the checkerboard prefix of the document area with the artwork
    /// depth rule and the checkerboard fragment shader.
    checker_pipeline: wgpu::RenderPipeline,
    /// Draws the overlay (editor decorations): no depth test, no writes.
    overlay_pipeline: wgpu::RenderPipeline,
    /// Adds a clip group's clip to the stencil, and takes it off again (ADR 0109 §4).
    clip_pipelines: (wgpu::RenderPipeline, wgpu::RenderPipeline),
    /// The image objects' textures and pipeline (`specs/0058-bitmap-import`).
    images: GpuImages,
    /// The gradient stop table, bind group 1 of the draw-list pipelines (ADR 0067 §2).
    stops: StopTable,
    /// Vertex buffer 1's zeros for frames without gradients (ADR 0067 §1).
    gradient_attributes: GradientAttributes,
    transform_buffer: wgpu::Buffer,
    transform_bind_group: wgpu::BindGroup,
    /// The offscreen multisampled color target every frame actually
    /// renders into when `sample_count > 1`; [`Gpu::draw`] resolves it
    /// down into the surface's own (single-sampled) texture. Recreated
    /// whenever the surface's size changes ([`Gpu::resize`]) — it must
    /// always match `config.width`/`height` exactly, or `wgpu` refuses
    /// the render pass. `None` when [`choose_sample_count`] found no
    /// multisampling support at all (see that function's own doc
    /// comment); [`Gpu::draw`] then renders directly into the surface
    /// texture.
    msaa_view: Option<wgpu::TextureView>,
    /// The depth attachment, with `sample_count` samples like the color
    /// target; recreated with it on every resize.
    depth_view: wgpu::TextureView,
    /// The multisample count [`choose_sample_count`] chose for this
    /// adapter at attach time — fixed for the life of this `Gpu` (a
    /// resize keeps it; only the surface/`msaa_view` sizes change).
    sample_count: u32,
    /// `window.devicePixelRatio` at the last `attach`/`resize` — the
    /// surface's backing buffer is sized `css_size * device_pixel_ratio`
    /// (the host's job, see `useEditorSession.ts`'s attach effect and
    /// resize observer), so this is what lets [`Gpu::prepare`] recover the
    /// canvas's *CSS* pixel size (what `ScreenTransform` actually needs)
    /// from `config.width`/`height` (the physical buffer size).
    device_pixel_ratio: f64,
    /// The adapter and surface configuration chosen at attach, as text for the
    /// performance probe ([`Gpu::info`]).
    info: String,
    /// The draw-list vertex buffer of each frame ([`VertexUpload`]).
    vertices: VertexUpload,
    /// The CNC 3D view's pipelines, made on its first frame (`specs/0161` criterion 116).
    mesh3d: Option<Mesh3d>,
}

/// The surface, its backing adapter-derived device/queue, the
/// configuration currently applied to the surface, and the multisample
/// count this specific adapter/format combination actually supports.
/// Split out of [`Gpu::attach`] for the same `clippy::too_many_lines`
/// reason as [`create_transform_resources`].
struct SurfaceAndDevice {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    sample_count: u32,
    info: String,
}

/// The non-sRGB twin of `default` when the surface supports it, else
/// `default`. `get_default_config` prefers an sRGB format, which makes the
/// GPU sRGB-encode every shader output; but every colour this renderer
/// writes (the clear colour and each vertex colour) is already an sRGB
/// design-system value (`#2F6FEE`, ...), so encoding it again lifted
/// everything towards white (`#2F6FEE` showed as `#77B0F7`). A `Unorm`
/// target stores values as given and blends translucent colours in sRGB
/// space, which is also how CSS composites the design-system alpha tokens.
fn prefer_unorm_format(
    default: wgpu::TextureFormat,
    supported: &[wgpu::TextureFormat],
) -> wgpu::TextureFormat {
    let unorm = default.remove_srgb_suffix();
    if supported.contains(&unorm) {
        unorm
    } else {
        default
    }
}

async fn create_surface_and_device(
    canvas: HtmlCanvasElement,
    width: u32,
    height: u32,
    variant: GpuVariant,
) -> Result<SurfaceAndDevice, JsValue> {
    let mut descriptor = wgpu::InstanceDescriptor {
        backends: wgpu::Backends::GL,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    };
    if variant.no_fences {
        descriptor.backend_options.gl.fence_behavior = wgpu::GlFenceBehavior::AutoFinish;
    }
    let instance = wgpu::Instance::new(descriptor);
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
        .map_err(|err| JsValue::from_str(&format!("creating the wgpu surface failed: {err}")))?;

    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..wgpu::RequestAdapterOptions::default()
        })
        .await
        .map_err(|err| JsValue::from_str(&format!("no suitable GPU adapter: {err}")))?;

    // `DeviceDescriptor::default()`'s limits are the full native set,
    // which asks for things no WebGL2 backend can ever provide (e.g. a
    // nonzero `max_compute_workgroups_per_dimension` — WebGL2 has no
    // compute shaders at all) and makes `request_device` fail outright.
    // `adapter.limits()` is what this specific (downlevel) adapter
    // actually supports, which is all a flat-colored 2D draw list ever
    // needs.
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            ..wgpu::DeviceDescriptor::default()
        })
        .await
        .map_err(|err| JsValue::from_str(&format!("requesting the GPU device failed: {err}")))?;

    let mut config = surface
        .get_default_config(&adapter, width.max(1), height.max(1))
        .ok_or_else(|| JsValue::from_str("the surface has no usable default configuration"))?;
    config.alpha_mode = wgpu::CompositeAlphaMode::Opaque;
    let capabilities = surface.get_capabilities(&adapter);
    config.format = prefer_unorm_format(config.format, &capabilities.formats);
    surface.configure(&device, &config);

    // Queried from the real adapter rather than assumed: WebGL2
    // guarantees 4x but 8x is backend/driver-dependent, and this product
    // targets WebKitGTK on Linux, one of the weaker GL stacks among the
    // three engines ADR 0001 covers (`docs/technical-debt.md`'s canvas-
    // performance entry).
    let sample_count = choose_sample_count(
        variant.samples,
        adapter.get_texture_format_features(config.format).flags,
        adapter.get_texture_format_features(DEPTH_FORMAT).flags,
    );
    let info = describe(&adapter, &capabilities, &config, sample_count, variant);

    Ok(SurfaceAndDevice {
        surface,
        device,
        queue,
        config,
        sample_count,
        info,
    })
}

impl Gpu {
    /// Creates the `wgpu` device/surface for `canvas`. `width`×`height`
    /// are the surface's *backing-buffer* (physical) pixel size — the
    /// host sizes this `css_size * device_pixel_ratio` (see
    /// `useEditorSession.ts`'s attach effect) so the canvas's actual
    /// resolution matches a `HiDPI` display instead of being upscaled and
    /// softened; `device_pixel_ratio` is what lets [`Gpu::prepare`] map
    /// back to the canvas's CSS size for the clip-space transform.
    ///
    /// # Errors
    /// Returns a `JsValue` error (a plain string) if no adapter/device
    /// could be obtained, or the surface has no usable default
    /// configuration — this is reported to the host as an `attach`
    /// failure, not a panic: a webview without WebGL2 is a real,
    /// user-facing condition (ADR 0001's own measured prerequisite), not
    /// a programming error.
    pub async fn attach(
        canvas: HtmlCanvasElement,
        width: u32,
        height: u32,
        device_pixel_ratio: f64,
    ) -> Result<Self, JsValue> {
        let SurfaceAndDevice {
            surface,
            device,
            queue,
            config,
            sample_count,
            info,
        } = create_surface_and_device(canvas, width, height, current_variant()).await?;

        let TransformResources {
            buffer: transform_buffer,
            bind_group_layout: transform_bind_group_layout,
            bind_group: transform_bind_group,
        } = create_transform_resources(&device);

        let stop_table_layout = create_stop_table_layout(&device);
        let pipeline = |kind| {
            create_pipeline(
                &device,
                &transform_bind_group_layout,
                &stop_table_layout,
                config.format,
                sample_count,
                kind,
            )
        };
        let artwork_pipeline = pipeline(PipelineKind::Artwork);
        let checker_pipeline = pipeline(PipelineKind::Checker);
        let overlay_pipeline = pipeline(PipelineKind::Overlay);
        let clip_pipelines = (
            pipeline(PipelineKind::ClipAdd),
            pipeline(PipelineKind::ClipRemove),
        );
        let stops = StopTable::new(&device, &queue, stop_table_layout);
        let gradient_attributes = GradientAttributes::new(&device);
        let msaa_view = create_msaa_view(&device, &config, sample_count);
        let depth_view = create_depth_view(&device, &config, sample_count);
        let images = GpuImages::new(
            &device,
            &transform_bind_group_layout,
            config.format,
            sample_count,
        );

        Ok(Self {
            surface,
            device,
            queue,
            config,
            artwork_pipeline,
            checker_pipeline,
            overlay_pipeline,
            clip_pipelines,
            images,
            stops,
            gradient_attributes,
            transform_buffer,
            transform_bind_group,
            msaa_view,
            depth_view,
            sample_count,
            device_pixel_ratio: if device_pixel_ratio > 0.0 {
                device_pixel_ratio
            } else {
                1.0
            },
            info,
            vertices: VertexUpload::default(),
            mesh3d: None,
        })
    }

    /// The adapter and surface configuration chosen at attach (adapter name,
    /// backend, device type, driver, surface format, present and alpha mode,
    /// sample count), one `key: value` per line, for the performance probe.
    pub fn info(&self) -> &str {
        &self.info
    }

    /// Reconfigures the surface (and its MSAA target) to `width`×`height`
    /// physical pixels and the current `device_pixel_ratio` — acceptance:
    /// the canvas layer reconfigures the `wgpu` surface on every resize,
    /// before the next render (`specs/0002-path-node-editing/adrs.md`'s PASS
    /// note, requirement 2). A stale surface composites at the wrong
    /// size; this is a correctness fix, not the measured teardown
    /// segfault, which is unrelated and outside this crate's control.
    ///
    /// This only reconfigures the surface; it does not submit a frame.
    /// [`crate::wasm_api::WasmSession::resize`] calls this and then
    /// renders immediately, in the same call, so a resize never shows a
    /// stale or empty frame while waiting for the next animation frame.
    pub fn resize(&mut self, width: u32, height: u32, device_pixel_ratio: f64) {
        let width = width.max(1);
        let height = height.max(1);
        self.device_pixel_ratio = if device_pixel_ratio > 0.0 {
            device_pixel_ratio
        } else {
            1.0
        };
        if self.config.width == width && self.config.height == height {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.msaa_view = create_msaa_view(&self.device, &self.config, self.sample_count);
        self.depth_view = create_depth_view(&self.device, &self.config, self.sample_count);
    }

    /// Uploads `draw_list` and submits one frame: [`Gpu::prepare`], then
    /// [`Gpu::draw`].
    ///
    /// # Errors
    /// See [`Gpu::draw`].
    pub fn render(
        &mut self,
        draw_list: &DrawList,
        view: ViewTransform,
        pictures: &FrameImages,
    ) -> Result<(), JsValue> {
        let prepared = self.prepare(draw_list, view, pictures);
        self.draw(&prepared)
    }

    /// The upload half of a frame, timed apart from [`Gpu::draw`] by the
    /// performance probe (`specs/0126-performance-pass` phase 4): uses `view` to build this frame's screen
    /// transform against the canvas's current *CSS* pixel size
    /// (`self.config.width`/`height`, the physical backing-buffer size kept in
    /// sync by [`Gpu::resize`], divided back down by `self.device_pixel_ratio`),
    /// converts the draw list to GPU vertices and uploads them, the gradient
    /// attributes, the stop table and the pictures.
    pub fn prepare(
        &mut self,
        draw_list: &DrawList,
        view: ViewTransform,
        pictures: &FrameImages,
    ) -> PreparedFrame {
        // Every vertex is shifted by the document point at screen pixel (0, 0), the view's
        // origin, in `f64` before its own `f32` cast (`to_gpu_vertex`'s own doc comment); the
        // perf build's `cache-vertices` keeps an older anchor, whose shift the transform adds.
        // An empty document still needs its one clear pass in `draw`, or the canvas would show
        // whatever the GPU left in this texture rather than `--canvas-bg`: the vertex buffer
        // (and its draw call) exists only when there is anything to draw, the pass always runs.
        let uploaded = self.vertices.prepare(
            &self.device,
            &self.queue,
            draw_list,
            view,
            current_variant(),
        );
        let origin = view.screen_to_document(0.0, 0.0);
        let css_width = f64::from(self.config.width) / self.device_pixel_ratio;
        let css_height = f64::from(self.config.height) / self.device_pixel_ratio;
        let grid = checker_grid(view, self.device_pixel_ratio);
        let transform = ScreenTransform::new(view, css_width, css_height, grid)
            .shifted(uploaded.anchor.x - origin.x, uploaded.anchor.y - origin.y);
        self.queue
            .write_buffer(&self.transform_buffer, 0, bytemuck::bytes_of(&transform));

        self.stops.sync(&self.device, &self.queue, draw_list);
        self.images.sync(&self.device, &self.queue, pictures);
        let image_draws = self
            .images
            .prepare(&self.device, draw_list, view, uploaded.anchor);

        // Vertex buffer 1 goes with the vertices it belongs to (ADR 0067 §2); zeros kept across
        // frames while nothing is shaded.
        let gradient_buffer =
            self.gradient_attributes
                .prepare(&self.device, draw_list, uploaded.count);
        #[allow(clippy::cast_possible_truncation)]
        let ranges = (
            draw_list.checker_end() as u32,
            draw_list.overlay_start() as u32,
            uploaded.count as u32,
        );
        let clip_draws = clip_draws(draw_list);
        PreparedFrame {
            vertex_buffer: uploaded.buffer,
            gradient_buffer,
            image_draws,
            clip_draws,
            ranges,
        }
    }

    /// The draw half of a frame: draws `prepared` into the offscreen
    /// multisampled target (`self.sample_count`) and resolves it into the
    /// surface's own texture, which is what actually anti-aliases every
    /// stroke/glyph edge — see [`choose_sample_count`]. Renders directly
    /// into the surface texture instead, with no resolve step, on the
    /// (practically unreachable, but handled) adapter that supports no
    /// multisampling at all. Submits and presents.
    ///
    /// # Errors
    /// Returns a `JsValue` error if the surface's current texture could
    /// not be acquired (e.g. the surface was lost) — reported to the
    /// host rather than panicking, since a dropped frame should not
    /// crash the editor.
    pub fn draw(&mut self, prepared: &PreparedFrame) -> Result<(), JsValue> {
        let frame = self.acquire_frame()?;
        let view_texture = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("curvyo frame encoder"),
            });

        let color_attachment = self.color_attachment(&view_texture);

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("curvyo draw-list pass"),
                color_attachments: &[Some(color_attachment)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0),
                        store: wgpu::StoreOp::Discard,
                    }),
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some(vertex_buffer) = &prepared.vertex_buffer {
                let gradient_buffer = prepared
                    .gradient_buffer
                    .as_ref()
                    .unwrap_or_else(|| self.gradient_attributes.zeros());
                self.record_draws(
                    &mut pass,
                    (vertex_buffer, gradient_buffer),
                    prepared.ranges,
                    (&prepared.image_draws, &prepared.clip_draws),
                );
            }
        }

        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);
        Ok(())
    }
}

impl Gpu {
    /// The surface's width over its height.
    pub fn aspect(&self) -> f64 {
        f64::from(self.config.width.max(1)) / f64::from(self.config.height.max(1))
    }

    /// Draws a CNC page's 3D view (`specs/0161-cnc-output` criterion 116) in place of the draw
    /// list: the same targets, cleared to `--canvas-bg`. Submits and presents.
    ///
    /// # Errors
    /// As [`Gpu::draw`].
    pub fn draw_3d(&mut self, frame: &crate::session::Frame3d) -> Result<(), JsValue> {
        let surface = self.acquire_frame()?;
        let view_texture = surface
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mesh = self.mesh3d.get_or_insert_with(|| {
            Mesh3d::new(&self.device, self.config.format, self.sample_count)
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("curvyo 3d encoder"),
            });
        let background = curvyo_render_core::CANVAS_BG;
        let clear = wgpu::LoadOp::Clear(wgpu::Color {
            r: f64::from(background.r) / 255.0,
            g: f64::from(background.g) / 255.0,
            b: f64::from(background.b) / 255.0,
            a: 1.0,
        });
        let (view, resolve_target, store) = match &self.msaa_view {
            Some(msaa) => (msaa, Some(&view_texture), wgpu::StoreOp::Discard),
            None => (&view_texture, None, wgpu::StoreOp::Store),
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("curvyo 3d pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations { load: clear, store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            mesh.draw(&self.device, &self.queue, frame, &mut pass);
        }
        self.queue.submit(Some(encoder.finish()));
        self.queue.present(surface);
        Ok(())
    }
}

/// One frame's uploaded buffers between [`Gpu::prepare`] and [`Gpu::draw`].
pub struct PreparedFrame {
    vertex_buffer: Option<wgpu::Buffer>,
    gradient_buffer: Option<wgpu::Buffer>,
    image_draws: ImageDraws,
    /// The clip groups' starts and ends (ADR 0109 §4).
    clip_draws: Vec<ClipDraw>,
    /// The checker end, the overlay start and the vertex count.
    ranges: (u32, u32, u32),
}

impl Gpu {
    /// The surface texture to draw this frame into.
    fn acquire_frame(&self) -> Result<wgpu::SurfaceTexture, JsValue> {
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => Ok(texture),
            other => Err(JsValue::from_str(&format!(
                "acquiring the surface texture failed: {other:?}"
            ))),
        }
    }

    /// The pass's colour attachment. Multisampled: draw into `msaa_view`,
    /// resolved into the surface's own (single-sampled) `view_texture` at the
    /// end of the pass; that resolve is the actual anti-aliasing step.
    /// `Discard`: nothing downstream ever reads the multisampled texture
    /// itself, only its resolved result. No multisampling support at all
    /// (`msaa_view` is `None`, see `choose_sample_count`): draw straight into
    /// `view_texture`, no resolve.
    fn color_attachment<'a>(
        &'a self,
        view_texture: &'a wgpu::TextureView,
    ) -> wgpu::RenderPassColorAttachment<'a> {
        self.msaa_view.as_ref().map_or(
            wgpu::RenderPassColorAttachment {
                view: view_texture,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(CLEAR_COLOUR),
                    store: wgpu::StoreOp::Store,
                },
            },
            |msaa_view| wgpu::RenderPassColorAttachment {
                view: msaa_view,
                depth_slice: None,
                resolve_target: Some(view_texture),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(CLEAR_COLOUR),
                    store: wgpu::StoreOp::Discard,
                },
            },
        )
    }

    /// Issues the frame's draw calls: the checkerboard prefix when there is
    /// one (one call, however large the document or the zoom), the rest of the
    /// artwork with single coverage per layer, split at each image layer where the
    /// image's quad is drawn (`specs/0058-bitmap-import` criterion 27) and at each clip group's
    /// start and end, where its clip goes into or out of the stencil (ADR 0109 §4), then the
    /// overlay over it in list order.
    fn record_draws(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        (vertex_buffer, gradient_buffer): (&wgpu::Buffer, &wgpu::Buffer),
        (checker_end, overlay_start, end): (u32, u32, u32),
        (images, clips): (&ImageDraws, &[ClipDraw]),
    ) {
        let bind_list = |pass: &mut wgpu::RenderPass<'_>| {
            pass.set_bind_group(0, &self.transform_bind_group, &[]);
            pass.set_bind_group(1, self.stops.bind_group(), &[]);
            pass.set_vertex_buffer(0, vertex_buffer.slice(..));
            pass.set_vertex_buffer(1, gradient_buffer.slice(..));
        };
        bind_list(pass);
        pass.set_stencil_reference(0);
        if checker_end > 0 {
            pass.set_pipeline(&self.checker_pipeline);
            pass.draw(0..checker_end, 0..1);
        }
        let mut start = checker_end;
        let artwork = |pass: &mut wgpu::RenderPass<'_>, from: u32, to: u32| {
            let to = to.min(overlay_start);
            if to > from {
                pass.set_pipeline(&self.artwork_pipeline);
                pass.draw(from..to, 0..1);
            }
        };
        let mut pending = clips.iter().peekable();
        let splits: Vec<u32> = images.splits().collect();
        for index in 0..=splits.len() {
            while let Some(clip) = pending.next_if(|clip| clip.images_before <= index) {
                let (stop, resume) = if clip.open {
                    (clip.clip.start, clip.clip.end)
                } else {
                    (clip.at, clip.at)
                };
                artwork(pass, start, stop);
                self.draw_clip(pass, clip);
                start = start.max(resume);
            }
            let Some(&split) = splits.get(index) else {
                break;
            };
            let split = split.clamp(start, overlay_start);
            artwork(pass, start, split);
            self.images.draw(pass, images, index);
            // The image quad bound its own vertices and texture: the list's are bound again.
            bind_list(pass);
            start = split;
        }
        artwork(pass, start, overlay_start);
        pass.set_stencil_reference(0);
        if end > overlay_start {
            pass.set_pipeline(&self.overlay_pipeline);
            pass.draw(overlay_start..end, 0..1);
        }
    }

    /// One clip group's start or end: its clip's fill into the stencil (increment at a start,
    /// decrement at an end), the reference left at the depth the artwork after it is drawn at.
    fn draw_clip(&self, pass: &mut wgpu::RenderPass<'_>, clip: &ClipDraw) {
        let (pipeline, reference, after) = if clip.open {
            (&self.clip_pipelines.0, clip.depth - 1, clip.depth)
        } else {
            (&self.clip_pipelines.1, clip.depth, clip.depth - 1)
        };
        pass.set_stencil_reference(reference);
        pass.set_pipeline(pipeline);
        pass.draw(clip.clip.clone(), 0..1);
        pass.set_stencil_reference(after);
    }
}

/// One clip group's start or end in a prepared frame (ADR 0109 §4).
struct ClipDraw {
    /// The vertices of the clip's fill.
    clip: std::ops::Range<u32>,
    /// The vertex the artwork stops at for an end.
    at: u32,
    depth: u32,
    open: bool,
    /// How many of the frame's images come before it.
    images_before: usize,
}

/// The clip marks of `list` as draws, each with the number of images drawn before it.
fn clip_draws(list: &DrawList) -> Vec<ClipDraw> {
    let mut image_layers: Vec<usize> = list.images.iter().map(|quad| quad.layer).collect();
    image_layers.sort_unstable();
    let vertex = |index: usize| u32::try_from(index).unwrap_or(u32::MAX);
    list.clip_marks()
        .iter()
        .map(|mark| ClipDraw {
            clip: vertex(mark.clip.start)..vertex(mark.clip.end),
            at: vertex(list.layer_start(mark.layers_before)),
            depth: mark.depth,
            open: mark.open,
            images_before: image_layers.partition_point(|&layer| layer < mark.layers_before),
        })
        .collect()
}
