// The one place that opens a relay WebSocket (R-SYS-015, ADR 7xv5 decision 3): the address goes
// through the transport rule first, so a plain `ws://` or `http://` address that is not on this
// computer never gets a socket and no name is looked up. A source guard test
// (`tests/noDirectWebSocket.test.ts`) fails on the word of the socket class, or of any other way
// to open a connection from the page, in any other file of `src`: this file is the only one that
// names the class, and the type and the open state below are how everything else spells them.

/** The type of a relay socket, for the code that holds one. */
export type RelayWebSocket = WebSocket;

/** `readyState` of an open socket (the class's `OPEN`). */
export const SOCKET_OPEN = 1;

/** The rule: the refusal text of an address that may not be dialled, empty when it may. */
export type AddressCheck = (address: string) => string;

/** The socket, or why there is none: the rule's text, or that the page could not build one. */
export type RelaySocket =
  | { ok: true; socket: RelayWebSocket }
  | { ok: false; kind: "plain"; refusal: string }
  | { ok: false; kind: "failed"; refusal: "" };

/** Opens `address` as a relay socket after `check` passed it; never throws. `create` is the
 * socket constructor (the browser's `WebSocket`; a test passes a stand-in). */
export function openRelaySocket(
  address: string,
  check: AddressCheck,
  create: (address: string) => RelayWebSocket = (to) => new WebSocket(to),
): RelaySocket {
  const refusal = check(address);
  if (refusal !== "") {
    return { ok: false, kind: "plain", refusal };
  }
  try {
    return { ok: true, socket: create(address) };
  } catch {
    // A malformed address or a scheme the page may not use.
    return { ok: false, kind: "failed", refusal: "" };
  }
}
