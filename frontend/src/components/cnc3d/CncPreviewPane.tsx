// The CNC 3D preview pane (`specs/aavx-cnc-3d-preview-panel` criteria 1 to 3, 5, UX §3): the
// canvas area's side pane of kind `cnc-3d`, with the font preview's header frame (subject, Reset
// view, Full view, Close), the surface and its own Play.
import { Maximize2, Minimize2, RotateCcw, X } from "lucide-react";

import { PanelFooter } from "@/components/cnc3d/PanelFooter";
import { PanelSurface } from "@/components/cnc3d/PanelSurface";
import { GLYPH, iconButtonClass } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import type { CncPanelApi } from "@/hooks/useCncPanel";
import { CNC_PANEL_ID, CNC_PANEL_TOGGLE_ID } from "@/lib/cncPanelStore";
import type { PaneLayout } from "@/lib/fontPreviewLayout";

export function CncPreviewPane({
  api,
  layout,
  onSwitchView,
  onReturnFocus,
}: {
  api: CncPanelApi;
  layout: PaneLayout;
  onSwitchView: () => void;
  /** The canvas takes the focus (the toggle is not shown). */
  onReturnFocus: () => void;
}) {
  const FullGlyph = layout.full ? Minimize2 : Maximize2;
  // Closed with the focus inside: back to the toggle when the Operations tab shows it, else the
  // canvas (UX §5).
  const close = () => {
    const inside = document.getElementById(CNC_PANEL_ID)?.contains(document.activeElement) ?? false;
    api.close();
    if (!inside) return;
    const toggle = document.getElementById(CNC_PANEL_TOGGLE_ID);
    if (toggle) toggle.focus();
    else onReturnFocus();
  };
  return (
    <section id={CNC_PANEL_ID} role="region" aria-label="3D preview" className="flex min-h-0 flex-1 flex-col">
      <header className="flex h-11 shrink-0 items-center gap-1 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--panel-bg)] p-2">
        <span className="min-w-0 flex-1 truncate text-xs text-[var(--panel-muted-fg)]">{api.view?.subject ?? ""}</span>
        <Tooltip side="bottom" content="Reset view (Home)">
          <button
            type="button"
            aria-label="Reset view (Home)"
            className={iconButtonClass("plain", 28, "ml-1")}
            onClick={() => api.getSession()?.cnc_panel_reset()}
          >
            <RotateCcw {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
        {layout.canSplit ? (
          <Tooltip side="bottom" content={layout.full ? "Split view" : "Full view"}>
            <button
              type="button"
              aria-label={layout.full ? "Split view" : "Full view"}
              className={iconButtonClass()}
              onClick={onSwitchView}
            >
              <FullGlyph {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        ) : null}
        <Tooltip side="bottom" content="Close 3D preview">
          <button type="button" aria-label="Close 3D preview" className={iconButtonClass()} onClick={close}>
            <X {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
      </header>
      <PanelSurface api={{ ...api, close }} />
      <PanelFooter api={api} width={layout.width} />
    </section>
  );
}
