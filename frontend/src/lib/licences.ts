// The Licences view's data (`specs/0160-embroidery` criterion 124, `adrs.md` EM36): the entries
// the wasm's `licences_json` gives, compiled in at build time; nothing is fetched.
import { claimPane, registerPaneCloser, releasePane } from "./sidePaneStore.ts";

/** One entry of the Licences view. */
export interface LicenceEntry {
  name: string;
  spdx: string;
  /** The upstream address, plain text (UX E49). */
  source?: string;
  commit?: string;
  copyright?: string;
  /** The ported or transliterated files, one per line. */
  files: string[];
  /** The crate's notice as written (with further notices it carries, such as networkx's). */
  notice?: string;
  licenceText: string;
}

/** The entries of `json`; a broken entry is left out. */
export function readLicences(json: string): LicenceEntry[] {
  let value: unknown;
  try {
    value = JSON.parse(json);
  } catch {
    return [];
  }
  if (!Array.isArray(value)) return [];
  const text = (v: unknown) => (typeof v === "string" ? v : undefined);
  return value.flatMap((e: unknown) => {
    if (typeof e !== "object" || e === null) return [];
    const r = e as Record<string, unknown>;
    const name = text(r.name);
    const spdx = text(r.spdx);
    const licenceText = text(r.licenceText);
    if (!name || !spdx || licenceText === undefined) return [];
    const files = Array.isArray(r.files) ? r.files.filter((f): f is string => typeof f === "string") : [];
    return [{ name, spdx, source: text(r.source), commit: text(r.commit), copyright: text(r.copyright), files, notice: text(r.notice), licenceText }];
  });
}

let open = false;
const listeners = new Set<() => void>();

function changed(): void {
  for (const listener of listeners) listener();
}

/** Whether the Licences pane is open. */
export function licencesOpen(): boolean {
  return open;
}

/** Listens to the pane opening and closing. */
export function subscribeLicences(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Closes the pane. */
export function closeLicences(): void {
  if (!open) return;
  open = false;
  releasePane("licences");
  changed();
}

/** The File tab's opener (UX 24.2): a toggle; opening closes the other side pane. */
export function toggleLicences(): void {
  if (open) {
    closeLicences();
    return;
  }
  open = true;
  claimPane("licences");
  changed();
}

registerPaneCloser("licences", closeLicences);
