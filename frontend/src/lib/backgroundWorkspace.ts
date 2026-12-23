// A synced workspace that is not open (`specs/0096-own-devices-sync` criteria 10, 11, 18 to 20,
// ADR 0040 decision 7): its own session and socket, driven like the open workspace of ADR 0037
// decision 8 (the session opens and seals, the background writer's worker writes the files), with
// every host command aimed at it by its id. Every rule is Rust's; this carries bytes and time.

import { BackgroundWriterLink, type WriterItem, type WriterResponse, writtenFile } from "@/lib/backgroundWriterJobs";
import { answerBytes } from "@/lib/binaryArgs";
import { mintPeerId, wasmReady } from "@/lib/editorSession";
import { type DiskStep, type DocumentPlace, type SharedScan, parseDiskPlan, parsePlace } from "@/lib/sharedTree";
import { prepareSession, sessionWatch } from "@/lib/relayCredentialState";
import { relaySocketFor } from "@/lib/relaySocket";
import { SyncTransport } from "@/lib/syncTransport";
import { type SweepFiles, sweepUnsent, writeStoredMarks } from "@/lib/unsentSweep";
import { WorkspaceHolders } from "@/lib/workspaceHolder";
import { linkSync } from "@/lib/linkSync";
import { SNAPSHOT_RETRY_MS, type SnapshotEntry, snapshotFiles } from "@/lib/snapshotFiles";
import { keptHere, startInMode } from "@/lib/subsetStart";
import { heldStreamsOf, setLinkedWorkspaces } from "@/platform/browserStreams";
import { detachWorkspaceLink, endWorkspaceLink } from "@/lib/workspaceLink";
import { reportWritten } from "@/lib/writtenReport";
import { invoke, isTauri } from "@/platform/host";
import { type GroupFacts, isSwitchOff, parseEnded } from "@/lib/endedRecord";
import { WasmSession, devices_no_longer_synced_notice, sync_text_for_host } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** How often the files, the marker and the disk plan are looked at (ms). */
const SLOW_MS = 250;
const MARKER_MS = 2000;
const SCAN_MS = 2000;

/** This device's identity (hex) and a room's epoch keys, as `useCollaboration` hands them out. */
export interface RoomKeys {
  identity: string;
  keys: [number, string][];
}

/** What a background workspace needs from the page. */
export interface BackgroundHost {
  /** The device identity and the room's keys, `null` while they cannot be had. */
  keys: (room: string) => Promise<RoomKeys | null>;
  /** Shows a canvas notice. */
  notice: (text: string, alert: boolean) => void;
  /** The workspace's room was left or this device was removed from it. */
  ended: (id: string, removed: boolean) => void;
}

function random(length: number): Uint8Array {
  const bytes = new Uint8Array(length);
  crypto.getRandomValues(bytes);
  return bytes;
}

function fromHex(hex: string): Uint8Array {
  const bytes = new Uint8Array(hex.length / 2);
  for (let i = 0; i < bytes.length; i += 1) {
    bytes[i] = Number.parseInt(hex.slice(2 * i, 2 * i + 2), 16);
  }
  return bytes;
}

interface MarkerPayload {
  share_json: number[];
  keyring_log: number[];
  list: number[];
}

/** Who holds which workspace on this page: the editor or one of these runners. */
const holders = new WorkspaceHolders<BackgroundWorkspace>();

/** Announces the arrival or start of workspace `id` until the returned function is called. */
export function announceArrival(id: string): () => void {
  return holders.announce(id);
}

/** Whether a runner holds workspace `id` on this device, starts for it or is announced. */
export function runnerHolds(id: string): boolean {
  return holders.held(id);
}

/** The editor, which has the workspace `id` open, takes its background runner's link (its marker
 * written, its socket closed, its queue kept), so one device keeps one connection and one holder
 * per workspace (`specs/yccg-cloud/adrs.md` note 2026-12-17, S2): [`WorkspaceHolders.claim`]. An
 * arrival hands over once its join and its merges into files that were here are written: the
 * editor's join writes never merge, and a merge in the writer would end with it (R3b). */
export function claimRunner(id: string, goOn: () => boolean, take: (link: unknown) => Promise<void>): Promise<boolean> {
  return holders.claim(id, goOn, take);
}

