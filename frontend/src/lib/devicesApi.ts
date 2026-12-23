// What the page's My devices hook gives the Share tab (`specs/0096-own-devices-sync`): the
// block's view as the group session describes it, the pairing view, and the actions.

import type { AddressChangeApi } from "@/hooks/useAddressChange";
import type { RecoveryApi } from "@/hooks/useRecoveryCode";
import type { RestoreApi } from "@/hooks/useRestoreDevices";
import type { CopyDecision, OfferedWorkspace } from "@/hooks/useSyncedWorkspaces";
import type { AccessView, GraceView } from "@/lib/cloudAccess";
import type { LibrarySyncView } from "@/lib/librarySyncView";
import type { DeviceTab, RestoreJoin } from "@/lib/restoreSteps";
import type { Dropped } from "@/lib/dropFounded";
import type { FoundResult } from "@/lib/founding";
import type { FoundingAct } from "@/lib/freshActs";
import type { FontFamily } from "@/lib/textText";
import { foreignParticipants, syncedDeviceCount } from "@/lib/recoveryCode";
import { devices_synced_header } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The recovery code's row under the device list (`specs/yccg-cloud` ux-notes 17.2). */
export interface RecoveryRow {
  member: string;
  /** "Made 15 Dec 2026" or "Used 16 Dec 2026 for Firefox". */
  line: string;
  /** The accessible name. */
  name: string;
}

/** One synced workspace's line under a row (ux-notes 2.1, criterion 22). */
export interface DeviceDetail {
  name: string;
  state: string;
}

/** One row of My devices. */
export interface DeviceRow {
  member: string;
  label: string;
  fingerprint: string;
  own: boolean;
  /** The device is the app in a browser (it marked itself in the devices list). */
  browser?: boolean;
  seen: string;
  details?: DeviceDetail[];
  /** A removed device still in a workspace this device cannot remove it from (criterion 26). */
  removing?: boolean;
}

/** A workspace the devices list knows. */
export interface GroupWorkspace {
  id: string;
  name: string;
  on: boolean;
  /** The maker left it from every device (`specs/0097` criterion 16). */
  left: boolean;
  /** Time, size and documents as the group's list gives them (`specs/yccg-cloud` c1), `null`
   * when the list has none; each value `null` when unknown. */
  summary?: { modified: number | null; bytes: number | null; documents: number | null } | null;
}

/** What the File tab's cloud sections read and write of the device group (`specs/yccg-cloud` c1).
 * The calls are the group session's; nothing here decides. */
export interface CloudGroupApi {
  /** The group's address as stored, `""` in no group. */
  server: string;
  /** The group session for a call that needs it; `null` in no group. */
  group: () => import("@/wasm-bindings/curvyo_editor_wasm.js").WasmDeviceGroup | null;
  /** This device's identity and a room's epoch keys. */
  keys: (room: string) => Promise<{ identity: string; keys: [number, string][] } | null>;
  /** "Name shown to others". */
  label: () => string;
  /** Why New workspace is greyed (the words), empty when it may run. */
  newWorkspaceBlock: (otherTab: boolean, signedIn: boolean) => string;
  /** Whether another key holder than this device exists (answer A7). */
  otherKeyHolder: () => "yes" | "no" | "unknown";
  /** Writes workspace `id`'s summary (answer A2); whether the list changed. */
  writeSummary: (id: string, json: string) => boolean;
  /** The first summary of workspace `id` (answer A1), once per run. */
  writeMissingSummary: (id: string, json: string) => boolean;
  /** The ids of the workspaces this device holds (the synced folders, the browser's store). */
  held: () => Set<string>;
  /** Where workspace `id` is held here (its synced folder, the browser's store), `""` when not. */
  folderOf: (id: string) => string;
  /** A workspace this browser made is held here now (its folder is the browser's store). */
  adopted: (id: string) => void;
}

