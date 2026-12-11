// The safety checklists and this device's ticks for the components (`specs/bjx3-safety-notices`):
// the texts and the show rule come from the wasm, the ticks from `lib/safetyNotices.ts`; a write
// tells every component that reads them.
import { useCallback, useMemo, useSyncExternalStore } from "react";

import { type SafetyNotice, clearTick, readNotices, readTick, tickArgument, writeTick } from "@/lib/safetyNotices";
import { safety_notice_shows, safety_notices_json } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The checklists, none while the wasm module is not loaded (a first frame, a test without it). */
function loadNotices(): SafetyNotice[] {
  try {
    return readNotices(safety_notices_json());
  } catch {
    return [];
  }
}

const listeners = new Set<() => void>();
let revision = 0;

function changed(): void {
  revision += 1;
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export interface SafetyNoticesApi {
  /** Every family that has a checklist. */
  notices: SafetyNotice[];
  /** Whether the checklist of `family` shows before a start. */
  shows: (family: string) => boolean;
  /** The checklist of `family` when it shows now, else `null`. */
  due: (family: string) => SafetyNotice | null;
  /** Hides the checklist for its current text version ("Don't show this again", the switch off). */
  hide: (notice: SafetyNotice) => void;
  /** Shows the checklist of `family` again (the switch on). */
  show: (family: string) => void;
}

export function useSafetyNotices(): SafetyNoticesApi {
  const notices = useMemo(() => loadNotices(), []);
  useSyncExternalStore(subscribe, () => revision, () => 0);
  const shows = useCallback((family: string) => safety_notice_shows(family, tickArgument(readTick(family))), []);
  const due = (family: string) => (shows(family) ? (notices.find((n) => n.family === family) ?? null) : null);
  const hide = useCallback((notice: SafetyNotice) => {
    writeTick(notice.family, notice.version);
    changed();
  }, []);
  const show = useCallback((family: string) => {
    clearTick(family);
    changed();
  }, []);
  return { notices, shows, due, hide, show };
}
