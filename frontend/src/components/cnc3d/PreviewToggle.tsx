import { LoaderCircle, Rotate3d } from "lucide-react";
import { useSyncExternalStore } from "react";

import { useBusy } from "@/hooks/useBusy";
import { GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import {
  CNC_PANEL_ID,
  CNC_PANEL_TOGGLE_ID,
  cncPanelState,
  subscribeCncPanel,
  toggleCncPanel,
} from "@/lib/cncPanelStore";

/**
 * The Operations tab's 3D preview toggle (`specs/aavx-cnc-3d-preview-panel` criterion 1, UX §2):
 * 28 px, `Rotate3d`, the font preview toggle's pressed look. In the tree whenever the page has a
 * CNC operation, absent otherwise; without WebGL 2 greyed in place, keeping its Tab stop.
 */
export function PreviewToggle() {
  const state = useSyncExternalStore(subscribeCncPanel, cncPanelState, cncPanelState);
  // While a map or mesh builds for 150 ms, `LoaderCircle` turns in its place (UX §2, review U7).
  const busy = useBusy(state.building && state.open);
  if (!state.available) return null;
  const pressed = state.open;
  return (
    <Tooltip
      side="left"
      content={
        state.webgl ? (
          "3D preview"
        ) : (
          <>
            3D preview
            <br />
            3D needs WebGL 2
          </>
        )
      }
    >
      <button
        id={CNC_PANEL_TOGGLE_ID}
        type="button"
        aria-label="3D preview"
        aria-pressed={pressed}
        aria-controls={CNC_PANEL_ID}
        aria-disabled={!state.webgl}
        aria-busy={busy}
        onClick={(event) => {
          if (state.webgl) toggleCncPanel(event.detail === 0);
        }}
        className={`ml-auto flex size-7 shrink-0 items-center justify-center rounded-[5px] border border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] aria-disabled:cursor-default aria-disabled:opacity-40 ${
          pressed
            ? "border-transparent bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)] hover:bg-[var(--toolbar-icon-active-bg)]"
            : "text-[var(--toolbar-icon)]"
        }`}
      >
        {busy ? (
          <LoaderCircle {...GLYPH} aria-hidden className="motion-safe:animate-spin" />
        ) : (
          <Rotate3d {...GLYPH} aria-hidden />
        )}
      </button>
    </Tooltip>
  );
}
