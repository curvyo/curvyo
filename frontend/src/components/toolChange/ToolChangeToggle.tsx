import { Route } from "lucide-react";
import { useSyncExternalStore } from "react";

import { GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import {
  TOOL_CHANGE_PANE_ID,
  TOOL_CHANGE_TOGGLE_ID,
  subscribeToolChange,
  toggleToolChange,
  toolChangeAvailable,
  toolChangeOpen,
} from "@/lib/toolChangePane";

/**
 * The Tool change view's toggle (`specs/3q0n` slice 9, `ux-notes.md` 13.1): a copy of the 3D
 * preview's toggle, 28 px, `Route`, `aria-pressed`. In the tree only while the page's changer is
 * usable and the job has a change; the one way the pane opens, it never opens by itself.
 */
export function ToolChangeToggle({ className = "" }: { className?: string }) {
  const open = useSyncExternalStore(subscribeToolChange, toolChangeOpen, toolChangeOpen);
  const available = useSyncExternalStore(subscribeToolChange, toolChangeAvailable, toolChangeAvailable);
  if (!available) return null;
  return (
    <Tooltip side="left" content="Tool change view">
      <button
        id={TOOL_CHANGE_TOGGLE_ID}
        type="button"
        aria-label="Tool change view"
        aria-pressed={open}
        aria-controls={TOOL_CHANGE_PANE_ID}
        onClick={toggleToolChange}
        className={`flex size-7 shrink-0 items-center justify-center rounded-[5px] border border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${
          open
            ? "border-transparent bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)] hover:bg-[var(--toolbar-icon-active-bg)]"
            : "text-[var(--toolbar-icon)]"
        } ${className}`}
      >
        <Route {...GLYPH} aria-hidden />
      </button>
    </Tooltip>
  );
}