/** What a runner the editor hands its link to tells the page (My devices registers it). */
let defaultHost: BackgroundHost = { keys: async () => null, notice: () => undefined, ended: () => undefined };

/** The page's host for runners started from the editor's link. */
export function setBackgroundHost(host: BackgroundHost): void {
  defaultHost = host;
}

/** The editor leaves its workspace (Close workspace, another workspace): a synced workspace's
 * link moves to a background runner with its queue and goes on (S2); any other link ends, as a
 * closed shared workspace disconnects its room (`specs/0095-workspace` criterion 21). */
export function releaseToBackground(session: WasmSession | null, name: string): void {
  const id = session?.workspace_id_hex() ?? "";
  if (session && id !== "" && group.listed.has(id) && !holders.runners.has(id)) {
    const link = detachWorkspaceLink(session, Date.now());
    if (link) {
      const holder = new WasmSession(mintPeerId());
      holder.attach_workspace_link(link as never);
      holders.runners.set(id, new BackgroundWorkspace(id, name, holder, defaultHost, false));
      return;
    }
  }
  endWorkspaceLink(session);
}

/** Drops a foreign marker of the browser workspace `id` (c1 UX pass 5, N20): its share files
 * and its index go, its documents stay, so the workspace arrives again from its own room and the
 * documents it holds meet their records there. */
export async function dropForeignMarker(id: string): Promise<void> {
  await invoke("clear_workspace_marker_share", { workspace: id }).catch(() => undefined);
  await invoke("write_workspace_index", { documents: [], workspace: id }).catch(() => undefined);
}

/** The editor opened the workspace `id` whose marker is missing, cut short or another's: it
 * arrives from its room as a member, for the editor to claim. Whether it can arrive now. */
export async function arriveForOpen(id: string, name: string, server: string, label: string): Promise<boolean> {
  return (await arriveBackground(id, name, server, label, defaultHost, true)) !== null;
}

/** The folder of workspace `id` opened in the editor, "" when it closed. */
export function editorOpens(id: string): void {
  holders.editorOpens(id);
}

/** The workspace the editor holds open, "" when none. */
export function openRoomNow(): string {
  return holders.editor;
}

let unlinked: (() => void) | null = null;

/** The editor's resume, asked again by My devices when the open workspace is synced and has no
 * link (its group or its keys came later than its folder opened). */
export function onOpenUnlinked(resume: (() => void) | null): void {
  unlinked = resume;
}

/** My devices found the open workspace synced and without a link. */
export function openUnlinked(): void {
  unlinked?.();
}

/** What My devices last told about its group's list. */
let group: GroupFacts = { listed: new Set(), switchedOn: new Set(), members: new Set() };
/** The workspaces My devices keeps on this device. */
let kept: (id: string) => boolean = () => false;

/** My devices tells how to ask which workspaces it keeps on this device. */
export function setKeptWorkspaces(keeps: (id: string) => boolean): void {
  kept = keeps;
}

/** Whether my devices sync workspace `id` on this device: switched on, and kept here. */
export function syncedHere(id: string): boolean {
  return group.switchedOn.has(id) && kept(id);
}

/** My devices tells which workspaces its group's list names (`on` among them) and its devices. */
export function setGroupWorkspaces(workspaces: Iterable<{ id: string; on: boolean }>, members: Iterable<string>): void {
  const all = [...workspaces];
  group = {
    listed: new Set(all.map((w) => w.id)),
    switchedOn: new Set(all.filter((w) => w.on).map((w) => w.id)),
    members: new Set(members),
  };
}

/** Whether the end of workspace `id` is a switch-off by my own devices ([`isSwitchOff`]). */
export function endedBySwitchOff(id: string, removedBy: string, left: boolean): boolean {
  return isSwitchOff(group, id, removedBy, left);
}

/** The running background workspaces. */
export function backgroundWorkspaces(): ReadonlyMap<string, BackgroundWorkspace> {
  return holders.runners;
}

// Eviction never plans a document of a workspace whose runner lives (architect review 3 M2).
setLinkedWorkspaces(() => holders.runners.keys());