/** What a Curvyo family row reads and does for the font sync: whether its toggle reads on and a
 * press (the toggle; the fonts tree has no key for it). */
export interface FontSyncApi {
  on: (family: FontFamily) => boolean;
  toggle: (family: FontFamily) => void;
  /** The maker deleted these Curvyo font files (host ids): their entries leave the stream. */
  forget: (ids: string[]) => void;
}

/** The library sync of the per-user libraries (`specs/0116-library-sync`): the rows' stored
 * on/off state and the stream's state from `library_view_json` (`null` while this device is in
 * no group: the toggles grey), and the two actions of the rows and the first-sync confirm. */
export interface LibrarySyncApi {
  view: LibrarySyncView | null;
  /** The Curvyo font rows' toggle (`specs/0116-library-sync` slice 2). */
  fonts: FontSyncApi;
  /** Switches one item on or off (criterion 4). */
  switch: (kind: "machine" | "material" | "generator_preset" | "tool" | "palette", id: string, on: boolean) => void;
  /** The first sync: every item on behind the one confirm (criterion 3). */
  firstSync: () => void;
  /** Declines the first sync: the items stay local until their toggles are pressed. */
  declineFirstSync: () => void;
  /** Whether the first-sync confirm shows now (no entry in the group, not answered yet). */
  askFirstSync: boolean;
}

/** The My devices block as the group session describes it. */
export interface DevicesView {
  room: string;
  online: boolean;
  removed: boolean;
  /** The cloud deleted the group's own room with its account: the state and the alert of
   * `cloud_access_text::GROUP_DELETED_ALERT`, until OK (b2b UX review M1). */
  deleted?: boolean;
  rows: DeviceRow[];
  /** The recovery codes of the group, under the list; not devices, not counted. */
  recovery?: RecoveryRow[];
  /** Every recovery code member this device has seen, removed or not (hex): workspaces still list it. */
  codes?: string[];
  /** The group's admin set was restored (ADR 0040 decision 8): no code can be made. */
  frozen?: boolean;
  count: string;
  workspaces: GroupWorkspace[];
  /** "Keep a recent list" of the group (`specs/yccg-cloud` c3); absent before the module has it. */
  keepRecent?: boolean;
  /** The states that replace line 2 of a workspace row, by workspace id (`specs/yccg-cloud` c1). */
  rowStates?: Record<string, { text: string; opens: boolean }>;
  /** The full lines of 7.2 by workspace id: from 90 percent of the room's quota, and a refused write. */
  storage?: Record<string, { line: string; alert: string }>;
  /** The worst state of the group room for a cloud section's state line, "" when all is well. */
  stateWord?: string;
  /** "Key renewal pending for 2 workspaces", or "" (criterion 27). */
  renewal?: string;
  /** Devices still in workspaces this device cannot remove them from (criterion 26). */
  alerts?: string[];
  /** This device is an admin of the group (the Link row is greyed for a member). */
  admin?: boolean;
  /** What the cloud refused this group connection (`specs/yccg-cloud` ux-notes 15.4), or `null`. */
  access?: AccessView | null;
  /** The grace running on a device the cloud has not refused yet (15.3), or `null`. */
  grace?: GraceView | null;
}

/** The pairing block as the pairing attempt describes it. */
export interface PairingView {
  phase: "connecting" | "code" | "joining" | "compare" | "pairing" | "paired" | "failed";
  code?: string;
  spelled?: string;
  valid?: string;
  /** "1 minute left" once, for the polite status; else "". */
  announce?: string;
  seconds_left?: number;
  wrong?: string;
  label?: string;
  fingerprint?: string;
  words?: string[];
  heading?: string;
  must_match?: string;
  text?: string;
  problem?: string;
  /** Why the opener's pairing ended, stored at its end (`lib/pairingEnd.ts`). */
  reason?: "login-required";
}

/** The Synced workspaces folder of a join, or why it was refused. */
export interface SyncedFolder {
  path: string;
  refusal: string;
}

