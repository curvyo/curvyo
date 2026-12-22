// The page's one `RelayCredentials` and the two ways a connection is prepared with it
// (`specs/yccg-cloud/ux-notes.md` 15.0): a room session (the open workspace, a background
// workspace) names the device group room; the device group names itself. The rules are
// `lib/relayCredential.ts`; the wasm session takes what they decide.

import { type Prepared, RelayCredentials, TICKET_BODY, TICKET_PATH, readTicket } from "@/lib/relayCredential";
import type { HostRaw } from "@/lib/accountApp";
import { FoundingLink } from "@/lib/foundingLink";
import { readFlag } from "@/lib/account";
import type { SessionWatch, SyncSessionPort } from "@/lib/syncTransport";
import { wasmReady } from "@/lib/editorSession";
import { invoke, isTauri } from "@/platform/host";
import { normalize_server_address } from "@/wasm-bindings/curvyo_editor_wasm.js";
import type { WasmDeviceGroup, WasmSession } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** How long a ticket request may take (ms). */
const TICKET_TIMEOUT_MS = 5000;

const signedOutListeners = new Set<() => void>();

/** Tells `listener` whenever a ticket request found the session gone; returns its removal. */
export function onTicketSignedOut(listener: () => void): () => void {
  signedOutListeners.add(listener);
  return () => signedOutListeners.delete(listener);
}

/** The desktop's ticket: the host makes the call with its session bearer and answers only the
 * cloud's own status and body; the bearer never reaches this page. */
async function hostTicket(address: string) {
  try {
    const raw = await invoke<HostRaw>("cloud_ticket", { address });
    return readTicket(raw.status, raw.body);
  } catch {
    return readTicket(0, "");
  }
}

async function fetchTicket(address: string) {
  if (isTauri) {
    return hostTicket(address);
  }
  const controller = new AbortController();
  const timer = window.setTimeout(() => controller.abort(), TICKET_TIMEOUT_MS);
  try {
    const response = await fetch(TICKET_PATH, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: TICKET_BODY,
      credentials: "same-origin",
      cache: "no-store",
      signal: controller.signal,
    });
    return readTicket(response.status, await response.text());
  } catch {
    return readTicket(0, "");
  } finally {
    window.clearTimeout(timer);
  }
}

/** The page's credentials. */
export const relayCredentials = new RelayCredentials({
  fetchTicket,
  desktop: isTauri,
  sameServer: (a, b) => normalize_server_address(a) === normalize_server_address(b),
  hadSession: () => {
    try {
      return readFlag(() => window.localStorage);
    } catch {
      return false;
    }
  },
  onSignedOut: () => {
    for (const listener of signedOutListeners) {
      listener();
    }
  },
});

/** Which account the `Link` of a founding may go to. */
export const foundingLink = new FoundingLink();

/** What a transport reads of the session to reconnect once when it changes (M3). */
export const sessionWatch: SessionWatch = {
  stateFor: (address) => relayCredentials.sessionFor(address),
  onChange: (listener) => relayCredentials.onSessionChange(listener),
};

/** Before a room session's socket to `address`: the device group it names (to its own relay
 * only), who the device is and a ticket (to this page's cloud only). */
export async function prepareSession(session: SyncSessionPort, address: string): Promise<boolean> {
  // Comparing server addresses and the call below are into the wasm module.
  await wasmReady();
  const prepared: Prepared | "retry" = await relayCredentials.prepare(address);
  if (prepared === "retry") {
    return false;
  }
  (session as unknown as WasmSession).sync_prepare(
    prepared.group,
    prepared.who,
    prepared.account,
    prepared.ticket,
    prepared.linkRooms ? "room" : "",
  );
  return true;
}

/** Before the device group's socket: who the device is, a ticket and whether to link the group. */
export async function prepareGroup(session: SyncSessionPort, address: string): Promise<boolean> {
  // Comparing server addresses and the call below are into the wasm module.
  await wasmReady();
  const prepared: Prepared | "retry" = await relayCredentials.prepare(address);
  if (prepared === "retry") {
    return false;
  }
  foundingLink.opens(session, prepared.account);
  (session as unknown as WasmDeviceGroup).sync_prepare(
    prepared.who,
    prepared.account,
    prepared.ticket,
    prepared.linkGroup && foundingLink.mayLink(session) ? "group" : "",
  );
  return true;
}