/** Starts `id` from its marker (it is on this device already): `null` when it cannot. */
export function resumeBackground(id: string, name: string, label: string, host: BackgroundHost): Promise<BackgroundWorkspace | null> {
  return holders.start(id, async () => {
    const marker = await invoke<MarkerPayload | null>("workspace_marker_share", { workspace: id }).catch(() => null);
    const keys = marker ? await host.keys(id) : null;
    if (!marker || !keys) {
      return null;
    }
    await wasmReady();
    const session = new WasmSession(mintPeerId());
    const resumed = session.resume_workspace(
      new Uint8Array(marker.share_json),
      new Uint8Array(marker.keyring_log),
      new Uint8Array(marker.list),
      name,
      label,
      JSON.stringify(keys.keys),
      fromHex(keys.identity),
      random(32),
      random(32),
      Date.now(),
    );
    if (!resumed) {
      session.free();
      return null;
    }
    return new BackgroundWorkspace(id, name, session, host, false);
  });
}

/** Arrives in `id` as a member the device group admitted (criteria 10, 11): its folder exists
 * (empty, or a copy the maker chose to connect, criterion 14). */
export function arriveBackground(
  id: string,
  name: string,
  server: string,
  label: string,
  host: BackgroundHost,
  forEditor = false,
): Promise<BackgroundWorkspace | null> {
  const join = async () => {
    const keys = await host.keys("");
    if (!keys) {
      return null;
    }
    // A browser that does not keep the workspace joins in subset mode (`specs/yccg-cloud` 20.13 A2).
    const held = isTauri ? null : await heldStreamsOf(id).catch(() => null);
    await wasmReady();
    const session = new WasmSession(mintPeerId());
    const started = session.join_synced_workspace(
      server,
      id,
      name,
      label,
      fromHex(keys.identity),
      random(32),
      random(32),
      Date.now(),
    );
    if (!started) {
      session.free();
      return null;
    }
    startInMode(session, { browser: !isTauri, kept: keptHere.has(id) }, held ?? { untagged: 0, streams: [] });
    return new BackgroundWorkspace(id, name, session, host, true);
  };
  return holders.start(id, join, forEditor);
}

/** The workspaces whose list a browser fetches for an opening (a press on its row): their
 * background link stays until the editor claims it. */
export const listFetches = new Set<string>();

/** Fetches the list of workspace `id` for an opening (browser, 20.2): its join runs in the
 * background in subset mode until the editor claims it. */
export function arriveForList(id: string, name: string, server: string, label: string): Promise<BackgroundWorkspace | null> {
  return arriveBackground(id, name, server, label, defaultHost);
}

/** Runs `session`, which shares `id` from a folder that is not open (Sync these): its files are
 * left alone until `release` (the Share writes them first). */
export function adoptBackground(id: string, name: string, session: WasmSession, host: BackgroundHost): BackgroundWorkspace {
  const runner = new BackgroundWorkspace(id, name, session, host, false);
  runner.held = true;
  holders.runners.set(id, runner);
  return runner;
}

/** One synced workspace held in the background. */
export class BackgroundWorkspace {
  readonly id: string;
  readonly name: string;
  readonly session: WasmSession;
  private readonly host: BackgroundHost;
  private readonly transport: SyncTransport;
  private writer: BackgroundWriterLink | null = null;
  private readonly failedDocuments = new Set<string>();
  /** Documents whose joined container is being merged into a file that was here. */
  private readonly merging = new Set<string>();
  /** File writes run one after the other. */
  private chain: Promise<void> = Promise.resolve();
  private joining: boolean;
  private joined = new Map<string, string[]>();
  private slowAt = 0;
  private markerAt = 0;
  private scanAt = 0;
  private scanning = false;
  private building = false;
  /** A refused snapshot build (a listed file missing) tries again from this time (Unix ms). */
  private snapshotRetryAt = 0;
  private sweeping = false;
  private stopped = false;
  private index = "";
  /** While Share writes the files, the marker and the list are not touched. */
  held = false;

