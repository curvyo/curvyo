// The page's enrolled connectors (`specs/yccg-cloud` plan D3.2, D3.3; adrs.md §d.2.12): one
// channel per machine room, the profiles bound to it, and which way each profile goes (criterion
// 92). The link store's routing host asks `cloudTransportOf`; the Connectors section and the
// Connector pick read `connectorsStore`.
import {
  WasmMachineRoom,
  connector_cloud_text,
  connector_cloud_word,
  connector_log_continues,
  connector_min_version,
  connector_version_ok,
  machine_file_check,
  machine_job_messages,
} from "@/wasm-bindings/curvyo_editor_wasm.js";
import { type LogWarning, headStore, onWelcomeHeads } from "@/lib/connectorLogHeads";
import { connectorMachine } from "@/lib/connectorMachine";
import type { MachineSummary } from "@/lib/connectorText";
import { createEnrolBind } from "@/lib/enrolBind";
import { createMachinePins } from "@/lib/machinePins";
import { ownerFlag } from "@/lib/machineOwnerFlag";
import { createCloudChannel } from "@/lib/cloudChannel";
import { type CloudState, type ConnectorTransport, LAN_TEST_MS, choosePath, createCloudTransport, sameConnector } from "@/lib/connectorTransport";
import { openChecked } from "@/lib/relaySocket";
import { ticketFor } from "@/lib/backupLinks";
import type { SocketLike } from "@/lib/cloudChannel";

/** One `machines` entry of the devices list: `genesis` pins the room's member list (64 hex), `null`
 * for an entry written without one (no channel opens to it, review M1). */
export interface MachineEntry {
  room: string;
  label: string;
  profiles: string[];
  genesis?: string | null;
  /** The carried heads of the room's member list: the union of every group device's slot. */
  heads?: string[];
}

/** The old per-browser store of the member-list heads (until 2026-12-24); the heads now live in the
 * devices list (`machine_heads`, adrs.md §d.7 A1), so the key is removed once at start. */
const OLD_HEADS_KEY = "curvyo.machineRoomHeads";

/** The pin of each enrolled room, `{genesis, heads}` from the devices list; a verified channel's
 * heads go into this device's own slot through `headsWriter`. */
let headsWriter: ((room: string, headsJson: string) => unknown) | null = null;
const pins = createMachinePins(() => headsWriter);

if (typeof window !== "undefined") {
  try {
    window.localStorage.removeItem(OLD_HEADS_KEY);
  } catch {
    // No storage (a private window): nothing was kept there.
  }
}

/** One enrolled connector as the page knows it. */
export interface ConnectorRow {
  room: string;
  label: string;
  profiles: string[];
  state: CloudState;
  fingerprint: string;
  owner: string | null;
  role: "Owner" | "Member" | null;
  version: string;
  status: { name: string; percent: number | null } | null;
  /** The connector's machines as its channel last listed them; `null` before. */
  machines: MachineSummary[] | null;
  /** The last Rotate credentials of this app session (ux-notes 22.9): the apps that must pair
   * again, or the failure's cause; `null` before one. */
  rotated: { unpaired: string[] } | { cause: string } | null;
  /** An owner's warning that the connector's logs no longer continue what this device saw
   * (criterion 81), until OK. */
  logWarning: LogWarning | null;
  /** The connector held a start for this device's keyring change for 5 s (criterion 75). */
  behind: boolean;
}

/** How long a start may wait for the keyring before the row says so (Proposal D14). */
const BEHIND_MS = 5_000;

const heads = headStore(typeof window === "undefined" ? null : window.localStorage);

/** `GetLogSince` through `channel`: the raw lines, `null` without an answer in 10 s. */
function logSince(channel: Channel, log: "Admin" | "Jobs", n: number, machine?: string): Promise<string[] | null> {
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      off();
      resolve(null);
    }, 10_000);
    const off = channel.subscribe((event) => {
      if ("state" in event) return;
      if (event.message.type !== "LogLines" && event.message.type !== "Error") return;
      if (machine !== undefined && event.message.machine !== machine) return;
      clearTimeout(timer);
      off();
      resolve(event.message.type === "LogLines" ? ((event.message.lines as string[]) ?? []) : null);
    });
    channel.send({ type: "GetLogSince", log, n, ...(machine === undefined ? {} : { machine }) });
  });
}

