// The text of the per-user preferences, `preferences.toml` (`specs/0175-editing-basics` criterion
// 19, ADR note E8): "Show original while moving". The host only moves text (a Tauri command on
// the desktop, `localStorage` in the browser, read in a try/catch with the defaults on any
// failure); `curvyo-ui-core` parses and writes it inside each session. Read once before the first
// session; every session gets it; kept current after each switch. Never in a document.
import type { WasmSession } from "@/lib/editorSession";
import { createPreferencesStore } from "@/lib/preferencesStore";
import { invoke } from "@/platform/host";

const preferences = createPreferencesStore(invoke);

/** Reads the file once; a missing or unreadable file means every preference at its default. */
export const preferencesFileReady = preferences.ready;

/** Gives a session the kept preferences (a new session, or one that becomes the active one). */
export function applyPreferences(session: WasmSession): void {
  const text = preferences.text();
  if (text !== null) {
    session.load_preferences(text);
  }
}

/** Keeps `newText` and writes it; a failed write keeps the choice for this run only. */
export const storePreferences = preferences.store;