  constructor(id: string, name: string, session: WasmSession, host: BackgroundHost, joining: boolean) {
    this.id = id;
    this.name = name;
    this.session = session;
    this.host = host;
    this.joining = joining;
    this.transport = new SyncTransport(relaySocketFor, undefined, () => !this.stopped, prepareSession, sessionWatch);
    this.transport.attach(session);
    // The stored "room is tagged" goes in before the first push (should 7).
    void linkSync.start(session, id, () => !this.stopped).then(() => this.transport.drain());
    this.transport.drain();
  }

  /** "Change address..." moved this workspace to `address` (already checked and proven): the
   * session connects there at once. */
  moveServer(address: string): boolean {
    const moved = this.session.set_workspace_server(address, Date.now());
    this.transport.drain();
    return moved;
  }

  /** Whether the room admitted the session (`connected`), it gave up (`not-connected`), or
   * neither yet. */
  get state(): string {
    return this.connection.state;
  }

  /** The connection state as [`state`], and why the link ended (`refused`, `removed`), "" while
   * it lives. */
  get connection(): { state: string; ended: string; access: string } {
    try {
      const view = JSON.parse(this.session.share_view_json()) as {
        state?: string;
        ended?: string | null;
        access?: { kind?: string } | null;
      };
      return { state: view.state ?? "", ended: view.ended ?? "", access: view.access?.kind ?? "" };
    } catch {
      return { state: "", ended: "", access: "" };
    }
  }

  /** Whether the session still holds its link. */
  get live(): boolean {
    return !this.stopped && this.session.has_workspace_link();
  }

  /** One step of the page's timer: the socket, notices and keys; the files every 250 ms. */
  tick(now: number): void {
    if (this.stopped) {
      return;
    }
    this.transport.tick();
    for (let notice = this.session.take_sync_notice(); notice !== ""; notice = this.session.take_sync_notice()) {
      const { text, alert } = JSON.parse(notice) as { text: string; alert: boolean };
      this.host.notice(sync_text_for_host(text, isTauri), alert);
    }
    const keys = this.session.take_key_update();
    if (keys !== "") {
      const { room, keys: list } = JSON.parse(keys) as { room: string; keys: [number, string][] };
      void invoke("write_document_keys", { room, keys: list }).catch(() => undefined);
    }
    if (now - this.slowAt < SLOW_MS) {
      return;
    }
    this.slowAt = now;
    if (this.session.workspace_removed()) {
      this.removed();
      return;
    }
    if (!this.session.has_workspace_link() || this.held) {
      return;
    }
    this.collectWrites();
    if (!this.joining) {
      linkSync.pump(this.session, this.id, (write) => {
        this.chain = this.chain.then(write);
      });
    }
    if (this.givingUp()) {
      // The editor opened the workspace and takes the link: only the join ends here, and the
      // cursor goes into the marker with the hand-over.
      return;
    }
    this.feedWriter();
    this.sweep();
    if (!this.building && Date.now() >= this.snapshotRetryAt && this.session.workspace_snapshot_ready() >= 0) {
      void this.buildSnapshot();
    }
    if (!this.joining && now - this.markerAt >= MARKER_MS) {
      this.markerAt = now;
      this.writeMarker();
    }
    if (!this.joining && !this.scanning && now - this.scanAt >= SCAN_MS) {
      this.scanAt = now;
      this.scanning = true;
      this.chain = this.chain.then(() => this.followList()).finally(() => {
        this.scanning = false;
      });
    }
  }

  /** The editor opened this workspace and nothing of a join is left to write: from here on only
   * the editor writes the files; records not written yet go over with the link. */
  private givingUp(): boolean {
    return holders.editor === this.id && !this.joining && this.merging.size === 0;
  }

  /** The network is back: reconnect at once. */
  networkBack(): void {
    this.transport.networkBack();
  }

  /** Carries out what the session just queued (after a reconcile). */
  drive(): void {
    this.transport.drain();
  }

  /** Writes the marker, closes the socket and ends the worker; the session is freed. */
  async stop(): Promise<void> {
    if (this.stopped) {
      return;
    }
    if (holders.runners.get(this.id) === this) {
      holders.runners.delete(this.id);
    }
    this.writeMarker();
    await this.chain;
    this.stopped = true;
    this.session.leave_sync();
    this.transport.drain();
    this.transport.attach(null);
    this.transport.dispose();
    this.writer?.stop();
    this.writer = null;
    this.session.free();
  }

