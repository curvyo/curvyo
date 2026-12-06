/**
 * The page side of Ctrl+C, Ctrl+V and Ctrl+D of objects (`specs/0175-editing-basics` criteria 11
 * to 14, ADR 0113 decision 4): which key press is a chord, the marker a copy writes to the system
 * clipboard (random, never any content) and what happens when that write is rejected. The rules
 * themselves (the gate, what is copied, what a paste does) are the session's.
 */

import { COPY_FAILED_NOTICE } from "./clipboardText.ts";

/** A key press as far as the chords need it. */
export interface ChordEvent {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
}

/** The letter of a copy chord. */
export type ClipboardLetter = "c" | "v" | "d";

/** Which of Ctrl+C, Ctrl+V (also with Shift) and Ctrl+D (Cmd on macOS) `event` is, by the typed
 * character so a German or French layout works; Alt makes none of them, Shift only V. */
export function clipboardChord(event: ChordEvent, mac: boolean): ClipboardLetter | null {
  const primary = mac ? event.metaKey : event.ctrlKey;
  if (!primary || event.altKey) {
    return null;
  }
  const key = event.key.toLowerCase();
  if (key === "v") {
    return "v";
  }
  if ((key === "c" || key === "d") && !event.shiftKey) {
    return key;
  }
  return null;
}

/** `curvyo-copy:` and 16 hex digits made from `random` (the browser's CSPRNG); a page without one
 * falls back to `Math.random`, which is enough for a marker that carries no content. */
export function newCopyMarker(random?: (bytes: Uint8Array) => void): string {
  const bytes = new Uint8Array(8);
  try {
    (random ?? ((b) => crypto.getRandomValues(b as Uint8Array<ArrayBuffer>)))(bytes);
  } catch {
    for (let i = 0; i < bytes.length; i += 1) {
      bytes[i] = Math.floor(Math.random() * 256);
    }
  }
  const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  return `curvyo-copy:${hex}`;
}

/** What the marker write needs of the session. */
export interface MarkerSession {
  clipboard_marker: () => string;
  clipboard_forget: (marker: string) => void;
}

/**
 * Writes the held copy's marker to the system clipboard with `writeText`, started inside the key
 * press. A rejected write (or no clipboard at all) forgets the in-app copy, so Ctrl+V never pastes
 * it, and shows the copy-failure refusal through `refuse`.
 */
export function writeCopyMarker(
  session: MarkerSession,
  writeText: ((text: string) => Promise<void>) | undefined,
  refuse: (text: string) => void,
): void {
  const marker = session.clipboard_marker();
  if (marker === "") {
    return;
  }
  const failed = () => {
    try {
      session.clipboard_forget(marker);
    } catch {
      // The session is gone (a document switch): the shared clipboard was dropped with it.
    }
    refuse(COPY_FAILED_NOTICE);
  };
  if (!writeText) {
    failed();
    return;
  }
  try {
    writeText(marker).catch(failed);
  } catch {
    failed();
  }
}
