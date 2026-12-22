// The File tab's cloud sections as rules (`specs/yccg-cloud` c1, `ux-notes.md` 18): which clouds
// get a section, which rows a section lists and in which state, what greys New workspace and
// Save to cloud, and when the keys step shows. Pure and free of imports so the node tests run it;
// every word comes in from `cloud_list_text` through the caller, no UI text is written here.

/** A summary as the devices list view gives it: each value `null` when the list has none. */
export interface GroupSummary {
  modified: number | null;
  bytes: number | null;
  documents: number | null;
}

/** One workspace of the devices list as the group's view gives it. */
export interface ListedWorkspace {
  id: string;
  name: string;
  on: boolean;
  left: boolean;
  summary?: GroupSummary | null;
}

/** A state that replaces line 2 of a row (18.3): its sentence, and whether a press opens it. */
export interface RowState {
  text: string;
  opens: boolean;
}

/** Where a row's workspace is: `cloud`, `device-only`, or a state's sentence. */
export type RowPlace = "cloud" | "device-only" | (string & {});

export interface CloudRow {
  id: string;
  name: string;
  /** The summary as the JSON `cloud_list_row` takes, `""` when there is none. */
  summaryJson: string;
  place: RowPlace;
  /** The workspace is the open one. */
  open: boolean;
  /** Other people who take part in a joined shared workspace. */
  sharedWith: number;
  /** A press opens it (a row that is receiving or not here does nothing). */
  openable: boolean;
  /** The cloud this row's workspace lives on, as an address. */
  server: string;
}

export interface RowsInput {
  /** Every workspace of the group's devices list. */
  workspaces: readonly ListedWorkspace[];
  /** The ids this device holds (browser store, desktop synced folders). */
  held: ReadonlySet<string>;
  /** Held workspaces whose share ended (`share.ended.json`), by id and name: browser only. */
  ended: ReadonlyMap<string, string>;
  openId: string;
  /** Problem and arrival states by workspace id (7.2, 7.3, 3.2, 7.5, 15.4, "Receiving 7 of 20"). */
  states: ReadonlyMap<string, RowState>;
  sharedWith: ReadonlyMap<string, number>;
  desktop: boolean;
  /** "Not on this computer": a desktop's workspace that is switched on and not held. */
  notOnThisComputer: string;
  /** The cloud of each workspace's own room; the group's server where absent. */
  servers: ReadonlyMap<string, string>;
  groupServer: string;
}

/** The summary as the JSON of `cloud_list_row`; `""` when the list has none. */
export function summaryJson(summary: GroupSummary | null | undefined): string {
  return summary ? JSON.stringify(summary) : "";
}

/** Why a row does not open in a tab that does not hold the browser's device lock (c1 review R3):
 * a workspace of the group would get a second holder beside the device tab's runner, so it is
 * greyed with the other-tab reason, as New workspace is; a workspace on this device only opens. */
export function lockedRowReason(row: Pick<CloudRow, "place">, otherTabText: string): string {
  return row.place === "device-only" ? "" : otherTabText;
}

/** Natural, case-insensitive name order (18.3): "Lid 2" before "Lid 10". */
export function compareNames(a: string, b: string): number {
  return a.localeCompare(b, undefined, { numeric: true, sensitivity: "base" }) || (a < b ? -1 : a > b ? 1 : 0);
}

/** The rows of every cloud, by name (18.3), built only from the replicas and what is held, never
 * from a scan of the browser's store (architect 3). A workspace the group switched off or left is
 * no row; a held one whose share ended is "On this device only" (browser). */
export function buildRows(input: RowsInput): CloudRow[] {
  const rows: CloudRow[] = [];
  for (const w of input.workspaces) {
    if (!w.on || w.left) {
      continue;
    }
    const state = input.states.get(w.id);
    const away = input.desktop && !input.held.has(w.id);
    const place: RowPlace = state ? state.text : away ? input.notOnThisComputer : "cloud";
    rows.push({
      id: w.id,
      name: w.name,
      summaryJson: summaryJson(w.summary),
      place,
      open: w.id === input.openId,
      sharedWith: input.sharedWith.get(w.id) ?? 0,
      openable: state ? state.opens : !away,
      server: input.servers.get(w.id) ?? input.groupServer,
    });
  }
  const listed = new Set(input.workspaces.filter((w) => w.on && !w.left).map((w) => w.id));
  for (const [id, name] of input.ended) {
    if (listed.has(id) || !input.held.has(id)) {
      continue;
    }
    rows.push({
      id,
      name,
      summaryJson: "",
      place: "device-only",
      open: id === input.openId,
      sharedWith: 0,
      openable: true,
      server: input.servers.get(id) ?? input.groupServer,
    });
  }
  return rows.sort((a, b) => compareNames(a.name, b.name));
}

export interface SectionsInput {
  desktop: boolean;
  /** The device group's cloud, `""` in no group. */
  groupServer: string;
  /** The cloud of the page's origin or the Pages demo's Server field, `""` when none. */
  originServer: string;
  /** The servers the rows live on. */
  rowServers: readonly string[];
  /** The address in the shown form of `share_text::server_shown`. */
  shown: (address: string) => string;
}