export interface DevicesApi {
  /** The stored plain address's notice and "Change address..." (R-SYS-015, ADR 7xv5). */
  address: AddressChangeApi;
  /** The group, or `null` while this device is in none. */
  view: DevicesView | null;
  /** The pairing attempt on screen and which side this device is. */
  pairing: { view: PairingView; opener: boolean } | null;
  /** The name of this device (separate from "Name shown to others"). */
  deviceName: string;
  setDeviceName: (text: string) => string;
  /** Add device: this device shows a code. */
  addDevice: () => void;
  /** Join… with a device `code` into the Synced workspaces folder. */
  joinDevices: (code: string) => void;
  /** The opener's Pair. */
  pair: () => void;
  /** Cancel (or Words differ) the pairing on screen, and close its block. */
  cancelPairing: (wordsDiffer: boolean) => void;
  /** Closes a finished or failed pairing block. */
  closePairing: () => void;
  /** The name of the device this one just paired (its workspaces are chosen now), or "". */
  justPaired: string;
  clearJustPaired: () => void;
  syncedFolder: SyncedFolder;
  chooseSyncedFolder: () => void;
  /** Removes a device; "" when done, else the sentence why not. */
  remove: (member: string) => string;
  /** Leave my devices; "" when done, else the sentence why not. */
  leave: () => string;
  /** Dismisses the removed-device alert. */
  dismissRemoved: () => void;
  /** Dismisses the alert of a group the cloud deleted: this device leaves the dead group and
   * keeps every local file; Add device starts a new one. */
  dismissDeleted: () => void;
  /** Whether the open shared workspace is synced to my devices. */
  openSynced: boolean;
  /** Switches the open workspace on (after the confirm); Share runs first if needed. */
  switchOn: () => void;
  /** Switches the open workspace off for every device; "" when started, else why not. */
  switchOff: () => string;
  /** Turns a running switch back; a switch-on's Share stops and nothing is written. */
  cancelSwitch: () => void;
  /** Reconnects every link of the group and the synced workspaces at once (Try again). */
  retryNow: () => void;
  /** "Link to my account" for this device's group: `""` when asked (the answer is
   * `linkOutcome`), else why not (`not-admin`, `not-member`, `ended`). A founding's Link goes
   * only with the account that opened the group's first connection (`lib/foundingLink.ts`). */
  linkGroup: (founding?: boolean) => string;
  /** Founds this browser's new group (Start over, Start in this browser) and waits for its first
   * connection and its stored keys; the `Link` follows (`specs/yccg-cloud` ux-notes 17.7, 19.3). */
  startGroup: (act: FoundingAct) => Promise<FoundResult>;
  /** The founding's `Link` was refused with `word`: the group this page just made is dropped with
   * its empty room when it lost the race (criterion 133 e); any other group is refused. */
  dropFounded: (word: string) => Promise<Dropped>;
  /** Lets go of the group a Start in this browser made and has not finished; nothing without one. */
  letGoHidden: () => void;
  /** It is known whether this browser is in a group (the saved one was read, or there is none). A
   * group Start in this browser has not finished is none (`view` is `null` meanwhile). */
  groupKnown: boolean;
  /** The relay's answer to the last `linkGroup` (`done`, `linked-room`, `linked-account`,
   * `store`); `id` counts up so the same word twice is two answers. */
  linkOutcome: { id: number; word: string } | null;
  /** Sign in again after a session ended while syncing; the page wires it to the account. */
  signInAgain?: () => void;
  /** The person leave of the open synced workspace (`specs/0097` criterion 16); "" when the
   * `left` mark went out, else why not. */
  leavePerson: () => string;
  /** Writes workspace `id` switched off in the devices list, for a workspace the server deleted:
   * no device syncs it again (`specs/yccg-cloud` criterion 12). Nothing while offline or when
   * the list does not mark it on. */
  stopSyncing: (id: string, name: string) => void;
  /** Clears the `left` mark of a workspace and waits for the relay; `false` when it could not. */
  clearLeft: (id: string, name: string) => Promise<boolean>;
  /** The workspaces the devices list marks as left by the maker. */
  leftIds: string[];
  /** The member ids of my devices (the own group for the second-admin line), empty without one. */
  ownMembers: string[];
  /** The recovery codes of the group (hex member ids), also removed ones: no device, no person. */
  ownCodes: string[];
  /** "Uploading..." or "Stopping..." while a switch runs. */
  switching: "" | "on" | "off" | "leave";
  /** Why the last switch failed, or empty: the switch row shows the alert with Try again. */
  switchFailure: string;
  /** The other devices' names, for the switch-off confirm. */
  otherNames: string[];
  /** The workspaces offered after Pair (ux-notes 3.1); empty while none is being chosen. */
  offered: OfferedWorkspace[];
  /** Sync these: the chosen workspaces are switched on, open or not. */
  syncChosen: (chosen: OfferedWorkspace[]) => void;
  /** "Syncing 2 workspaces: uploading 3 of 14" while Sync these runs. */
  syncProgress: string;
  /** Workspaces Sync these could not switch on. */
  syncAlerts: string[];
  /** Copies of synced workspaces found here (criterion 14). */
  decisions: CopyDecision[];
  connectCopy: (id: string) => void;
  secondCopy: (id: string) => void;
  /** This device is a browser (ux-notes 9). */
  browser: boolean;
  /** Why this device cannot pair now beyond the server's reason ("" when it can): another tab
   * runs this browser's device, or a browser without a group cannot start one. */
  pairReason: string;
  /** Whether this tab holds the browser's device lock; only that tab restores, joins or founds
   * (criterion 39), and `tabReason` is the other-tab sentence while it does not (`""` otherwise). */
  deviceTab: DeviceTab;
  tabReason: string;
  /** The tab's Server setting is a stored plain address: what would dial it is greyed with R1. */
  plainServer: boolean;
  /** The browser's own-row lines: the loss sentence, persistence, the storage it holds. */
  browserLines: string[];
  /** The per-user libraries' sync (`specs/0116-library-sync`). */
  library: LibrarySyncApi;
  /** Joins the group a passkey backup named, with the restored identity (ADR 0040 decision 13):
   * the joiner's path of pairing, without a pairing. `joined` once the group is online and stored
   * here, `failed` otherwise (UX review b4b pass 4, M1). */
  restoreGroup: (server: string, room: string, label: string) => Promise<RestoreJoin>;
  /** A restore attached its group and waits until it is online and stored: the panel draws it only
   * after (UX review b4b pass 5, M1). */
  joining: boolean;
  /** Links every backup record this device holds a write key for to the signed-in account, once
   * per record, account and session (ux-notes 17.6); silent. `again` forgets what was linked. */
  linkBackups: (again: boolean) => void;
  /** The group's recovery code: the row, Make, New, Remove (`specs/yccg-cloud` b4). */
  recovery: RecoveryApi;
  /** Restore my devices in a browser without a group. */
  restore: RestoreApi;
  /** The group's side of the File tab's cloud sections. */
  cloud: CloudGroupApi;
}


