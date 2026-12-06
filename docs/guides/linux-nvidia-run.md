# Running the desktop app on Linux with an NVIDIA card

The desktop shell is Tauri, so on Linux the canvas runs in WebKitGTK (WebGL2, see
[ADR 0001](../adr/0001-ui-framework-and-canvas-rendering.md)). On some NVIDIA setups WebKitGTK's
DMABUF renderer shows a white window.

## Slow: disable the DMABUF renderer

```sh
WEBKIT_DISABLE_DMABUF_RENDERER=1 cargo tauri dev
```

Works, but WebKitGTK then composites in software and every submitted frame is expensive. This is the
path that the software-rendering measurements in [editor-performance.md](editor-performance.md)
resemble most.

## Fast: Mesa Zink on X11 (measured by the maker as clearly faster)

Mesa's Zink driver runs OpenGL on top of the NVIDIA Vulkan driver, so WebGL is GPU-accelerated and
the DMABUF workaround is not needed:

```sh
env \
  -u WEBKIT_DISABLE_DMABUF_RENDERER \
  -u WEBKIT_DISABLE_COMPOSITING_MODE \
  -u WEBKIT_DMABUF_RENDERER_FORCE_SHM \
  -u WEBKIT_DMABUF_RENDERER_DISABLE_GBM \
  -u LIBGL_ALWAYS_SOFTWARE \
  __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json \
  MESA_LOADER_DRIVER_OVERRIDE=zink \
  GALLIUM_DRIVER=zink \
  GDK_BACKEND=x11 \
  cargo tauri dev
```

What each part does:

- `env -u ...` removes the software and DMABUF workaround variables from the environment.
- `__EGL_VENDOR_LIBRARY_FILENAMES=.../50_mesa.json` makes the EGL loader use Mesa instead of the
  NVIDIA EGL vendor library.
- `MESA_LOADER_DRIVER_OVERRIDE=zink` and `GALLIUM_DRIVER=zink` select Zink (OpenGL over Vulkan).
- `GDK_BACKEND=x11` runs GTK through X11 (XWayland on a Wayland session).

Requirements: Mesa with Zink, the NVIDIA Vulkan driver, and the glvnd file
`/usr/share/glvnd/egl_vendor.d/50_mesa.json` (the path is the Arch Linux one; other distributions may
differ).

## Measuring

Report the launch you used with any performance finding; numbers from headless Chromium with
SwiftShader (software GL) do not predict either of the two paths above. See
[editor-performance.md](editor-performance.md) for the method.
