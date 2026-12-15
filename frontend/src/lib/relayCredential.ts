// What a relay connection presents to the cloud before it opens (`specs/yccg-cloud/ux-notes.md`
// 15.0, ADR zway notes 2026-12-14): a browser with a session fetches a login ticket for each
// socket (`POST /api/ticket`) and presents it; a device without a session connects without one
// and names its device group instead (Frage n3zg: A). No ticket and no cookie is logged or kept
// here beyond the one call that uses it. Pure of the page: `tests/relayCredential.test.ts`
// covers it with a stand-in for the fetch.

/** The cloud's route for a ticket (ADR zway note 2026-12-14). */
export const TICKET_PATH = "/api/ticket";
/** The cloud's route for the account's linked device group. */
export const ACCOUNT_PATH = "/api/account";

/** The body of the ticket request: exactly `{}`, with a JSON content type (the CSRF rule). */
export const TICKET_BODY = "{}";

/** How long a connection waits for the page to know whether it has a session at all (ms). The
 * `/api/me` call times out at 5 s, so this only ends a wait nobody will answer. */
export const READY_MS = 12_000;

/** Whether this page holds a session; `unknown` until `/api/me` answered (or the backstop ran). */
export type SessionState = "unknown" | "in" | "out";

/** What the cloud answered to a ticket request. */
export type TicketAnswer =
  | { kind: "ticket"; account: Uint8Array; ticket: Uint8Array }
  | { kind: "signed-out" }
  | { kind: "busy" };

/** Who the device is to the cloud (`cloud_access_text::Who`): `ended` is a browser whose session
 * ended, `desktop` the app. */
export type Who = "browser" | "ended" | "desktop";

/** What a connection presents: the device group room it names (hex, `""` for none), who the
 * device is, the ticket with its account (both empty when there is none) and whether this
 * connection also links its room. */
export interface Prepared {
  /** The device group room, named only to the group's own relay (architect review S1). */
  group: string;
  who: Who;
  account: Uint8Array;
  ticket: Uint8Array;
  /** The `Link` of the device group's room is wanted (the person pressed Link). */
  linkGroup: boolean;
  /** The `Link` of every room this device administers is wanted (its group is linked). */
  linkRooms: boolean;
}

const EMPTY = new Uint8Array(0);
const TICKET_TEXT = /^[A-Za-z0-9_-]{43}$/;
const ACCOUNT_TEXT = /^[0-9a-f]{32}$/;

/** The bytes of a base64url text without padding; `null` for anything that is not one. */
export function base64urlBytes(text: string): Uint8Array | null {
  if (!/^[A-Za-z0-9_-]*$/.test(text)) {
    return null;
  }
  const standard = text.replaceAll("-", "+").replaceAll("_", "/");
  const padded = standard + "=".repeat((4 - (standard.length % 4)) % 4);
  try {
    const raw = atob(padded);
    return Uint8Array.from(raw, (c) => c.charCodeAt(0));
  } catch {
    return null;
  }
}

/** The bytes of a lowercase hex text. */
export function hexBytes(text: string): Uint8Array {
  const bytes = new Uint8Array(text.length / 2);
  for (let i = 0; i < bytes.length; i += 1) {
    bytes[i] = Number.parseInt(text.slice(2 * i, 2 * i + 2), 16);
  }
  return bytes;
}

/** Reads the answer of `POST /api/ticket` (`status` 0: no answer). Anything that is not the
 * cloud's ticket or its `signed-out` is "busy": the connection is tried again with the session's
 * backoff, never with a guessed ticket. */
export function readTicket(status: number, text: string): TicketAnswer {
  if (status === 401) {
    return { kind: "signed-out" };
  }
  if (status !== 200) {
    return { kind: "busy" };
  }
  try {
    const parsed: unknown = JSON.parse(text);
    const body = parsed as Record<string, unknown> | null;
    if (body === null || typeof body !== "object") {
      return { kind: "busy" };
    }
    const { ticket, account } = body;
    if (typeof ticket !== "string" || typeof account !== "string") {
      return { kind: "busy" };
    }
    if (!TICKET_TEXT.test(ticket) || !ACCOUNT_TEXT.test(account)) {
      return { kind: "busy" };
    }
    const bytes = base64urlBytes(ticket);
    if (bytes === null || bytes.length !== 32) {
      return { kind: "busy" };
    }
    return { kind: "ticket", account: hexBytes(account), ticket: bytes };
  } catch {
    return { kind: "busy" };
  }
}

/** What `GET /api/account` says that the page uses: the account's linked device group room (hex),
 * `null` when it has none; `undefined` for an answer that is not the cloud's. */
export function readLinkedGroup(text: string): string | null | undefined {
  try {
    const parsed: unknown = JSON.parse(text);
    const body = parsed as Record<string, unknown> | null;
    if (body === null || typeof body !== "object" || !("linked_group" in body)) {
      return undefined;
    }
    const group = body.linked_group;
    if (group === null) {
      return null;
    }
    return typeof group === "string" && ACCOUNT_TEXT.test(group) ? group : undefined;
  } catch {
    return undefined;
  }
}

/** The parts of the page this class reads. */
export interface CredentialDeps {
  /** One `POST /api/ticket` for a connection to the cloud whose relay address is `address`. */
  fetchTicket: (address: string) => Promise<TicketAnswer>;
  /** This is the desktop app: it holds a session only where its Account block found one for the
   * cloud it is told is its place (`setPlace`), and the host makes the call. */
  desktop: boolean;
  /** The page was signed in once and is not now (the flag of ux-notes 14.3). */
  hadSession: () => boolean;
  /** The cloud said "signed out" to a ticket request: the page reads `/api/me` again. */
  onSignedOut: () => void;
  /** Whether two relay addresses are the same server (`normalize_server_address` equal);
   * without it, the same text. */
  sameServer?: (a: string, b: string) => boolean;
}