/** The member ids of my devices while the open workspace is synced to them, else none. */
export function myDeviceIds(devices: DevicesApi | undefined): Set<string> {
  return new Set(devices?.openSynced && devices.view && !devices.view.removed ? devices.view.rows.map((row) => row.member) : []);
}

/** "Synced, 2 devices" for a synced workspace every member of which is one of my devices or my
 * recovery code, while the session's one state is settled (0096 ux-notes 5.3 and 6.1; the code is
 * the maker's and no device of the count, b4a UX fourth pass M5; `specs/yccg-cloud/adrs.md` note
 * 2026-12-17, S7); `undefined` otherwise (the link's words stay). */
export function syncedHeader(
  devices: DevicesApi | undefined,
  view: { participants: { self: boolean; member: string }[]; workspace?: { settled?: boolean } | null },
): string | undefined {
  const count = syncedDeviceCount({
    mine: myDeviceIds(devices),
    codes: devices?.ownCodes ?? [],
    participants: view.participants,
    settled: view.workspace?.settled === true,
  });
  return count === undefined ? undefined : devices_synced_header(count);
}

/** Whether the room's members are matched against my devices (both known) and whether every one
 * is mine or my recovery code (c1 UX pass 3, N1). */
export function roomMembership(
  devices: DevicesApi | undefined,
  view: { participants: { self: boolean; member: string }[] },
): { matched: boolean; own: boolean } {
  const mine = myDeviceIds(devices);
  const matched = mine.size > 0 && view.participants.length > 0;
  const own = matched && foreignParticipants(view.participants, mine, devices?.ownCodes ?? []).length === 0;
  return { matched, own };
}