/** One cloud's section: its address as given and as shown. */
export interface Section {
  server: string;
  shown: string;
}

/** Which clouds get a section (18.1). Browser: one, the group's cloud or else the origin's, so
 * New workspace has a place to say why it is greyed; none when no cloud is configured (criterion
 * 62). Desktop: one per cloud that has a row, the group's first, then the others by shown
 * address in natural order. */
export function sections(input: SectionsInput): Section[] {
  const one = (server: string): Section => ({ server, shown: input.shown(server) });
  if (!input.desktop) {
    const server = input.groupServer || input.originServer;
    return server ? [one(server)] : [];
  }
  const servers = [...new Set(input.rowServers.filter((s) => s !== ""))].map(one);
  const group = servers.filter((s) => s.server === input.groupServer);
  const others = servers.filter((s) => s.server !== input.groupServer).sort((a, b) => compareNames(a.shown, b.shown));
  return [...group, ...others];
}

export interface NewGrey {
  /** This browser is in a device group. */
  inGroup: boolean;
  /** The words of "Pair this device from a desktop device first.". */
  cannotStart: string;
  /** `new_workspace_block` of the group: the reason, empty when New workspace may run. */
  block: string;
  /** This tab does not hold the browser's device lock (criterion 39): it makes nothing. */
  otherTab: boolean;
  otherTabText: string;
}

/** Whether this browser counts as in a device group for the File tab: its live group, or in a
 * tab without the device lock the saved group it draws (c1 review R3). */
export function inDeviceGroup(f: { groupServer: string; live: boolean; otherTab: boolean; drawn: boolean }): boolean {
  return f.groupServer !== "" && (f.live || (f.otherTab && f.drawn));
}

/** Why New workspace is greyed, empty when it may run. A tab without the `curvyo-device` Web Lock
 * makes nothing; a browser in no group says it must pair first. */
export function newWorkspaceReason(grey: NewGrey): string {
  if (!grey.inGroup) {
    return grey.cannotStart;
  }
  if (grey.otherTab) {
    return grey.otherTabText;
  }
  return grey.block;
}

export interface SaveGrey {
  /** The open project is not a document of a workspace. */
  projectOutsideWorkspace: boolean;
  inGroup: boolean;
  /** `new_workspace_block` with "not connected" ignored: a save into a held workspace works
   * offline and syncs later. */
  block: string;
  notConnectedText: string;
  /** The writable workspaces this device holds in this cloud. */
  pickable: number;
  /** The browser (it needs a held workspace); a desktop section without one shows no button. */
  browser: boolean;
  noWorkspaceYet: string;
  otherTab: boolean;
  otherTabText: string;
}

/** `shown`: whether Save to cloud... is on the surface; `reason`: why it is greyed (empty when
 * pressable) (18.6). */
export function saveToCloud(grey: SaveGrey): { shown: boolean; reason: string } {
  if (!grey.projectOutsideWorkspace || (grey.browser && !grey.inGroup)) {
    return { shown: false, reason: "" };
  }
  if (!grey.browser && grey.pickable === 0) {
    return { shown: false, reason: "" };
  }
  if (grey.otherTab) {
    return { shown: true, reason: grey.otherTabText };
  }
  if (grey.block !== "" && grey.block !== grey.notConnectedText) {
    return { shown: true, reason: grey.block };
  }
  return { shown: true, reason: grey.pickable === 0 ? grey.noWorkspaceYet : "" };
}

/** The first free name among `taken`, case aside: `wanted`, then "`wanted` 2" (18.4). */
export function firstFree(wanted: string, taken: readonly string[]): string {
  const used = new Set(taken.map((t) => t.toLowerCase()));
  if (!used.has(wanted.toLowerCase())) {
    return wanted;
  }
  for (let n = 2; ; n += 1) {
    const name = `${wanted} ${n}`;
    if (!used.has(name.toLowerCase())) {
      return name;
    }
  }
}

/** The field refusal of a typed name, in the order the notes name: the system's words first
 * (`refusal`, from `cloud_list_name_refusal`), then "A workspace with this name exists.". */
export function nameProblem(refusal: string, taken: boolean, exists: string): string {
  return refusal !== "" ? refusal : taken ? exists : "";
}

/** Whether the keys step shows after a workspace this browser made (18.5, answers A7): the group
 * has no other key holder, this browser has no passkey backup, and the step was not shown for
 * this group before. While it cannot know (`unknown`) nothing shows and the flag stays unset. */
export function keysStepShown(holder: "yes" | "no" | "unknown", ownBackup: boolean, shownBefore: boolean): boolean {
  return holder === "no" && !ownBackup && !shownBefore;
}

/** The keys step leaves by itself when another key holder appears meanwhile (18.5). */
export function keysStepStays(holder: "yes" | "no" | "unknown", ownBackup: boolean): boolean {
  return holder !== "yes" && !ownBackup;
}