/** An owner's channel opened: its log heads against this device's (criterion 81). */
async function checkLogs(room: string, channel: Channel): Promise<void> {
  const greeting = await channel.open();
  if (typeof greeting === "string" || greeting.role !== "Owner" || !greeting.logHeads) return;
  const warning = await onWelcomeHeads(room, greeting.logHeads, Math.floor(Date.now() / 1000), heads, {
    since: (log, n, machine) => logSince(channel, log, n, machine),
    continues: (seen, lines, now) => connector_log_continues(JSON.stringify(seen), JSON.stringify(lines), JSON.stringify(now)),
  });
  const row = rows.get(room);
  if (!row) return;
  rows.set(room, { ...row, logWarning: warning });
  emit();
}

/** OK on the log warning: this device stores the connector's heads now. */
export function acceptLogHeads(room: string): void {
  const row = rows.get(room);
  if (!row?.logWarning) return;
  heads.set(room, { heads: row.logWarning.heads, at: Math.floor(Date.now() / 1000) });
  rows.set(room, { ...row, logWarning: null });
  emit();
}

type Channel = ReturnType<typeof createCloudChannel>;

interface Group {
  server: string;
  identity: Uint8Array;
  clientName: string;
}

const channels = new Map<string, Channel>();
const transports = new Map<string, ConnectorTransport>();
/** The profiles whose path is the cloud (the others go to the host). */
const cloudProfiles = new Map<string, string>();
const rows = new Map<string, ConnectorRow>();
const listeners = new Set<() => void>();
let group: Group | null = null;
let snapshot: ConnectorRow[] = [];
/** The group's write of a profile's binding; `null` while this device is in no group on a cloud. */
let binder: ((profileId: string, room: string) => void) | null = null;

const emit = () => {
  // A new array each time: the pick re-reads `inCloudGroup` with it.
  snapshot = [...rows.values()].sort((a, b) => a.room.localeCompare(b.room));
  listeners.forEach((l) => l());
};

const unhex = (text: string): Uint8Array => new Uint8Array((text.match(/../g) ?? []).map((b) => parseInt(b, 16)));

const random = (n: number) => crypto.getRandomValues(new Uint8Array(n));

function channelOf(room: string): Channel | null {
  const found = channels.get(room);
  if (found) return found;
  const g = group;
  if (g === null) return null;
  const channel = createCloudChannel({
    room: () =>
      WasmMachineRoom.connect(g.identity, unhex(room), g.server, g.clientName, pins.genesis(room), pins.headsJson(room), Date.now()) ??
      null,
    heads: (accepted) => pins.onHeads(room, accepted),
    ticket: () => ticketFor(g.server),
    knownOwner: ownerFlag(typeof window === "undefined" ? null : window.localStorage, g.server, room),
    socket: () => {
      const opened = openChecked(g.server);
      return opened.ok ? (opened.socket as unknown as SocketLike) : null;
    },
    now: () => Date.now(),
    random,
  });
  let behindTimer: ReturnType<typeof setTimeout> | null = null;
  /** One status names one machine: a connector with several shows none on its row. */
  let several = false;
  const clearBehind = () => {
    if (behindTimer !== null) clearTimeout(behindTimer);
    behindTimer = null;
    const row = rows.get(room);
    if (row?.behind) rows.set(room, { ...row, behind: false });
  };
  channel.subscribe((event) => {
    const row = rows.get(room);
    if (!row) return;
    if ("state" in event) {
      rows.set(room, { ...row, state: event.state, owner: channel.owner(), fingerprint: channel.record()?.fingerprint ?? row.fingerprint });
      if (event.state === "ready") {
        clearBehind();
        void checkLogs(room, channel);
      }
      emit();
      return;
    }
    const m = event.message;
    if (m.type === "Error" && m.code === "KeyringBehind" && behindTimer === null) {
      behindTimer = setTimeout(() => {
        behindTimer = null;
        const now = rows.get(room);
        if (now) rows.set(room, { ...now, behind: true });
        emit();
      }, BEHIND_MS);
    }
    if (m.type === "Status" && (m.state as { name: string }).name !== "Ready") clearBehind();
    if (m.type === "Hello") rows.set(room, { ...row, version: String(m.version ?? "") });
    if (m.type === "Authenticated") rows.set(room, { ...row, role: m.role === "Owner" ? "Owner" : "Member" });
    if (m.type === "Machines") {
      const machines = (m.machines ?? []) as MachineSummary[];
      several = machines.length !== 1;
      rows.set(room, { ...rows.get(room)!, machines, ...(several ? { status: null } : {}) });
    }
    if (m.type === "Status" && !several) {
      const state = m.state as { name: string };
      const job = m.job as { line: number; lines: number } | null;
      const percent = job && job.lines > 0 ? Math.floor((job.line * 100) / job.lines) : null;
      rows.set(room, { ...rows.get(room)!, status: { name: state.name, percent } });
    }
    emit();
  });
  channels.set(room, channel);
  return channel;
}

