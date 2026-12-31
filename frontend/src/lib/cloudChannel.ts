// The end-to-end channel to one connector through the cloud (`specs/yccg-cloud` plan D3.2,
// ux-notes 22.4 to 22.7): the machine room's socket (`openRelaySocket` through the page's rule),
// the wasm machine room session (`WasmMachineRoom`), and the connector's greeting. One channel per
// enrolled connector and page; the link store's reads open it, a lost channel opens again by the
// same rule, a channel that failed to verify waits 60 s (Proposal D10).
//
// No React and no `@/` import: the wasm room and the socket are passed in, so the tests drive it
// with stand-ins.
import type { CloudChannel, CloudGreeting, CloudState, ConnectorMessage } from "./connectorTransport.ts";
import { APP_PROTOCOL, type MachineSummary, type StatusMessage } from "./connectorText.ts";

/** The calls of `WasmMachineRoom` this module uses. */
export interface MachineRoomLike {
  next_send(): Uint8Array | undefined;
  receive(bytes: Uint8Array, now: number): string;
  open_channel(now: number, entropy: Uint8Array): string;
  send_message(text: string, priority: boolean): string;
  send_keyring_entries(): string;
  close_channel(): string;
  tick(now: number): string;
  admitted(): boolean;
  has_channel(): boolean;
  connector_in_room(): boolean;
  /** This device's role in the room: `owner`, `member` or empty. */
  role?(): string;
  /** Links the room to `account` (16 bytes) as a machine room once this device is admitted as an
   * owner: the ticket frame goes first, the signed `Link{machine}` after the admission. */
  link_to_account?(account: Uint8Array): void;
  /** An owner's switch-over to the connector's next identity after a rotation (criterion 80 v). */
  move_connector?(nextHex: string, lanSpkiHex: string, nonce: Uint8Array): string;
  free?(): void;
}

/** The calls of the relay socket this module uses. */
export interface SocketLike {
  binaryType: string;
  readyState: number;
  send(bytes: Uint8Array): void;
  close(): void;
  onopen: (() => void) | null;
  onmessage: ((event: { data: ArrayBuffer | Uint8Array }) => void) | null;
  onclose: (() => void) | null;
  onerror: (() => void) | null;
}

export interface CloudChannelDeps {
  /** A fresh room session (the `Hello` waits in its outbox); `null` when the bytes are wrong. */
  room: () => MachineRoomLike | null;
  /** The machine room's socket, or `null` when the page may not open one. */
  socket: () => SocketLike | null;
  /** This browser's login ticket for the cloud, `null` when signed out. Sent once per channel as
   * the connection's first frame so an owner's session links a machine room enrolled before the
   * account link (UX review S1), and only when `knownOwner` says this device knows itself as an
   * admin of the room (Frage 7zr0: B); a failure or refusal never ends the channel (it dials again
   * without the ticket). Omitted: no ticket is ever sent. */
  ticket?: () => Promise<{ frame: Uint8Array; account: Uint8Array } | null>;
  /** Whether this device knows itself as an admin of the room: read at each dial (no ticket
   * request without it), set at each verified channel from the room's keyring (cleared when it
   * shows no admin role). A wrong `true` only makes a dial send a ticket; the room's own admin
   * check still gates the `Link`. Omitted: no ticket is ever sent. */
  knownOwner?: { get: () => boolean; set: (owner: boolean) => void };
  now: () => number;
  random: (n: number) => Uint8Array;
  /** The member-list heads the room verified a channel with (review M1); the page writes them into its slot of the devices list. */
  heads?: (heads: string[]) => void;
  timers?: { set: (run: () => void, ms: number) => unknown; clear: (handle: unknown) => void; every: (run: () => void, ms: number) => unknown };
}

/** How long a channel that failed to verify is not opened again by itself (Proposal D10). */
export const NOT_VERIFIED_PAUSE_MS = 60_000;
/** How long an open waits for the greeting. */
export const OPEN_MS = 15_000;
/** How long the login ticket is waited for; later the first dial goes without it, so the Hello and
 * a Stop are never held back longer. */
export const TICKET_MS = 3_000;

/** Where the status of a connector that has listed no machine is kept. */
const UNNAMED = "";

const REAL_TIMERS = {
  set: (run: () => void, ms: number) => setTimeout(run, ms),
  clear: (handle: unknown) => {
    clearTimeout(handle as ReturnType<typeof setTimeout>);
    clearInterval(handle as ReturnType<typeof setInterval>);
  },
  every: (run: () => void, ms: number) => setInterval(run, ms),
};