  /** Resolves once the join and the merges into files that were here are written (R3b), the link
   * ended, or `goOn` says no. */
  async joinSettled(goOn: () => boolean): Promise<void> {
    while (this.live && goOn() && (this.joining || this.merging.size > 0)) {
      await new Promise((resolve) => window.setTimeout(resolve, 100));
    }
    await this.chain;
  }

  /** Hands the link over to the editor that opens this workspace (S2): the marker is written,
   * the socket closes, the link with its queue comes out and the session is freed. */
  async handOff(): Promise<unknown> {
    if (this.stopped) {
      return null;
    }
    if (holders.runners.get(this.id) === this) {
      holders.runners.delete(this.id);
    }
    this.writeMarker();
    await this.chain;
    this.stopped = true;
    const link = detachWorkspaceLink(this.session, Date.now(), () => this.transport.drain());
    this.transport.attach(null);
    this.transport.dispose();
    this.writer?.stop();
    this.writer = null;
    this.session.free();
    return link;
  }

  /** The sweep and the stored marks on the write chain (S1, S6), one pass at a time. */
  private sweep(): void {
    if (this.sweeping || this.joining) {
      return;
    }
    this.sweeping = true;
    const files: SweepFiles = {
      place: (raw) => parsePlace(raw),
      read: (place, document) => (place.kind === "unknown" ? Promise.resolve(null) : this.read(place, document)),
      write: (place, document, bytes) => (place.kind === "unknown" ? Promise.resolve(false) : this.write(place, document, bytes, false)),
    };
    const live = () => !this.stopped;
    this.chain = this.chain
      .then(() => sweepUnsent(this.session, files, live))
      .then(() => (live() ? writeStoredMarks(this.session, files, live) : undefined))
      .then(() => this.transport.drain())
      .catch(() => undefined)
      .finally(() => {
        this.sweeping = false;
      });
  }

  /** Leave my devices here: its own removal goes out, then it stops (criterion 27); the folder
   * stays as a local workspace, so it never reconnects to the room it left. */
  async leave(): Promise<boolean> {
    if (!this.session.leave_synced_workspace()) {
      return false;
    }
    this.transport.drain();
    await this.chain;
    await invoke("clear_workspace_marker_share", { workspace: this.id }).catch(() => undefined);
    this.stopped = true;
    holders.runners.delete(this.id);
    this.transport.attach(null);
    this.writer?.stop();
    this.session.free();
    return true;
  }

  private removed(): void {
    // Criteria 13 and 24: the folder stays as a local workspace with every document. A
    // switch-off drops the share; any other end keeps the way back (`specs/0097` criterion 20).
    const ended = Array.from(this.session.workspace_ended_json());
    const switchedOff = endedBySwitchOff(this.id, this.session.share_removed_by_hex(), parseEnded(ended)?.left ?? false);
    const end =
      switchedOff || ended.length === 0
        ? invoke("clear_workspace_marker_share", { workspace: this.id })
        : invoke("end_workspace_marker_share", { workspace: this.id, ended_json: ended });
    this.chain = this.chain.then(() =>
      end.then(
        () => undefined,
        () => undefined,
      ),
    );
    if (switchedOff) {
      // Another maker's removal or a leave was told by the session in its own words.
      this.host.notice(devices_no_longer_synced_notice(this.name), false);
    }
    this.host.ended(this.id, true);
    void this.stop();
  }

  private writeMarker(): void {
    if (this.stopped || this.joining) {
      return;
    }
    const marker = this.session.take_workspace_marker();
    if (!marker) {
      return;
    }
    const payload = {
      share_json: Array.from(marker.share_json),
      keyring_log: Array.from(marker.keyring_log),
      list: Array.from(marker.list),
    };
    marker.free();
    const joined = this.joined;
    this.joined = new Map();
    this.chain = this.chain.then(async () => {
      await invoke("write_workspace_marker_share", { marker: payload, workspace: this.id }).catch(() => undefined);
      if (joined.size > 0) {
        await invoke("write_workspace_index", {
          documents: [...joined].map(([document, path]) => ({ document, path })),
          workspace: this.id,
        }).catch(() => undefined);
      }
    });
  }

