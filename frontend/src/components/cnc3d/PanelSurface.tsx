import { TriangleAlert } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import type { CncPanelApi } from "@/hooks/useCncPanel";
import { labelPlace } from "@/lib/cncPanelView";

/** One wheel notch in pixels (as the canvas's own wheel). */
const WHEEL_NOTCH_PX = 100;

/**
 * The surface of the CNC 3D preview pane (`specs/aavx-cnc-3d-preview-panel` criteria 2, 5, 7,
 * UX §5, §7): the pane's own canvas with the input layer of `0161` criterion 117 over it. A drag
 * orbits, Shift+drag or a middle-button drag pans, the wheel zooms toward the pointer; while
 * focused the arrows orbit, + and − zoom and Home resets; Escape cancels a running drag, else
 * closes the pane. Its events never reach the canvas. The stock's label sits at its projected
 * corner, the warnings' markers at their moves. The camera is the session's; nothing here is a
 * history step.
 */
export function PanelSurface({ api }: { api: CncPanelApi }) {
  const drag = useRef<{ x: number; y: number; pan: boolean } | null>(null);
  const element = useRef<HTMLDivElement | null>(null);
  const [cursor, setCursor] = useState<"grab" | "grabbing" | "move">("grab");
  const { getSession, view } = api;
  const label = view?.label ?? null;
  useEffect(() => {
    if (api.focusSurface && element.current) {
      element.current.focus();
      api.surfaceFocused();
    }
  }, [api]);
  const end = () => {
    drag.current = null;
    setCursor("grab");
  };
  return (
    <div
      ref={(node) => {
        element.current = node;
        return api.surfaceRef(node);
      }}
      role="application"
      aria-roledescription="3D view"
      aria-label="Material in 3D"
      aria-description={label?.text}
      tabIndex={0}
      data-cnc-3d-surface
      className="relative min-h-0 flex-1 overflow-hidden bg-[var(--canvas-bg)] outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)]"
      style={{ cursor, touchAction: "none" }}
      onPointerDown={(event) => {
        if (event.button !== 0 && event.button !== 1) return;
        event.preventDefault();
        event.stopPropagation();
        // preventDefault keeps the browser from focusing the surface; a press on it takes the
        // focus, so its keys (arrows, + and −, Home, Escape) work after a mouse orbit.
        event.currentTarget.focus({ preventScroll: true });
        event.currentTarget.setPointerCapture(event.pointerId);
        const pan = event.shiftKey || event.button === 1;
        getSession()?.cnc_panel_hold_camera();
        drag.current = { x: event.clientX, y: event.clientY, pan };
        setCursor(pan ? "move" : "grabbing");
      }}
      onPointerMove={(event) => {
        const at = drag.current;
        if (!at) return;
        getSession()?.cnc_panel_drag(event.clientX - at.x, event.clientY - at.y, at.pan);
        drag.current = { ...at, x: event.clientX, y: event.clientY };
      }}
      onPointerUp={end}
      onPointerCancel={end}
      onWheel={(event) => {
        event.stopPropagation();
        const box = event.currentTarget.getBoundingClientRect();
        getSession()?.cnc_panel_wheel(-event.deltaY / WHEEL_NOTCH_PX, event.clientX - box.left, event.clientY - box.top);
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          if (drag.current) {
            getSession()?.cnc_panel_restore_camera();
            end();
          } else {
            api.close();
          }
          return;
        }
        // A key the surface takes does not also nudge the selection or pan the 2D canvas.
        if (getSession()?.cnc_panel_key(event.key)) {
          event.preventDefault();
          event.stopPropagation();
        }
      }}
    >
      {api.failed ? (
        <p className="absolute inset-0 flex items-center justify-center text-sm text-[var(--panel-muted-fg)]">
          3D needs WebGL 2.
        </p>
      ) : null}
      {label ? (
        <span
          aria-hidden
          data-cnc-3d-label
          className="pointer-events-none absolute whitespace-nowrap text-[11px] leading-none text-[var(--toolbar-icon)]"
          style={{
            left: labelPlace(label).left,
            top: labelPlace(label).bottom,
            transform: "translateY(-100%)",
            textShadow: "0 0 2px var(--selection-casing, #FFFFFF), 0 0 2px var(--selection-casing, #FFFFFF)",
          }}
        >
          {label.text}
        </span>
      ) : null}
      {(view?.markers ?? []).map((marker) => (
        <Tooltip key={`${marker.move}-${marker.x}-${marker.y}`} side="top" content={marker.text}>
          <button
            type="button"
            tabIndex={-1}
            aria-label={marker.text}
            data-cnc-3d-marker={marker.move}
            onPointerDown={(event) => event.stopPropagation()}
            onClick={() => getSession()?.cnc_panel_show_move(marker.move)}
            className="absolute flex size-6 items-center justify-center rounded-full outline-none"
            style={{ left: marker.x - 12, top: marker.y - 12 }}
          >
            <span className="flex size-4 items-center justify-center rounded-full bg-white text-[var(--toolbar-icon)]">
              <TriangleAlert aria-hidden size={12} strokeWidth={1.5} absoluteStrokeWidth />
            </span>
          </button>
        </Tooltip>
      ))}
    </div>
  );
}