type RoomEvent =
  | { kind: "admitted" }
  | { kind: "refused"; reason: string }
  | { kind: "owner"; name: string }
  | { kind: "record"; name: string; fingerprint: string; lanSpki: string | null }
  | { kind: "ready" }
  | { kind: "heads"; heads: string[] }
  | { kind: "message"; text: string }
  | { kind: "ended"; word: string };

/** The state a relay refusal means. */
export function refusalState(reason: string): CloudState {
  switch (reason) {
    case "account-disabled":
      return "ownerDisabled";
    case "deleted":
      return "deleted";
    case "removed":
    case "not-a-member":
      return "removed";
    case "protocol":
      return "cloudTooOld";
    default:
      return "lost";
  }
}

/** The state a channel's end word means; `null` for one the app opens again at once. */
export function endState(word: string): CloudState | null {
  switch (word) {
    case "offline":
      return "offline";
    case "not-verified":
      return "notVerified";
    case "limited":
      return null;
    default:
      return "lost";
  }
}

/** The channel to one connector. */
export function createCloudChannel(deps: CloudChannelDeps): CloudChannel & {
  owner(): string | null;
  lanSpki(): string | null;
  close(): void;
} {
  const timers = deps.timers ?? REAL_TIMERS;
  const handlers = new Set<(event: { message: ConnectorMessage } | { state: CloudState }) => void>();
  let room: MachineRoomLike | null = null;
  let socket: SocketLike | null = null;
  let ticker: unknown = null;
  let state: CloudState = "connecting";
  let record: { name: string; fingerprint: string; lanSpki: string | null } | null = null;
  let owner: string | null = null;
  let pausedUntil = 0;
  let greeting: Partial<CloudGreeting> = {};
  /** The connector's machines, the latest status of each, and those whose first answer is still
   * awaited (ADR r7rs, `specs/0177` MM14); `null` before the list. */
  let machines: MachineSummary[] | null = null;
  let statuses: Record<string, StatusMessage> = {};
  let awaited = new Set<string>();
  let waiters: ((value: CloudGreeting | CloudState) => void)[] = [];
  // The account link rides on the first dial only; a refusal of a connection that carried the
  // ticket dials again without it (nothing the cloud does about the link ends the channel).
  let linkTried = false;
  let ticketPending = false;
  let ticketFrame: Uint8Array | null = null;
  let ticketOnWire = false;
  // Set when a ready channel's connection was refused: the ticketless redial opens the channel
  // again without anyone asking (Stop and Pause must work again at once).
  let reopen = false;

  const setState = (next: CloudState) => {
    if (state === next) return;
    state = next;
    handlers.forEach((h) => h({ state: next }));
    if (next !== "ready" && next !== "connecting") settle(next);
  };

  const settle = (value: CloudGreeting | CloudState) => {
    const now = waiters;
    waiters = [];
    now.forEach((w) => w(value));
  };

  const flush = () => {
    if (!room || !socket || socket.readyState !== 1 || ticketPending) return;
    if (ticketFrame) {
      socket.send(ticketFrame);
      ticketFrame = null;
      ticketOnWire = true;
    }
    for (let bytes = room.next_send(); bytes !== undefined; bytes = room.next_send()) socket.send(bytes);
  };

  const only = (): string | null => (machines?.length === 1 ? machines[0].id : null);

  /** Sends a request; one about a machine that names none is about the connector's only one. */
  const post = (message: ConnectorMessage, priority: boolean) => {
    if (!room) return;
    const connectors = message.type === "GetLogSince" && message.log === "Admin";
    const machine = message.machine ?? only();
    const named = connectors || machine === null ? message : { ...message, machine };
    handle(room.send_message(JSON.stringify(named), priority));
  };

  /** What the channel learnt so far, as the greeting of an open one. */
  const greetingNow = (): CloudGreeting => {
    const mine = machines?.length === 1 ? machines[0] : undefined;
    const status = machines === null || mine ? statuses[mine?.id ?? UNNAMED] : undefined;
    const jobs = Object.fromEntries((machines ?? []).map((m) => [m.id, m.jobs_head ?? null]));
    return {
      connectorName: greeting.connectorName ?? record?.name ?? "",
      version: greeting.version ?? "",
      protocol: greeting.protocol ?? 0,
      role: greeting.role ?? "Member",
      clientName: greeting.clientName ?? "",
      ownerLabel: owner,
      controllerInfo: (mine?.controller ?? null) as CloudGreeting["controllerInfo"],
      formats: mine?.formats ?? null,
      frame: mine?.frame ?? null,
      status: status ?? null,
      ...(machines === null ? {} : { machines }),
      statuses: { ...statuses },
      logHeads: { admin: greeting.logHeads?.admin ?? null, machines: jobs },
    };
  };

  /** The channel is ready once every machine of the first list answered, or a status came that
   * needed no list. */
  const readyOnceAnswered = () => {
    if (state === "ready" || awaited.size > 0) return;
    setState("ready");
    settle(greetingNow());
  };

  const forgetMachines = () => {
    greeting = {};
    machines = null;
    statuses = {};
    awaited = new Set();
  };

  /** A list of machines: a new one is asked for its status, a removed one is forgotten. */
  const takeMachines = (entries: MachineSummary[]) => {
    const known = new Set((machines ?? []).map((m) => m.id));
    machines = entries;
    const ids = new Set(entries.map((m) => m.id));
    statuses = Object.fromEntries(Object.entries(statuses).filter(([id]) => ids.has(id)));
    awaited = new Set([...awaited].filter((id) => ids.has(id)));
    const fresh = entries.filter((m) => !known.has(m.id));
    fresh.forEach((m) => awaited.add(m.id));
    fresh.forEach((m) => post({ type: "GetStatus", machine: m.id }, false));
    readyOnceAnswered();
  };

  const onMessage = (message: ConnectorMessage) => {
    const about = typeof message.machine === "string" ? message.machine : only();
    // An event of a machine the connector does not list is nobody's.
    if (about !== null && machines !== null && !machines.some((m) => m.id === about)) return;
    switch (message.type) {
      case "Hello":
        greeting.version = String(message.version ?? "");
        greeting.protocol = Number(message.protocol ?? 0);
        // An older connector refuses this app's `Hello` and closes the channel.
        if (greeting.protocol < APP_PROTOCOL) setState("connectorTooOld");
        break;
      case "Machines":
        takeMachines((message.machines ?? []) as MachineSummary[]);
        break;
      case "Welcome": {
        greeting.connectorName = String(message.connector_name ?? record?.name ?? "");
        greeting.logHeads = (message.log_heads ?? null) as CloudGreeting["logHeads"];
        // A rotation waits for an owner's app (adrs.md §d.2.9): this one moves the room to the
        // connector's next identity; the relay then refuses the old one.
        const cloud = (message.cloud ?? null) as { rotation_next?: string; lan_spki_sha256?: string } | null;
        if (cloud?.rotation_next && room?.role?.() === "owner" && room.move_connector) {
          handle(room.move_connector(cloud.rotation_next, cloud.lan_spki_sha256 ?? "", deps.random(24)));
        }
        break;
      }
      case "Authenticated":
        greeting.role = message.role === "Owner" ? "Owner" : "Member";
        greeting.clientName = String(message.client_name ?? "");
        break;
      case "Error":
        // The connector has not seen this device's latest keyring change (criterion 75).
        if (message.code === "KeyringBehind" && room) {
          handle(room.send_keyring_entries());
        }
        // A machine that cannot say its status does not hold the others back.
        if (about !== null && awaited.delete(about)) readyOnceAnswered();
        break;
      case "Status":
        if (about === null && machines !== null) break;
        // A later open of the ready channel answers with the connector's latest status, never
        // the first one (UX review M6, M9: a stale "Running" after a Stop, an empty block after
        // a Pause).
        statuses[about ?? UNNAMED] = message as unknown as StatusMessage;
        if (about !== null) awaited.delete(about);
        readyOnceAnswered();
        break;
    }
    handlers.forEach((h) => h({ message }));
  };

  const handle = (json: string) => {
    let events: RoomEvent[] = [];
    try {
      events = JSON.parse(json) as RoomEvent[];
    } catch {
      events = [];
    }
    for (const event of events) {
      switch (event.kind) {
        case "admitted":
          break;
        case "refused":
          if (ticketOnWire) {
            redialWithoutTicket(state === "ready");
            return;
          }
          setState(refusalState(event.reason));
          break;
        case "owner":
          owner = event.name === "" ? null : event.name;
          break;
        case "record":
          record = { name: event.name, fingerprint: event.fingerprint, lanSpki: event.lanSpki };
          break;
        case "ready":
          break;
        case "heads":
          // Keeping the heads is the page's business; a failure there never ends the channel.
          try {
            deps.heads?.(event.heads);
          } catch {
            // The heads return at the next verified channel.
          }
          // A verified, pin-checked keyring is the only source of the owner flag.
          try {
            const role = room?.role?.();
            if (role !== undefined) deps.knownOwner?.set(role === "owner");
          } catch {
            // No storage: the flag stays as it was.
          }
          break;
        case "message":
          try {
            onMessage(JSON.parse(event.text) as ConnectorMessage);
          } catch {
            // A frame that is not JSON is the connector's fault; nothing reads it.
          }
          break;
        case "ended": {
          forgetMachines();
          const next = endState(event.word);
          if (next === "notVerified") pausedUntil = deps.now() + NOT_VERIFIED_PAUSE_MS;
          setState(next ?? "lost");
          break;
        }
      }
    }
    if (room && room.admitted() && record !== null && !room.connector_in_room()) setState("enrolledElsewhere");
    if (room && room.admitted() && record !== null && room.connector_in_room() && !room.has_channel() && (waiters.length > 0 || reopen)) {
      openChannel();
    }
    flush();
  };

  const openChannel = () => {
    if (!room) return;
    reopen = false;
    forgetMachines();
    setState("connecting");
    handle(room.open_channel(deps.now(), deps.random(32)));
  };

  const redialWithoutTicket = (wasReady: boolean) => {
    ticketOnWire = false;
    if (wasReady) {
      // The room the channel ran on is gone: nothing ready is left to show, and `send` drops.
      forgetMachines();
      reopen = true;
      setState("lost");
    }
    const old = socket;
    socket = null;
    old?.close();
    dial(false);
  };

  const dial = (withTicket = true) => {
    room?.free?.();
    room = deps.room();
    socket = room ? deps.socket() : null;
    ticketPending = false;
    ticketFrame = null;
    if (!room || !socket) {
      setState("lost");
      return;
    }
    const s = socket;
    const dialled = room;
    if (withTicket && deps.ticket && !linkTried && dialled.link_to_account && deps.knownOwner?.get()) {
      linkTried = true;
      ticketPending = true;
      let timer: unknown = null;
      const limit = new Promise<null>((resolve) => {
        timer = timers.set(() => resolve(null), TICKET_MS);
      });
      void Promise.race([deps.ticket().catch(() => null), limit])
        .then((ticket) => {
          timers.clear(timer);
          if (room !== dialled) return;
          ticketPending = false;
          if (ticket) {
            dialled.link_to_account?.(ticket.account);
            ticketFrame = ticket.frame;
          }
          flush();
        });
    }
    s.binaryType = "arraybuffer";
    s.onopen = () => flush();
    s.onmessage = (event) => {
      if (!room || socket !== s) return;
      const bytes = event.data instanceof Uint8Array ? event.data : new Uint8Array(event.data);
      handle(room.receive(bytes, deps.now()));
    };
    s.onclose = () => {
      if (socket !== s) return;
      socket = null;
      room?.free?.();
      room = null;
      if (state === "ready" || state === "connecting") setState("lost");
    };
    s.onerror = () => undefined;
    if (ticker === null) {
      ticker = timers.every(() => {
        if (room) handle(room.tick(deps.now()));
      }, 1000);
    }
  };

  return {
    record: () => (record ? { name: record.name, fingerprint: record.fingerprint } : null),
    owner: () => owner,
    lanSpki: () => record?.lanSpki ?? null,
    state: () => state,
    open(ms = OPEN_MS): Promise<CloudGreeting | CloudState> {
      if (state === "ready") return Promise.resolve(greetingNow());
      if (state === "notVerified" && deps.now() < pausedUntil) return Promise.resolve(state);
      if (state === "ownerDisabled" || state === "deleted" || state === "removed" || state === "cloudTooOld" || state === "connectorTooOld") {
        return Promise.resolve(state);
      }
      const answer = new Promise<CloudGreeting | CloudState>((resolve) => {
        waiters.push(resolve);
        const timer = timers.set(() => {
          waiters = waiters.filter((w) => w !== resolve);
          resolve(state === "ready" ? "lost" : state === "connecting" ? "offline" : state);
        }, ms);
        void timer;
      });
      if (!room || !socket) {
        setState("connecting");
        dial();
      } else if (room.admitted() && record !== null && !room.has_channel()) {
        openChannel();
      }
      return answer;
    },
    send(message: ConnectorMessage, priority = false) {
      // A lost channel has no room to send on; the caller's state read says so (never "sent").
      if (!room || state === "lost") return;
      post(message, priority);
    },
    subscribe(handler) {
      handlers.add(handler);
      return () => void handlers.delete(handler);
    },
    close() {
      if (room) handle(room.close_channel());
      if (ticker !== null) timers.clear(ticker);
      ticker = null;
      socket?.close();
      socket = null;
      room?.free?.();
      room = null;
    },
  };
}