  /** The first copy's folders and documents (criterion 10); a document whose file is here
   * already (Connect this folder, criterion 14) is merged into it by the writer. */
  private collectWrites(): void {
    const writes: { kind: string; path: string[]; document: string; bytes: Uint8Array }[] = [];
    for (let write = this.session.next_workspace_write(); write; write = this.session.next_workspace_write()) {
      writes.push({
        kind: write.kind,
        path: JSON.parse(write.path) as string[],
        document: write.document,
        bytes: write.bytes,
      });
      write.free();
    }
    if (this.joining && this.session.workspace_id_hex() !== "" && writes.length === 0) {
      this.joining = false;
    }
    if (writes.length === 0) {
      return;
    }
    this.chain = this.chain.then(async () => {
      for (const write of writes) {
        if (write.kind === "deleted") {
          await invoke("write_deleted_document", { document: write.document, workspace: this.id }, write.bytes).catch(
            () => undefined,
          );
          this.session.workspace_document_written(write.document);
          continue;
        }
        const op = { kind: write.kind === "folder" ? "create-folder" : "create-document", path: write.path };
        const created = await invoke("apply_workspace_op", { op, workspace: this.id }, write.kind === "folder" ? undefined : write.bytes).then(
          () => true,
          (code: unknown) => code !== "exists",
        );
        if (write.kind !== "document") {
          continue;
        }
        this.joined.set(write.document, write.path);
        this.session.workspace_document_written(write.document);
        if (!created) {
          // A copy holds this document: both histories meet in its file.
          this.merging.add(write.document);
          this.send([{ document: write.document, seq: 0, kind: "container", bytes: write.bytes }]);
        }
      }
    });
  }

  private send(items: WriterItem[]): void {
    this.writer ??= new BackgroundWriterLink(mintPeerId(), (answer) => this.onWriter(answer));
    this.writer.send({ type: "records", items }, items.map((item) => item.bytes.buffer));
  }

  private feedWriter(): void {
    const items: WriterItem[] = [];
    for (let item = this.session.next_background_item(); item; item = this.session.next_background_item()) {
      items.push({ document: item.document, seq: item.seq, kind: item.kind, bytes: item.bytes });
      item.free();
    }
    if (items.length > 0) {
      this.send(items);
    }
  }

  private onWriter(answer: WriterResponse): void {
    const link = this.writer;
    if (!link || this.stopped) {
      return;
    }
    const { document } = answer as { document?: string };
    if (answer.type === "need" && document) {
      const place = parsePlace(this.session.workspace_document_place(document));
      if (place.kind === "unknown") {
        link.send({ type: "later", document });
        return;
      }
      void this.read(place, document).then((file) => {
        if (file) {
          link.send({ type: "file", document, workspace: this.id, bytes: file }, [file.buffer]);
        } else {
          link.send({ type: "create", document, workspace: this.id });
        }
      });
    } else if (answer.type === "written") {
      this.failedDocuments.delete(answer.document);
      this.chain = this.chain.then(async () => {
        if (this.stopped) {
          return;
        }
        const place = parsePlace(this.session.workspace_document_place(answer.document));
        const bytes = writtenFile(this.session, answer.document, answer.bytes, answer.unsent,
          () => this.host.notice("A workspace update could not be sent; local changes remain unsent.", true));
        const wrote = await this.write(place, answer.document, bytes, answer.created);
        reportWritten(this.session, answer, wrote);
        if (!wrote) {
          // At once, so the worker has them again before it writes a later record of the document
          // (it rests between two writes); a hand-over takes them back from it.
          this.feedWriter();
        }
        this.merging.delete(answer.document);
      });
    } else if (answer.type === "skipped" && answer.through >= 0) {
      this.merging.delete(answer.document);
      this.session.background_written(answer.document, answer.through);
    } else if (answer.type === "failed") {
      this.merging.delete(answer.document);
      // The records stay waiting; what one of them builds on is fetched again (c1 fix round 7).
      this.session.background_write_failed(answer.document);
      this.transport.drain();
      if (answer.message && !this.failedDocuments.has(answer.document)) {
        this.failedDocuments.add(answer.document);
        this.host.notice(answer.message, true);
      }
    }
  }

