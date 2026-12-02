import { RotateCcw } from "lucide-react";
import { useRef, useState } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import type { WasmSession } from "@/lib/editorSession";

/** One wheel notch in pixels (as the canvas's own wheel). */
const WHEEL_NOTCH_PX = 100;

/**
 * The input layer of a CNC page's 3D view (`specs/0161-cnc-output` criterion 117, UX 25.3): over
 * the canvas, which the session draws as the 3D view while it is on. A drag orbits, Shift+drag or
 * a middle-button drag pans, the wheel zooms toward the pointer; while focused the arrows orbit,
 * + and − zoom and Home resets. Reset view sits 12 px from the top-right. The camera is the
 * session's; nothing here is a history step.
 */
export function ThreeDView({ getSession }: { getSession: () => WasmSession | null }) {
  const drag = useRef<{ x: number; y: number; pan: boolean } | null>(null);
  const [cursor, setCursor] = useState<"grab" | "grabbing" | "move">("grab");
  return (
    <div
      role="application"
      aria-roledescription="3D view"
      aria-label="Material in 3D"
      tabIndex={0}
      data-three-d-view
      className="pointer-events-auto absolute inset-0 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)]"
      style={{ cursor, touchAction: "none" }}
      onPointerDown={(event) => {
        if (event.button !== 0 && event.button !== 1) return;
        event.preventDefault();
        event.currentTarget.focus();
        event.currentTarget.setPointerCapture(event.pointerId);
        const pan = event.shiftKey || event.button === 1;
        drag.current = { x: event.clientX, y: event.clientY, pan };
        setCursor(pan ? "move" : "grabbing");
      }}
      onPointerMove={(event) => {
        const at = drag.current;
        if (!at) return;
        getSession()?.cnc_3d_drag(event.clientX - at.x, event.clientY - at.y, at.pan);
        drag.current = { ...at, x: event.clientX, y: event.clientY };
      }}
      onPointerUp={() => {
        drag.current = null;
        setCursor("grab");
      }}
      onPointerCancel={() => {
        drag.current = null;
        setCursor("grab");
      }}
      onWheel={(event) => {
        const box = event.currentTarget.getBoundingClientRect();
        getSession()?.cnc_3d_wheel(-event.deltaY / WHEEL_NOTCH_PX, event.clientX - box.left, event.clientY - box.top);
      }}
      onKeyDown={(event) => {
        // A key the view takes does not also nudge the selection or pan the 2D canvas.
        if (getSession()?.cnc_3d_key(event.key)) {
          event.preventDefault();
          event.stopPropagation();
        }
      }}
    >
      <div
        className="absolute right-3 top-3 flex rounded-[8px] bg-[var(--toolbar-bg)] p-1"
        style={{ boxShadow: "var(--panel-elevation-shadow)" }}
        onPointerDown={(event) => event.stopPropagation()}
      >
        <Tooltip side="bottom" content="Reset view (Home)">
          <button
            type="button"
            aria-label="Reset view (Home)"
            onClick={() => getSession()?.cnc_3d_reset()}
            className="inline-flex size-7 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
          >
            <RotateCcw size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
          </button>
        </Tooltip>
      </div>
    </div>
  );
}
