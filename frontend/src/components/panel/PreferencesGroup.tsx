import { Ghost } from "lucide-react";
import { useMemo } from "react";

import { SECTION_HEADING } from "@/components/ui/looks";
import { ToggleButton } from "@/components/ui/toggle-button";
import type { WasmSession } from "@/lib/editorSession";
import { storePreferences } from "@/lib/preferencesFile";

/** What the toggle says it covers: a state, not a tip (`specs/0175-editing-basics` UX notes §4). */
const DESCRIPTION = "Also while scaling, rotating and skewing.";

/**
 * The Preferences group of the File tab, directly before Extensions (`specs/0175-editing-basics`
 * criteria 15 and 19, UX notes §4): one toggle, "Show original while moving", off on a fresh
 * profile. The choice is the session's preference, kept per user in `preferences.toml` (desktop)
 * or `localStorage` (browser); it is no history step, no dirty mark and no notice, and the next
 * frame, also of a running drag, draws it.
 */
export function PreferencesGroup({
  getSession,
  revision,
  onReturnFocus,
}: {
  getSession: () => WasmSession | null;
  /** Changes when the session changed (a document switch re-reads the value). */
  revision: number;
  onReturnFocus: () => void;
}) {
  const on = useMemo(() => {
    void revision;
    return getSession()?.show_drag_ghost() ?? false;
  }, [getSession, revision]);
  return (
    <section aria-label="Preferences" className="mt-4 flex flex-col gap-1">
      <h3 className={SECTION_HEADING}>Preferences</h3>
      <ToggleButton
        icon={Ghost}
        look="panel"
        label="Show original while moving"
        tooltip={`Show original while moving. ${DESCRIPTION}`}
        pressed={on}
        extra={{ "aria-description": DESCRIPTION }}
        onReturnFocus={onReturnFocus}
        onPressedChange={(next) => {
          const session = getSession();
          if (!session) {
            return;
          }
          session.set_show_drag_ghost(next);
          storePreferences(session.preferences_text());
        }}
      />
    </section>
  );
}