export interface PickRow {
  id: string;
  name: string;
  modified: number | null;
  /** Why this workspace cannot take a cloud document: "Not on this computer", "Receiving 7 of
   * 20", "On this device only"; empty when it can. */
  reason: string;
}

/** Save to cloud's pick rows (18.6): every row of the section; a row that cannot take a cloud
 * document is greyed with its reason: its state's sentence or "Not on this computer" (its line),
 * or "On this device only" for a workspace whose share ended (a copy there never reaches the
 * cloud). The keyring has two roles and no viewer (0097, Frage 147), so no row is "View only". */
export function pickRows(rows: readonly CloudRow[], deviceOnly: string, modified: (row: CloudRow) => number | null, line: (row: CloudRow) => string): PickRow[] {
  return rows.map((row) => ({
    id: row.id,
    name: row.name,
    modified: modified(row),
    reason: row.place === "device-only" ? deviceOnly : row.openable ? "" : line(row),
  }));
}

/** The workspace the Save to cloud form selects when it opens: the most recently changed one
 * that can take a document, so Enter saves at once (18.6); `null` when none can. */
export function defaultPick(rows: readonly PickRow[]): string | null {
  const usable = rows.filter((r) => r.reason === "");
  if (usable.length === 0) {
    return null;
  }
  return [...usable].sort((a, b) => (b.modified ?? -1) - (a.modified ?? -1) || compareNames(a.name, b.name))[0]?.id ?? null;
}

/** "Download a copy" is offered while a cloud document is open in the browser (18.6). */
export function downloadCopyOffered(browser: boolean, workspaceDocumentOpen: boolean): boolean {
  return browser && workspaceDocumentOpen;
}

/** The worst state of a cloud's rooms for the state line (18.2): the first of `ranked` that any
 * room shows; `""` when all is well. `ranked` lists the state words worst first. */
export function worstState(states: readonly string[], ranked: readonly string[]): string {
  for (const word of ranked) {
    if (states.includes(word)) {
      return word;
    }
  }
  return "";
}

/** A workspace the browser's store holds, as its own records list it (`recent_workspaces`). */
export interface StoredWorkspace {
  name: string;
  path: string;
}

/** The ids this browser holds: the store's own records, never a recent list the page keeps
 * (finding 7 of UX pass 1: the page's recents are never filled in the browser). */
export function heldIds(stored: readonly StoredWorkspace[]): Set<string> {
  return new Set(stored.map((workspace) => workspace.path));
}

/** The stored workspaces the group's list does not name as switched on: candidates for "On this
 * device only", which the marker of each confirms. */
export function unlisted(stored: readonly StoredWorkspace[], listed: ReadonlySet<string>): StoredWorkspace[] {
  return stored.filter((workspace) => !listed.has(workspace.path));
}

/** The position of workspace `id` among the stored ones, -1 when the store lacks it: the open
 * command of the store takes a position. */
export function storeIndexOf(stored: readonly StoredWorkspace[], id: string): number {
  return stored.findIndex((workspace) => workspace.path === id);
}

/** The lines of 7.2 per workspace room, as the group's view gives them by workspace id. */
export type StorageLines = Readonly<Record<string, { line: string; alert: string }>>;

/** The full lines of a cloud's section: for each row (in the rows' order) its 90 percent line
 * and the alert of a refused write, so a workspace held in the background tells it as well as the
 * open one (18.2 item 3, criterion 58). */
export function fullLines(rows: readonly { id: string }[], storage: StorageLines | undefined): { text: string; alert: boolean }[] {
  const lines: { text: string; alert: boolean }[] = [];
  for (const row of rows) {
    const entry = storage?.[row.id];
    if (entry?.line) {
      lines.push({ text: entry.line, alert: false });
    }
    if (entry?.alert) {
      lines.push({ text: entry.alert, alert: true });
    }
  }
  return lines;
}

/** The unsaved-changes question New workspace and Save to cloud ask, by step (UX pass 1,
 * finding 2): once, before the making starts, in the sentence of opening another workspace
 * ("... before you open another workspace?"); never again when the finished workspace opens, and
 * never for Save to cloud, whose project is the document being saved. `null`: no question. */
export function unsavedCheckBefore(step: "create" | "open-made" | "open-saved"): "open-workspace" | null {
  return step === "create" ? "open-workspace" : null;
}

/** Whether Create does nothing: greyed by `reason`, except a retry of a making that did not
 * finish while the cloud is not reached: that one runs and says "did not answer" again (18.4). */
export function createBlocked(reason: string, notConnected: string, retrying: boolean): boolean {
  return reason !== "" && !(retrying && reason === notConnected);
}

/** Where the keyboard goes once a workspace or a saved document is open: a key press (Enter)
 * goes to the tree row of the open document, a mouse press to the canvas (ux-notes 18.4, 18.6). */
export function focusAfterOpen(keyboard: boolean): "tree-row" | "canvas" {
  return keyboard ? "tree-row" : "canvas";
}