/** The place and session knowledge of the page, and what each connection presents. */
export class RelayCredentials {
  private place: "unknown" | "cloud" | "none" = "unknown";
  private session: "unknown" | "in" | "out" = "unknown";
  private groupKnown = false;
  private origin = "";
  private groupServer = "";
  private waiters: (() => void)[] = [];
  private readonly deps: CredentialDeps;
  private readonly readyMs: number;
  private linkGroupWanted = false;
  private linkRoomsWanted = false;
  private room = "";
  private readonly sessionListeners = new Set<() => void>();

  constructor(deps: CredentialDeps, readyMs: number = READY_MS) {
    this.deps = deps;
    this.readyMs = readyMs;
    if (deps.desktop) {
      // A desktop that held a session waits for the host's answer about its cloud (the Account
      // block's start check, `setPlace`), as the browser waits for `/api/me`, so its first dial
      // already presents the ticket; one that never did has nothing to wait for and asks nobody
      // until its Account block finds a cloud with a session.
      this.place = deps.hadSession() ? "unknown" : "none";
    }
  }

  /** The page found out whether it is on a cloud's origin, and that origin's relay address. */
  setPlace(onCloud: boolean, address = ""): void {
    this.place = onCloud ? "cloud" : "none";
    this.origin = onCloud ? address : "";
    this.wake();
  }

  private same(a: string, b: string): boolean {
    return a !== "" && b !== "" && (this.deps.sameServer ?? ((x, y) => x === y))(a, b);
  }

  /** The page read `/api/me`: whether it holds a session. */
  setSession(signedIn: boolean): void {
    const before = this.session;
    this.session = signedIn ? "in" : "out";
    this.wake();
    if (before !== this.session) {
      for (const listener of [...this.sessionListeners]) {
        listener();
      }
    }
  }

  /** Tells `listener` whenever the session state changed (unknown, in, out); returns its removal. */
  onSessionChange(listener: () => void): () => void {
    this.sessionListeners.add(listener);
    return () => this.sessionListeners.delete(listener);
  }

  /** What a connection to `address` presents as to a ticket: the session state when the address
   * is this page's cloud (the only relay that gets a ticket), else `"unknown"` (nothing to
   * redo when the session changes). */
  sessionFor(address: string): SessionState {
    return this.place === "cloud" && this.same(address, this.origin) ? this.session : "unknown";
  }

  /** The device group room (hex) of this device, "" when it has none. */
  get groupRoom(): string {
    return this.room;
  }

  /** The page found out which device group this device is in (`""`: none) and the relay address
   * the group lives on, or that it is in another now. Room sessions name the group on every
   * connection to that relay only, so none connects before this. */
  setGroup(room: string, server = ""): void {
    this.room = room;
    this.groupServer = room === "" ? "" : server;
    this.groupKnown = true;
    this.wake();
  }

  /** The person pressed Link: the next connection of the group links it (until `done`). */
  wantGroupLink(wanted: boolean): void {
    this.linkGroupWanted = wanted;
  }

  /** The group is the account's: every connection links the rooms its device administers. */
  wantRoomLinks(wanted: boolean): void {
    this.linkRoomsWanted = wanted;
  }

  private wake(): void {
    const ready = this.known();
    if (!ready) {
      return;
    }
    const waiting = this.waiters;
    this.waiters = [];
    for (const wake of waiting) {
      wake();
    }
  }

  private known(): boolean {
    const who = this.place === "none" || (this.place === "cloud" && this.session !== "unknown");
    return who && this.groupKnown;
  }

  /** Resolves once the page knows whether it has a session; after `readyMs` anyway, so a page
   * that never answers does not hold every connection for ever. */
  ready(): Promise<void> {
    if (this.known()) {
      return Promise.resolve();
    }
    return new Promise((resolve) => {
      const timer = setTimeout(() => {
        this.place = this.place === "unknown" ? "none" : this.place;
        this.session = this.session === "unknown" ? "out" : this.session;
        this.groupKnown = true;
        this.wake();
        resolve();
      }, this.readyMs);
      this.waiters.push(() => {
        clearTimeout(timer);
        resolve();
      });
    });
  }

  /** What the next connection to the relay at `address` presents, or `"retry"` when the cloud
   * could not hand a ticket out now (503, no answer): the connection counts as a failed attempt
   * and is tried again with the session's backoff. A ticket is fetched for each connection and
   * never kept, and only for this page's own cloud (architect review S3: the CSP is the second
   * guard); the device group is named only to its own relay (S1). */
  async prepare(address: string): Promise<Prepared | "retry"> {
    await this.ready();
    const links = { linkGroup: this.linkGroupWanted, linkRooms: this.linkRoomsWanted };
    const group = this.same(address, this.groupServer) ? this.room : "";
    // The desktop is `desktop` until a session of the cloud it connects to says otherwise.
    const own: Who = this.deps.desktop ? "desktop" : "browser";
    if (this.place !== "cloud" || !this.same(address, this.origin)) {
      return { group, who: own, account: EMPTY, ticket: EMPTY, ...links };
    }
    if (this.session === "in") {
      const answer = await this.deps.fetchTicket(this.origin);
      if (answer.kind === "ticket") {
        return { group, who: own, account: answer.account, ticket: answer.ticket, ...links };
      }
      if (answer.kind === "busy") {
        return "retry";
      }
      // The session ended meanwhile: this connection has none, and the page learns it.
      this.session = "out";
      this.deps.onSignedOut();
    }
    const who: Who = this.deps.hadSession() ? "ended" : own;
    return { group, who, account: EMPTY, ticket: EMPTY, linkGroup: false, linkRooms: false };
  }
}