/** The footer's Send job... through the cloud: the browser's file pick, read as text (`0064` §8:
 * a byte outside UTF-8 becomes U+FFFD, which the connector refuses as not plain ASCII). */
function pickJobFile(): Promise<{ name: string; text: string } | null | "unreadable"> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".gcode,.nc,.ngc,.txt";
    input.addEventListener("cancel", () => resolve(null), { once: true });
    input.addEventListener(
      "change",
      () => {
        const file = input.files?.[0];
        if (!file) {
          resolve(null);
          return;
        }
        file.text().then(
          (text) => resolve({ name: file.name, text }),
          () => resolve("unreadable"),
        );
      },
      { once: true },
    );
    input.click();
  });
}

function transportOf(room: string, profileId: string): ConnectorTransport | null {
  const key = `${room}:${profileId}`;
  const found = transports.get(key);
  if (found) return found;
  const channel = channelOf(room);
  if (!channel) return null;
  const transport = createCloudTransport(profileId, channel, {
    jobMessages: (jobId, name, text, dialect, mode, stepUm, tools) =>
      JSON.parse(
        machine_job_messages(jobId, name, text, dialect, mode, stepUm ?? undefined, tools ? JSON.stringify(tools) : undefined),
      ) as string[],
    fileCheck: (text, canonical) =>
      JSON.parse(machine_file_check(text, canonical ? JSON.stringify(canonical) : undefined)) as
        | { kind: "plain" }
        | { kind: "canonical" }
        | { kind: "refused"; text: string },
    newJobId: () => crypto.randomUUID(),
    machine: () => connectorMachine(profileId),
    word: (k) => connector_cloud_word(k) || k,
    versionOk: (version) => connector_version_ok(version),
    updateText: (name, has) => connector_cloud_text("update-connector", name, has, connector_min_version()),
    pickFile: pickJobFile,
  });
  transports.set(key, transport);
  return transport;
}

/** The routing host's question: the cloud transport of `profileId`, `null` for the host. */
export function cloudTransportOf(profileId: string): ConnectorTransport | null {
  const room = cloudProfiles.get(profileId);
  return room === undefined ? null : transportOf(room, profileId);
}

/** The machine room a profile is bound to, "" for none (by address). */
export function boundRoom(profileId: string): string {
  for (const row of rows.values()) if (row.profiles.includes(profileId)) return row.room;
  return "";
}

/** The channel of an enrolled connector, opened on demand. */
export function connectorChannel(room: string): Channel | null {
  return rows.has(room) ? channelOf(room) : null;
}

/** The group and its `machines` map changed: rows, channels and every profile's path again.
 * `lan` answers on the desktop whether a profile holds a LAN pairing of the same connector that
 * answered within 2 s; the browser passes none (criterion 92). */
