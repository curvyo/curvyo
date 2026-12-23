// Carries one room probe over one socket (ADR 7xv5 decision 4, the same-cloud check of "Change
// address..."). The probe's rules are Rust's (`WasmRoomProbe`); this file opens the socket through
// the transport rule, moves the bytes, and gives up after 30 seconds or on Cancel.

import type { RelaySocket } from "@/lib/openRelaySocket";

/** The socket an opened `RelaySocket` carries. */
type Socket = Extract<RelaySocket, { ok: true }>["socket"];

/** The parts of `WasmRoomProbe` the carrier uses. */
export interface ProbeLike {
  first_frame(): Uint8Array;
  receive(bytes: Uint8Array): void;
  take_frame(): Uint8Array | undefined;
  /** True once when a relay older than protocol 5 refused the first `Hello`: a new socket. */
  take_restart(): boolean;
  closed(): void;
  verdict(): string;
}

/** How a probe ended: the probe's own verdicts, or why there is none. */
export type ProbeResult =
  | "same-cloud"
  | "not-held"
  | "removed"
  | "not-curvyo"
  | "unanswered"
  | "timed-out"
  | "cancelled"
  | "refused";

/** How long a probe waits for its verdict (ms). */
export const PROBE_LIMIT_MS = 30_000;

/** The timer functions, so a test needs no real clock. */
export interface Timers {
  set(callback: () => void, ms: number): unknown;
  clear(handle: unknown): void;
}

const REAL_TIMERS: Timers = {
  set: (callback, ms) => globalThis.setTimeout(callback, ms),
  clear: (handle) => globalThis.clearTimeout(handle as ReturnType<typeof setTimeout>),
};

/** Runs `probe` against `address`. `open` is `openChecked`: a plain address gets no socket
 * (`refused`) and nothing is sent anywhere. The socket is closed when the probe is done. */
export function runRoomProbe(
  address: string,
  probe: ProbeLike,
  open: (address: string) => RelaySocket,
  signal?: AbortSignal,
  timers: Timers = REAL_TIMERS,
  limitMs: number = PROBE_LIMIT_MS,
): Promise<ProbeResult> {
  return new Promise((resolve) => {
    if (signal?.aborted) {
      resolve("cancelled");
      return;
    }
    let done = false;
    let socket: Socket | null = null;
    const detach = (old: Socket) => {
      old.onopen = null;
      old.onmessage = null;
      old.onclose = null;
      old.onerror = null;
      try {
        old.close(1000);
      } catch {
        // Already closed.
      }
    };
    const finish = (result: ProbeResult) => {
      if (done) {
        return;
      }
      done = true;
      timers.clear(timer);
      signal?.removeEventListener("abort", onAbort);
      if (socket) {
        detach(socket);
      }
      resolve(result);
    };
    const decided = () => {
      const verdict = probe.verdict();
      if (verdict !== "") {
        finish(verdict as ProbeResult);
        return true;
      }
      return false;
    };
    const onAbort = () => finish("cancelled");
    // Opens a socket and carries the probe over it; again when the probe asks for a new one.
    const connect = (): boolean => {
      const opened = open(address);
      if (!opened.ok) {
        finish("refused");
        return false;
      }
      const current = opened.socket;
      socket = current;
      current.binaryType = "arraybuffer";
      let socketOpened = false;
      current.onopen = () => {
        socketOpened = true;
        current.send(probe.first_frame() as BufferSource);
      };
      current.onmessage = (event) => {
        if (!(event.data instanceof ArrayBuffer)) {
          return;
        }
        probe.receive(new Uint8Array(event.data));
        if (probe.take_restart()) {
          detach(current);
          connect();
          return;
        }
        for (let frame = probe.take_frame(); frame; frame = probe.take_frame()) {
          current.send(frame as BufferSource);
        }
        decided();
      };
      const lost = () => {
        // A socket that never opened (no name, no route, a refused TLS handshake) says nothing
        // about the server: it is unreachable, not "not a Curvyo server" (ux-notes 3.3).
        if (!socketOpened) {
          finish("unanswered");
          return;
        }
        probe.closed();
        if (!decided()) {
          finish("unanswered");
        }
      };
      current.onclose = lost;
      current.onerror = lost;
      return true;
    };
    const timer = timers.set(() => finish("timed-out"), limitMs);
    signal?.addEventListener("abort", onAbort);
    if (!connect()) {
      timers.clear(timer);
    }
  });
}
