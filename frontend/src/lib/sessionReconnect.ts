// When the page's session state changes, a relay connection that was opened under the other
// state presented the wrong credential (no ticket after a sign-in, a ticket after a sign-out) and
// reconnects once. Pure of the page: `tests/session_reconnect.test.ts`.

import type { SessionState } from "./relayCredential.ts";

/** The step: `opened` is the state the open connection was prepared under (`null`: no connection
 * to this cloud), `now` the state the page is in. A connection is redone only for a known state
 * that differs from its own; the redone connection is opened under `now`, so it is once. */
export function reconnectStep(
  opened: SessionState | null,
  now: SessionState,
): { reconnect: boolean; opened: SessionState | null } {
  if (opened === null || opened === "unknown" || now === "unknown" || opened === now) {
    return { reconnect: false, opened };
  }
  return { reconnect: true, opened: now };
}
