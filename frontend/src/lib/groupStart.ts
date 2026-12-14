// The order in which a page resumes its saved device group: the wasm module first, then the
// resume, and an answer for the relay credentials on every path (`specs/yccg-cloud` b2a UX fixes).

/** What the start of the page found: no group, a resumed group, or that the page moved on. */
export type GroupStart<G> = { kind: "none" } | { kind: "group"; group: G } | { kind: "cancelled" };

export interface GroupStartDeps<S, K, G> {
  /** Resolves once the wasm module is initialised; the resume is a call into it. */
  wasmReady: () => Promise<void>;
  readSaved: () => Promise<S | null>;
  keys: (saved: S) => Promise<K | null>;
  resume: (saved: S, keys: K) => G | null;
  cancelled: () => boolean;
  /** The saved group is about to be resumed (its record is kept for the next save). */
  found?: (saved: S) => void;
}

/** Reads the saved group, waits for the wasm module and resumes it. Never throws: a resume that
 * fails is "no group", so the caller names no group and no connection waits for one. */
export async function startGroup<S, K, G>(deps: GroupStartDeps<S, K, G>): Promise<GroupStart<G>> {
  try {
    const saved = await deps.readSaved();
    if (deps.cancelled()) {
      return { kind: "cancelled" };
    }
    if (!saved) {
      return { kind: "none" };
    }
    const keys = await deps.keys(saved);
    if (deps.cancelled()) {
      return { kind: "cancelled" };
    }
    if (!keys) {
      return { kind: "none" };
    }
    // The browser store answers long before the wasm module is loaded.
    await deps.wasmReady();
    if (deps.cancelled()) {
      return { kind: "cancelled" };
    }
    deps.found?.(saved);
    const group = deps.resume(saved, keys);
    return group ? { kind: "group", group } : { kind: "none" };
  } catch {
    return deps.cancelled() ? { kind: "cancelled" } : { kind: "none" };
  }
}