export async function setConnectors(
  next: Group | null,
  machines: MachineEntry[],
  lan: ((profileId: string, recordSpki: string | null) => Promise<boolean>) | null,
): Promise<void> {
  if (next === null || group?.server !== next.server) {
    channels.forEach((c) => c.close());
    channels.clear();
    transports.clear();
    rows.clear();
  }
  group = next;
  const keep = new Set(machines.map((m) => m.room));
  for (const room of [...rows.keys()]) {
    if (!keep.has(room)) {
      rows.delete(room);
      channels.get(room)?.close();
      channels.delete(room);
    }
  }
  cloudProfiles.clear();
  pins.set(next === null ? [] : machines);
  for (const machine of next === null ? [] : machines) {
    const row = rows.get(machine.room);
    rows.set(machine.room, {
      room: machine.room,
      label: machine.label,
      profiles: machine.profiles,
      state: row?.state ?? "connecting",
      fingerprint: row?.fingerprint ?? "",
      owner: row?.owner ?? null,
      role: row?.role ?? null,
      version: row?.version ?? "",
      status: row?.status ?? null,
      machines: row?.machines ?? null,
      rotated: row?.rotated ?? null,
      logWarning: row?.logWarning ?? null,
      behind: row?.behind ?? false,
    });
    const channel = channelOf(machine.room);
    for (const profileId of machine.profiles) {
      const lanOk = lan === null ? false : await lan(profileId, channel?.lanSpki() ?? null);
      const path = choosePath({ browser: lan === null, enrolled: true, lanSameConnector: lanOk, lanAnswered: lanOk });
      if (path === "cloud") cloudProfiles.set(profileId, machine.room);
    }
    // The row's state comes from a channel: open one for the section even before a machine reads it.
    void channel?.open();
  }
  emit();
}

/** Whether a profile's path is the cloud (the path word, criterion 92). */
export function pathOf(profileId: string): "cloud" | "lan" | null {
  if (cloudProfiles.has(profileId)) return "cloud";
  return boundRoom(profileId) === "" ? null : "lan";
}

/** The desktop's LAN check of the path rule: the pairing's key begins the record's hash and the
 * LAN test answered within 2 s. */
export function lanCheck(invoke: <T>(command: string, args?: Record<string, unknown>) => Promise<T>, addressOf: (profileId: string) => string) {
  return async (profileId: string, recordSpki: string | null): Promise<boolean> => {
    const pairing: { kind: string; fingerprint?: string } = await invoke<{ kind: string; fingerprint?: string }>("connector_pairing", { profileId, address: addressOf(profileId) }).catch(() => ({ kind: "failed" }));
    if (pairing.kind !== "paired" || !sameConnector(pairing.fingerprint ?? null, recordSpki)) return false;
    const address = addressOf(profileId);
    if (address === "") return false;
    const test = invoke<{ kind: string }>("connector_test", { profileId, address }).catch(() => ({ kind: "failed" }));
    const late = new Promise<{ kind: string }>((resolve) => setTimeout(() => resolve({ kind: "late" }), LAN_TEST_MS));
    return (await Promise.race([test, late])).kind === "connected";
  };
}

/** Keeps the outcome of a Rotate credentials on the row until this app session ends (Proposal
 * D12). */
export function setRotation(room: string, rotated: ConnectorRow["rotated"]): void {
  const row = rows.get(room);
  if (!row) return;
  rows.set(room, { ...row, rotated });
  emit();
}

/** The group's write of this device's heads slot (`useConnectors` sets it); `null` outside a group
 * on a cloud. */
export function setHeadsWriter(next: ((room: string, headsJson: string) => unknown) | null): void {
  headsWriter = next;
}

/** The group's binding write (`useConnectors` sets it); `null` outside a group on a cloud. */
export function setBinder(next: ((profileId: string, room: string) => void) | null): void {
  if (binder === next) return;
  binder = next;
  emit();
}

/** Whether this device is in a device group on a cloud (the Connector pick shows, criterion 90). */
export function inCloudGroup(): boolean {
  return binder !== null;
}

/** The Connector pick: binds `profileId` to the connector of `room`, or to none (`""`). */
export function bindProfile(profileId: string, room: string): void {
  binder?.(profileId, room);
}

/** The machine an enrolment from its Connector pick binds once done (ux-notes 22.5). */
export const enrolBind = createEnrolBind(bindProfile);

export const connectorsStore = {
  subscribe(listener: () => void): () => void {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  },
  get: (): ConnectorRow[] => snapshot,
};
