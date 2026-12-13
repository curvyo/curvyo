// The CNC 3D preview pane's state for the canvas area (`specs/aavx-cnc-3d-preview-panel`
// criteria 1 to 3, 10, 11, `adrs.md` PV1): one read of the session's pane view per animation
// frame, the pane's own Play clock, its own canvas and `wgpu` device (made on the first open and
// handed from session to session, `cncPanelDevice`), and its draw when something changed.
import { useCallback, useEffect, useState } from "react";

import type { WasmSession } from "@/lib/editorSession";
import { type CncPanelView, decodeCncPanelViewText } from "@/lib/cncPanelView";
import { publishCncPanel, registerCncPanelHandlers } from "@/lib/cncPanelStore";
import { attachDevice, deviceState, hasWebgl2, panelCanvas } from "@/lib/cncPanelDevice";
import { playKeyAction } from "@/lib/playKeys";
import { claimPane, registerPaneCloser, releasePane } from "@/lib/sidePaneStore";

export interface CncPanelApi {
  view: CncPanelView | null;
  open: boolean;
  /** Without WebGL 2 the surface says so (UX §7). */
  failed: boolean;
  full: boolean;
  toggleFull: () => void;
  split: number | undefined;
  setSplit: (split: number | undefined) => void;
  /** Close, Escape inside the pane. */
  close: () => void;
  /** Whether a key opened the pane last (its surface takes the focus). */
  focusSurface: boolean;
  surfaceFocused: () => void;
  /** Mounts the pane's canvas into the surface element; the cleanup stops watching its size. */
  surfaceRef: (element: HTMLDivElement | null) => (() => void) | undefined;
  togglePlay: () => void;
  seek: (fraction: number) => void;
  key: (key: string) => boolean;
  getSession: () => WasmSession | null;
}

/** The pane's API for the session `getSession` gives. */
export function useCncPanel(getSession: () => WasmSession | null): CncPanelApi {
  const [view, setView] = useState<CncPanelView | null>(null);
  const [failed, setFailed] = useState(deviceState() === "failed");
  const [full, setFull] = useState(false);
  const [split, setSplit] = useState<number | undefined>(undefined);
  const [focusSurface, setFocusSurface] = useState(false);
  const open = view?.open === true;

  // One read per frame; Play ticks and the pane draws while it is open and attached.
  useEffect(() => {
    let frame = 0;
    let previous = "";
    const tick = () => {
      const session = getSession();
      if (session) {
        let text = session.cnc_panel_view_json();
        if (text.includes('"playing":true')) {
          session.cnc_panel_play_tick(performance.now());
          text = session.cnc_panel_view_json();
        }
        if (text !== previous) {
          previous = text;
          setView(decodeCncPanelViewText(text));
        }
        if (deviceState() === "ready") {
          try {
            session.render_cnc_panel();
          } catch {
            // A lost surface draws again on the next change.
          }
        }
      }
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [getSession]);

  const close = useCallback(() => {
    getSession()?.close_cnc_panel();
  }, [getSession]);

  // The toggle and the highlight for the Operations tab; the pane's state for it.
  useEffect(
    () =>
      registerCncPanelHandlers({
        toggle: (byKey) => {
          const session = getSession();
          if (!session) return;
          const nowOpen = session.toggle_cnc_panel();
          setFocusSurface(nowOpen && byKey);
        },
        highlight: (keys) => getSession()?.set_cnc_panel_highlight(keys),
      }),
    [getSession],
  );
  useEffect(() => {
    publishCncPanel({ available: view !== null, open, webgl: hasWebgl2(), building: view?.building === true });
  }, [view, open]);

  // The one side pane: opening claims it (another kind closes), another kind's open closes this.
  useEffect(() => registerPaneCloser("cnc-3d", close), [close]);
  useEffect(() => {
    if (open) claimPane("cnc-3d");
    else releasePane("cnc-3d");
  }, [open]);

  // The surface's size reaches the device and the session.
  const surfaceRef = useCallback(
    (element: HTMLDivElement | null) => {
      if (!element) return undefined;
      const canvas = panelCanvas();
      element.prepend(canvas);
      const sizes = () => {
        const box = element.getBoundingClientRect();
        const ratio = window.devicePixelRatio || 1;
        return {
          css: [Math.max(1, box.width), Math.max(1, box.height)] as const,
          px: [Math.max(1, Math.round(box.width * ratio)), Math.max(1, Math.round(box.height * ratio))] as const,
        };
      };
      const fit = () => {
        const { css, px } = sizes();
        canvas.width = px[0];
        canvas.height = px[1];
        const session = getSession();
        if (session && deviceState() === "ready") session.resize_cnc_panel(px[0], px[1], css[0], css[1]);
      };
      if (deviceState() === "none") {
        const session = getSession();
        if (session) {
          const { css, px } = sizes();
          canvas.width = px[0];
          canvas.height = px[1];
          attachDevice(session, canvas, px, css, fit, () => setFailed(true));
        }
      } else {
        fit();
      }
      const observer = new ResizeObserver(fit);
      observer.observe(element);
      return () => observer.disconnect();
    },
    [getSession],
  );

  const togglePlay = useCallback(() => {
    getSession()?.toggle_cnc_panel_play(performance.now());
  }, [getSession]);
  const seek = useCallback(
    (fraction: number) => getSession()?.set_cnc_panel_position(Math.min(1, Math.max(0, fraction))),
    [getSession],
  );
  const key = useCallback(
    (name: string) => {
      const action = playKeyAction(name);
      const session = getSession();
      if (!action || !session) return false;
      if (action.kind === "step") session.step_cnc_panel_position(action.percent);
      else session.set_cnc_panel_position(action.fraction);
      return true;
    },
    [getSession],
  );
  return {
    view,
    open,
    failed,
    full,
    toggleFull: useCallback(() => setFull((on) => !on), []),
    split,
    setSplit,
    close,
    focusSurface,
    surfaceFocused: useCallback(() => setFocusSurface(false), []),
    surfaceRef,
    togglePlay,
    seek,
    key,
    getSession,
  };
}
