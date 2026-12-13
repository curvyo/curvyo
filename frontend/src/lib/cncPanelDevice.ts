// The CNC 3D preview pane's device (`specs/aavx-cnc-3d-preview-panel` `adrs.md` PV1): one canvas
// for the app, the `wgpu` device the session made on it, and its handover to the session that New
// or Open puts in place of that one (review 1: the device lives on a session, which is freed then).

import type { WasmSession } from "@/lib/editorSession";

/** What the handover reads of a session; a test passes its own. */
export type PanelDeviceSession = Pick<WasmSession, "attach_cnc_panel" | "cnc_panel_continue">;

/** The device's state on the canvas. */
export type DeviceState = "none" | "pending" | "ready" | "failed";

let canvas: HTMLCanvasElement | null = null;
let state: DeviceState = "none";
/** The attach in flight, settled (never rejects). */
let pending: Promise<void> | null = null;
let webgl2: boolean | undefined;

/** Whether this browser draws WebGL 2: asked once per app, its context given back at once. */
export function hasWebgl2(): boolean {
  if (webgl2 === undefined) {
    if (typeof document === "undefined") return true;
    const probe = document.createElement("canvas");
    const gl = probe.getContext("webgl2");
    gl?.getExtension("WEBGL_lose_context")?.loseContext();
    webgl2 = gl !== null;
  }
  return webgl2;
}

/** The pane's canvas: one element for the app, so a reopened pane keeps its WebGL context (PV1:
 * a dropped context could make the browser drop the main canvas's). */
export function panelCanvas(): HTMLCanvasElement {
  if (!canvas) {
    canvas = document.createElement("canvas");
    canvas.className = "absolute inset-0 size-full";
    canvas.setAttribute("aria-hidden", "true");
  }
  return canvas;
}

/** The device's state. */
export function deviceState(): DeviceState {
  return state;
}

/** Makes the device on `session` (once per app): `ready` or `failed` when it settles. */
export function attachDevice(
  session: PanelDeviceSession,
  target: HTMLCanvasElement,
  px: readonly [number, number],
  css: readonly [number, number],
  onReady: () => void,
  onFailed: () => void,
): void {
  if (state !== "none") return;
  state = "pending";
  pending = session.attach_cnc_panel(target, px[0], px[1], css[0], css[1]).then(
    () => {
      state = "ready";
      pending = null;
      onReady();
    },
    () => {
      state = "failed";
      pending = null;
      onFailed();
    },
  );
}

/** `next` takes over the device from `old` before `old` is freed (New, Open): an attach still in
 * flight on `old` settles first, so it never lands on a freed session. */
export async function handOverCncPanel(old: PanelDeviceSession, next: PanelDeviceSession): Promise<void> {
  if (pending) await pending;
  if (state === "ready") next.cnc_panel_continue(old as WasmSession);
}