  private read(place: DocumentPlace, document: string): Promise<Uint8Array<ArrayBuffer> | null> {
    const read =
      place.kind === "file"
        ? invoke<ArrayBuffer>("read_workspace_document", { path: place.path, workspace: this.id })
        : invoke<ArrayBuffer>("read_deleted_document", { document, workspace: this.id });
    return read.then(answerBytes, () => null);
  }

  private write(place: DocumentPlace, document: string, bytes: Uint8Array, created: boolean): Promise<boolean> {
    if (this.givingUp()) {
      return Promise.resolve(false);
    }
    const workspace = this.id;
    const write =
      place.kind === "deleted"
        ? invoke("write_deleted_document", { document, workspace }, bytes)
        : place.kind === "file" && created
          ? invoke("apply_workspace_op", { op: { kind: "create-document", path: place.path }, workspace }, bytes)
          : place.kind === "file"
            ? invoke("replace_workspace_document", { path: place.path, workspace }, bytes)
            : Promise.reject(new Error("no place"));
    return write.then(
      () => true,
      () => false,
    );
  }

  /** A workspace snapshot the room asked for, from the files once they hold its records. */
  private async buildSnapshot(): Promise<void> {
    this.building = true;
    try {
      const wanted = this.session.workspace_snapshot_documents_json();
      const files = await snapshotFiles(JSON.parse(wanted) as SnapshotEntry[], (entry) =>
        this.read(entry.path ? { kind: "file", path: entry.path } : { kind: "deleted" }, entry.document),
      );
      if (!files) {
        // A listed file is missing: no snapshot, which would drop that document (must 3).
        this.snapshotRetryAt = Date.now() + SNAPSHOT_RETRY_MS;
        return;
      }
      if (this.stopped || this.session.workspace_snapshot_ready() < 0 || this.session.workspace_snapshot_documents_json() !== wanted) {
        return;
      }
      for (const [document, bytes] of files) {
        this.session.add_workspace_snapshot_document(document, bytes);
      }
      this.session.finish_workspace_snapshot(random(16));
      this.transport.drain();
    } finally {
      this.building = false;
    }
  }

  /** Brings the folder to the shared list once (`0095` criteria 35 to 41): the session plans
   * from the host's scan, this runs the steps. Nothing is open here, so a deleted document goes
   * to the trash at once. */
  private async followList(): Promise<void> {
    if (this.stopped) {
      return;
    }
    const scan = await invoke<SharedScan>("scan_shared_workspace", { workspace: this.id }).catch(() => null);
    if (!scan || this.stopped) {
      return;
    }
    const plan = parseDiskPlan(this.session.workspace_disk_plan(JSON.stringify(scan), Date.now(), random(16)));
    if (!plan) {
      return;
    }
    for (const step of plan.steps) {
      if (!(await this.runStep(step))) {
        return;
      }
    }
    const index = JSON.stringify(plan.settled);
    if (index !== this.index) {
      this.index = index;
      await invoke("write_workspace_index", { documents: plan.settled, workspace: this.id }).catch(() => undefined);
    }
  }

  private runStep(step: DiskStep): Promise<boolean> {
    const workspace = this.id;
    const done = (call: Promise<unknown>) =>
      call.then(
        () => true,
        () => false,
      );
    switch (step.kind) {
      case "create-folder":
        return done(invoke("apply_workspace_op", { op: { kind: "create-folder", path: step.path }, workspace }));
      case "move":
        return done(invoke("apply_workspace_op", { op: { kind: "move", from: step.from, to: step.to }, workspace }));
      case "write":
        // Restore writes the kept copy; a new document is written by the background writer.
        return done(invoke("restore_workspace_document", { document: step.document, path: step.path, workspace })).then(
          () => true,
        );
      case "keep":
        return done(invoke("keep_workspace_document", { path: step.path, document: step.document, trash: false, workspace }));
      case "trash-document":
        return done(invoke("keep_workspace_document", { path: step.path, document: step.document, trash: true, workspace }));
      case "trash":
        return done(invoke("apply_workspace_op", { op: { kind: "trash", path: step.path }, workspace }));
    }
  }
}
