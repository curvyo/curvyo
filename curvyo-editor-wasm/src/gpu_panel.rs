//! The CNC 3D preview panel's own `wgpu` device on its own canvas
//! (`specs/aavx-cnc-3d-preview-panel` criteria 2, 11, `adrs.md` PV1): on WebGL an adapter is bound
//! to the context of the canvas it was made for, so the panel cannot share the editor's device.
//! Made on the panel's first open and kept for the session. Compiles for `wasm32` only, like
//! `gpu.rs`.

use wasm_bindgen::JsValue;
use web_sys::HtmlCanvasElement;

use crate::gpu::{SurfaceAndDevice, create_surface_and_device};
use crate::gpu_mesh3d::Mesh3d;
use crate::gpu_pipeline::{create_depth_view, create_msaa_view};
use crate::gpu_variant::current as current_variant;
use crate::session::Frame3d;

/// The panel's device, surface and 3D pipelines.
pub struct PanelGpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    sample_count: u32,
    msaa_view: Option<wgpu::TextureView>,
    depth_view: wgpu::TextureView,
    mesh: Mesh3d,
}

impl PanelGpu {
    /// The device for the panel's `canvas` of `width` by `height` physical px.
    ///
    /// # Errors
    /// A `JsValue` (a plain string) when no WebGL 2 adapter or device could be had: the pane
    /// then says "3D needs WebGL 2." (UX §7).
    pub async fn attach(
        canvas: HtmlCanvasElement,
        width: u32,
        height: u32,
    ) -> Result<Self, JsValue> {
        let SurfaceAndDevice {
            surface,
            device,
            queue,
            config,
            sample_count,
            ..
        } = create_surface_and_device(canvas, width, height, current_variant()).await?;
        let mesh = Mesh3d::new(&device, config.format, sample_count);
        Ok(Self {
            msaa_view: create_msaa_view(&device, &config, sample_count),
            depth_view: create_depth_view(&device, &config, sample_count),
            surface,
            device,
            queue,
            config,
            sample_count,
            mesh,
        })
    }

    /// Reconfigures the surface to `width` by `height` physical px.
    pub fn resize(&mut self, width: u32, height: u32) {
        let (width, height) = (width.max(1), height.max(1));
        if self.config.width == width && self.config.height == height {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.msaa_view = create_msaa_view(&self.device, &self.config, self.sample_count);
        self.depth_view = create_depth_view(&self.device, &self.config, self.sample_count);
    }

    /// Frees the atlas and the buffers of a closed panel (criterion 11); the device stays.
    pub fn release(&mut self) {
        self.mesh.release();
    }

    /// Draws `frame`, cleared to `--canvas-bg`. Submits and presents.
    ///
    /// # Errors
    /// A `JsValue` (a plain string) when the surface texture could not be had.
    pub fn draw(&mut self, frame: &Frame3d) -> Result<(), JsValue> {
        let surface = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
            other => {
                return Err(JsValue::from_str(&format!(
                    "acquiring the panel's surface texture failed: {other:?}"
                )));
            }
        };
        let view_texture = surface
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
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
            self.mesh.draw(&self.device, &self.queue, frame, &mut pass);
        }
        self.queue.submit(Some(encoder.finish()));
        self.queue.present(surface);
        Ok(())
    }
}
