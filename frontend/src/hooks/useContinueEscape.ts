import { useEffect } from "react";

import { continueDrag } from "@/lib/continueDrag";
import { MACHINE_PANE_ID } from "@/lib/machinePaneStore";

/**
 * Escape in the Continue bar (`specs/x0k2-continue-job` ux-notes 6, 10, X46): the first one ends a drag and
 * returns the entry to where it began; otherwise it ends the mode after a field's, the Machine pane's, a
 * dialog's or a menu's own Escape and before the selection clears. `close(true)` returns to the row.
 */
export function useContinueEscape(close: (returnToRow: boolean) => void) {
  useEffect(() => {
    const key = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (event.key === "Escape" && continueDrag.cancel()) {
        event.preventDefault();
        event.stopPropagation();
        return;
      }
      if (
        event.key !== "Escape" ||
        event.defaultPrevented ||
        target?.closest?.(`input, textarea, [contenteditable='true'], #${MACHINE_PANE_ID}, [role='dialog'], [role='menu']`)
      )
        return;
      event.preventDefault();
      event.stopPropagation();
      close(true);
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }); // eslint-disable-line react-hooks/exhaustive-deps
}
