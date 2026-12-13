import { SlidersHorizontal } from "lucide-react";
import { useSyncExternalStore } from "react";

import { GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import {
  MACHINE_PANE_ID,
  machinePaneState,
  machineToggleId,
  subscribeMachinePane,
  toggleMachinePane,
} from "@/lib/machinePaneStore";

/**
 * The machine body's Machine settings toggle (`specs/3q0n-machine-setup-and-jog` UX notes 0.1):
 * 28 px, `SlidersHorizontal`, the other pane toggles' pressed look while the pane is open for this
 * profile, and a pending dot while it is closed and the profile has changed rows.
 */
export function MachinePaneToggle({ id, name, changed }: { id: string; name: string; changed: number }) {
  const state = useSyncExternalStore(subscribeMachinePane, machinePaneState, machinePaneState);
  const pressed = state.profileId === id;
  const description = !pressed && changed > 0 ? `Changed: ${changed} ${changed === 1 ? "setting" : "settings"}` : undefined;
  return (
    <Tooltip side="left" content="Machine settings">
      <button
        id={machineToggleId(id)}
        type="button"
        aria-label={`Machine settings of ${name}`}
        aria-description={description}
        aria-pressed={pressed}
        aria-controls={MACHINE_PANE_ID}
        onClick={(event) => toggleMachinePane(id, event.detail === 0)}
        className={`relative ml-auto flex size-7 shrink-0 items-center justify-center rounded-[5px] border border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${
          pressed
            ? "border-transparent bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)] hover:bg-[var(--toolbar-icon-active-bg)]"
            : "text-[var(--toolbar-icon)]"
        }`}
      >
        <SlidersHorizontal {...GLYPH} aria-hidden />
        {description ? (
          <span aria-hidden className="absolute -top-0.5 -right-0.5 size-1.5 rounded-full bg-[var(--editor-accent)] ring-1 ring-[var(--panel-bg)]" />
        ) : null}
      </button>
    </Tooltip>
  );
}
