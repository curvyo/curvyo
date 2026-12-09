// The relay sockets of the page: `openRelaySocket` with the transport rule of the wasm module.

import { wasmLoaded } from "@/lib/wasmState";
import { check_server_address, normalize_server_address, server_shown } from "@/wasm-bindings/curvyo_editor_wasm.js";
import { type RelaySocket, openRelaySocket } from "@/lib/openRelaySocket";
import type { SocketLike } from "@/lib/syncTransport";

/** Opens a relay socket, or returns the refusal as a value. */
export function openChecked(address: string): RelaySocket {
  return openRelaySocket(address, check_server_address);
}

/** The socket factory of a `SyncTransport`: a refused or failed open throws, which the transport
 * reports to its session as a failed attempt (no socket was opened). */
export function relaySocketFor(address: string): SocketLike {
  const opened = openChecked(address);
  if (!opened.ok) {
    throw new Error(opened.refusal || "Could not open the socket.");
  }
  return opened.socket as unknown as SocketLike;
}

/** The refusal text for `address` (empty when it may be dialled): the rule of R-SYS-015. */
export function addressRefusal(address: string): string {
  return check_server_address(address);
}

// The page renders once before the wasm module is ready (a render body that calls into the module
// then throws, React unmounts the app and the page stays blank). What a render body needs of an
// address goes through these three: before the module is ready they answer "nothing yet", and
// the next render has the words. Callbacks and effects, which run after the module is loaded, use
// the plain functions above and below.

/** `normalize_server_address` for a render body: "" until the module is ready. */
export function normalizedAddress(text: string): string {
  return wasmLoaded() ? normalize_server_address(text) : "";
}

/** `addressRefusal` for a render body: "" until the module is ready. */
export function viewRefusal(address: string): string {
  return wasmLoaded() ? check_server_address(address) : "";
}

/** `server_shown` for a render body: the address as it is until the module is ready. */
export function viewShown(address: string): string {
  return wasmLoaded() ? server_shown(address) : address;
}