/**
 * My devices as the rows show them while an address is plain (`specs/yccg-cloud/ux-notes.md`
 * 3.2): the own row's third line is S1 when the group's own address is plain, and the own row's
 * detail line of each synced workspace on a plain address is S1. Other rows keep their last-seen
 * lines (the group is never dialled, so none reads "Online").
 */
export function plainDevicesView(
  view: DevicesView | null,
  groupPlain: boolean,
  plainWorkspaceIds: string[],
  short: string,
): DevicesView | null {
  if (!view || view.removed || (!groupPlain && plainWorkspaceIds.length === 0)) {
    return view;
  }
  const plainNames = new Set(view.workspaces.filter((w) => plainWorkspaceIds.includes(w.id)).map((w) => w.name));
  return {
    ...view,
    rows: view.rows.map((row) =>
      row.own
        ? {
            ...row,
            seen: groupPlain ? short : row.seen,
            details: row.details?.map((d) => (plainNames.has(d.name) ? { ...d, state: short } : d)),
          }
        : row,
    ),
  };
}

/** The name of this device a group built again must keep (b3 UX second pass, D): the own row's
 * label of the group it replaces, `""` when that row has none (Rust's fallback "A device"). A
 * group the cloud refused was never online, so its list does not hold the name yet. */
export function ownLabelToKeep(viewJson: string): string {
  try {
    const parsed = JSON.parse(viewJson) as { rows?: { own?: boolean; label?: string }[] };
    const label = parsed.rows?.find((row) => row.own)?.label ?? "";
    return label === UNNAMED_DEVICE ? "" : label;
  } catch {
    return "";
  }
}

const UNNAMED_DEVICE = "A device";

/** How long after a re-check of a refused group the own row keeps its last state word. */
export const RECHECK_KEEP_MS = 5000;

/**
 * The view to show while a refused group is read again (b2a, S6): the re-read group answers one
 * view with the own row's state word blank, and the word would go and come back on each window
 * focus. While `recheckStarted` (ms, or `null`) is less than `RECHECK_KEEP_MS` old, an own row
 * whose word turned blank keeps the word it had. A group the cloud admitted (`online`) is no
 * re-check that is refused again: the word leaves at once (b3 UX second pass, A).
 */
export function keepLastWord(
  previous: DevicesView | null,
  next: DevicesView | null,
  recheckStarted: number | null,
  now: number,
): DevicesView | null {
  if (!previous || !next || next.online || recheckStarted === null || now - recheckStarted >= RECHECK_KEEP_MS) {
    return next;
  }
  const before = previous.rows.find((row) => row.own)?.seen ?? "";
  if (before === "" || !next.rows.some((row) => row.own && row.seen === "")) {
    return next;
  }
  return { ...next, rows: next.rows.map((row) => (row.own && row.seen === "" ? { ...row, seen: before } : row)) };
}
