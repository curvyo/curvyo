// The order and the guards of the desktop's account start (`specs/yccg-cloud` b3 UX second pass):
// the host answers `cloud_me` in under a second and the wasm module is ready only after that, so
// nothing may read a text from the module before it is, and no text call may throw into a render.
// Pure, so `tests/desktop_start.test.ts` covers it without a bundler.

import type { Me } from "./account.ts";

/** `answer` once `ready` has resolved too; `null` when the module never becomes ready. The ask
 * itself starts at once, so the wait is the longer of the two, not their sum. */
export async function afterReady<T>(ready: () => Promise<void>, answer: Promise<T | null>): Promise<T | null> {
  const [got, ok] = await Promise.all([answer, ready().then(() => true, () => false)]);
  return ok ? got : null;
}

/** A text from the module, or `fallback` when the call throws (a module that is not ready): one
 * failing text call never takes the page down. */
export function safeText(read: () => string, fallback = ""): string {
  try {
    return read();
  } catch {
    return fallback;
  }
}

/** Whether the session of the desktop ended on the cloud's word: it was signed in at the last check
 * and is not now, and the person did not press Sign out. */
export function endedElsewhere(before: Me | null, now: Me, voluntary: boolean): boolean {
  return before?.signedIn === true && !now.signedIn && !voluntary;
}

/** What the cloud-origin hook does at start: the desktop leaves the place to its Account block
 * (which holds the connections until the host answered), a browser off a secure context has no
 * cloud, any other asks its own origin. */
export type OriginStart = "desktop" | "off" | "ask";

export function originStart(isTauri: boolean, secure: boolean): OriginStart {
  if (isTauri) {
    return "desktop";
  }
  return secure ? "ask" : "off";
}
