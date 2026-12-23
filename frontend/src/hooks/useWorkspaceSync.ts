// A shared workspace in the page (`specs/0095-workspace` criteria 25 to 33, ADR 0037 decisions 8
// and 9): Share workspace, joining by a `2.` link into a chosen folder, reconnecting a shared
// workspace when its folder opens, and the files the session hands out (the join's documents and
// the marker). Every rule and word is Rust's; this carries bytes between the session and the host.

import { useCallback, useEffect, useRef, useState } from "react";

import type { CollaborationApi } from "@/hooks/useCollaboration";
import type { EditorSession } from "@/hooks/useEditorSession";
import type { ProjectApi } from "@/hooks/useProject";
import type { ScannedEntryData, WorkspaceApi } from "@/hooks/useWorkspace";
import { useSharedTree } from "@/hooks/useSharedTree";
import { useWorkspaceWriter } from "@/hooks/useWorkspaceWriter";
import {
  arriveForOpen,
  claimRunner,
  dropForeignMarker,
  editorOpens,
  endedBySwitchOff,
  onOpenUnlinked,
  openRoomNow,
  releaseToBackground,
  runnerHolds,
  syncedHere,
} from "@/lib/backgroundWorkspace";
import { openStep } from "@/lib/workspaceHolder";
import { readWorkspaceEnded } from "@/lib/endedMarker";
import { AccessAsk } from "@/lib/accessAsk";
import { answerBytes } from "@/lib/binaryArgs";
import { mintPeerId } from "@/lib/editorSession";
import { openTarget } from "@/lib/openTarget";
import { relayCredentials } from "@/lib/relayCredentialState";
import { parseEnded } from "@/lib/endedRecord";
import { STALL_MS } from "@/lib/stallWatch";
import { linkSync } from "@/lib/linkSync";
import { keptHere, startInMode } from "@/lib/subsetStart";
import { heldStreamsOf } from "@/platform/browserStreams";
import { linkAction, markerIncomplete, markerRoomOf, serial, settled } from "@/lib/workspaceResume";
import { adoptOpenDocument, commitShare, prepareShare, toHex } from "@/lib/workspaceShare";
import type { WorkspaceAnswer } from "@/lib/workspaceRows";
import { invoke, isTauri } from "@/platform/host";
import {
  cloud_list_marker_server,
  invite_link_server,
  invite_link_workspace,
  join_folder_refusal_text,
  cloud_requires_login_to_add,
  normalize_server_address,
  workspace_removed_text,
  devices_no_longer_synced_notice,
  devices_text,
  WasmSession,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

/** A handed link that no session takes goes on in a background holder (released, so the
 * workspace is no longer the editor's open room). */
function keepInBackground(handed: unknown): void {
  const holder = new WasmSession(mintPeerId());
  holder.attach_workspace_link(handed as never);
  releaseToBackground(holder, linkName(holder));
  holder.free();
}

/** A pause of `ms` milliseconds. */
function wait(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

/** How often the link of an opened workspace is tried while opens and closes come between. */
const LINK_TRIES = 20;
/** How often the marker's files are written at most (ms). */
const MARKER_MS = 2000;
/** How often the session's hand-outs are collected (ms). */
const PUMP_MS = 250;
/** How long Share waits for the server's first answer (ms). */
const SHARE_WAIT_MS = 15_000;
/** The failure word of a Share the cloud refused for want of a login. */
const LOGIN_REQUIRED = "login-required";

/** Where Share workspace stands. */
export type SharePhase =
  | { kind: "idle" }
  | { kind: "uploading"; done: number; total: number }
  | { kind: "waiting" }
  | { kind: "failed"; text: string };

/** The folder chosen for a joined workspace, or why it was refused. */
export interface JoinFolder {
  path: string;
  refusal: string;
}


export interface WorkspaceSyncApi {
  share: SharePhase;
  /** Names of documents Share left out (unreadable, or a name the list refuses). */
  notAdded: string[];
  /** Shares the open workspace (after the unsaved-changes check). */
  shareWorkspace: () => void;
  /** Cancels a running Share: nothing is written, the open document comes back. */
  cancelShare: () => void;
  joinFolder: JoinFolder;
  /** Choose folder… of a workspace join. */
  chooseJoinFolder: () => void;
  /** Joins the workspace of a `2.` link into the chosen folder. */
  joinWorkspace: (link: string) => void;
  /** The open workspace is a shared one (its marker names a room, or the session carries its
   * link). */
  sharedOpen: boolean;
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

/** The last component of a path the host shows. */
function folderName(path: string): string {
  const parts = path.split(/[\\/]/).filter((part) => part !== "");
  return parts[parts.length - 1] ?? path;
}

interface MarkerPayload {
  share_json: number[];
  keyring_log: number[];
  list: number[];
}

/** The name of the workspace whose link `session` carries, as its Share view says it. */
function linkName(session: WasmSession): string {
  try {
    return (JSON.parse(session.share_view_json()) as { workspace?: { name?: string } }).workspace?.name ?? "";
  } catch {
    return "";
  }
}

/** The connection state the session's Share view reports. */
function shareState(session: WasmSession): string {
  try {
    return (JSON.parse(session.share_view_json()) as { state?: string }).state ?? "";
  } catch {
    return "";
  }
}

export function useWorkspaceSync(
  editor: EditorSession,
  project: ProjectApi,
  collab: CollaborationApi,
  workspace: WorkspaceApi,
): WorkspaceSyncApi {
  const { getSession, showHistoryNotice } = editor;
  const refs = useRef({ project, collab, workspace });
  useEffect(() => {
    refs.current = { project, collab, workspace };
  });
  const [share, setShare] = useState<SharePhase>({ kind: "idle" });
  const [notAdded, setNotAdded] = useState<string[]>([]);
  const [joinFolder, setJoinFolder] = useState<JoinFolder>({ path: "", refusal: "" });
  // The workspace (by name) found shared; another or a closed one is not.
  const [sharedName, setSharedName] = useState("");
  /** While Share runs, the marker is not written: the files are committed only on success. */
  const sharingRef = useRef(false);
  /** The Share run that may go on; Cancel and the watchdog count it up. */
  const shareRunRef = useRef(0);
  /** The workspace id of a join, until the chosen folder became the workspace. */
  const joiningRef = useRef<string | null>(null);
  const joinedIndexRef = useRef(new Map<string, string[]>());
  const writingRef = useRef<Promise<void>>(Promise.resolve());
  const lastMarkerRef = useRef(0);
  /** The session whose removal from the workspace was handled. */
  const removedRef = useRef<WasmSession | null>(null);
  // The retries after a passphrase reach the latest callbacks.
  const resumeRef = useRef<() => Promise<void>>(async () => undefined);
  const runShareRef = useRef<(run: number) => Promise<void>>(async () => undefined);
  const startJoinRef = useRef<(link: string, folder: string) => Promise<void>>(async () => undefined);

  /** Writes `index.json` for the documents named. */
  const writeIndex = useCallback(async (documents: Map<string, string[]>) => {
    await invoke("write_workspace_index", {
      documents: [...documents].map(([document, path]) => ({ document, path })),
    }).catch(() => undefined);
  }, []);

  /** After a link was handed to the editor's session: the open document's file is read again,
   * and what the previous holder's writer wrote into it after the document was read goes in as
   * received records (c1 fix round 8, N22 and N24). */
  const catchUpOpenFile = useCallback(
    async (session: WasmSession) => {
      const path = refs.current.workspace.openPathNow();
      if (!path) {
        return;
      }
      const bytes = await invoke<ArrayBuffer>("read_workspace_document", { path })
        .then(answerBytes)
        .catch(() => null);
      if (bytes && getSession() === session && session.has_workspace_link()) {
        session.workspace_merge_open_file(bytes);
      }
    },
    [getSession],
  );

  /** The editor's session takes a link a background holder handed over. Nothing to take it, or the
   * workspace was let go meanwhile (`!still()`): it goes on in the background, never dropped, so the
   * workspace keeps its marker (F1x99, N30). */
  const takeHanded = useCallback(
    async (handed: unknown, still: () => boolean) => {
      const current = await settled(getSession, wait);
      if (!current || current.has_workspace_link() || !still()) {
        keepInBackground(handed);
        return;
      }
      current.attach_workspace_link(handed as never);
      refs.current.collab.drive(current);
      await catchUpOpenFile(current);
    },
    [getSession, catchUpOpenFile],
  );

  /** One try to link the workspace whose folder is open (criterion 33): `true` when it is linked, a
   * local one, or cannot be linked now; `false` when another open or close came between, or its
   * runner moved, so everything is read again. What the folder is comes from its own marker, never
   * from another workspace that opened meanwhile (c1 fix round 12, N47). */
  const linkOpen = useCallback(async (): Promise<boolean> => {
    // An open or close that runs ends first: until then "the open workspace" may be another one's.
    const ticket = await openTarget.settled();
    const still = () => openTarget.holds(ticket);
    let id = openRoomNow();
    // The session is `null` while a document is being attached: a workspace opened in that moment
    // waits for it instead of staying unlinked (`specs/yccg-cloud` c1 UX pass 1, finding 12).
    const session = await settled(getSession, wait);
    if (id === "" || joiningRef.current) {
      return true;
    }
    const marker = await invoke<MarkerPayload | null>("workspace_marker_share").catch(() => null);
    const ended = marker ? null : await readWorkspaceEnded();
    if (!session || !still()) {
      return false;
    }
    const name = refs.current.workspace.name;
    const room = marker ? markerRoomOf(marker.share_json) : "";
    if (isTauri && room !== "" && room !== id) {
      // The desktop's folder is the room its marker names.
      id = room;
      editorOpens(room);
    }
    const step = openStep({
      id,
      room: marker ? room : null,
      complete: marker !== null && !markerIncomplete(marker),
      store: !isTauri,
      held: runnerHolds(id),
      synced: ended === null && syncedHere(id),
    });
    if (step === "local") {
      return true;
    }
    // The session carries the opened workspace's link already, none, or (after a switch that went
    // wrong) another workspace's, which goes on in the background (c1 UX pass 4, N18).
    const linked = getSession();
    setSharedName(name);
    if (linked?.has_workspace_link()) {
      if (linkAction(linked.workspace_id_hex() ?? "", id) === "keep") {
        return true;
      }
      releaseToBackground(linked, linkName(linked));
    }
    if (step === "arrive") {
      if (marker) {
        // Another workspace's marker (c1 UX pass 5, N20), or one cut short (c1 fix round 7).
        await dropForeignMarker(id);
      }
      // A marker cut short names no server: the workspace arrives on the group's (R3a).
      const named = marker ? cloud_list_marker_server(Uint8Array.from(marker.share_json)) : "";
      const server = named !== "" ? named : normalize_server_address(refs.current.collab.server);
      // Now its runner joins, and the next try claims it; My devices asks again when it cannot.
      return server === "" || !(await arriveForOpen(id, name, server, refs.current.collab.name));
    }
    if (step === "claim") {
      // A synced workspace held in the background hands its link over with its queue.
      // The next try finds the link on the session, or goes on without the runner.
      await claimRunner(id, still, (handed) => takeHanded(handed, still));
      return false;
    }
    if (!marker) {
      return false;
    }
    const keys = await refs.current.collab.deviceKeys(room, () => void resumeSerial.current?.());
    // A browser resumes a workspace it does not keep in subset mode from its stored cursors.
    const held = isTauri ? null : await heldStreamsOf(id).catch(() => null);
    const current = await settled(getSession, wait);
    if (!keys) {
      return true;
    }
    if (!current || !still()) {
      return false;
    }
    if (current.has_workspace_link()) {
      return true;
    }
    current.resume_workspace(
      new Uint8Array(marker.share_json),
      new Uint8Array(marker.keyring_log),
      new Uint8Array(marker.list),
      name,
      refs.current.collab.name,
      JSON.stringify(keys.keys),
      fromHex(keys.identity),
      random(32),
      random(32),
      Date.now(),
    );
    startInMode(current, { browser: !isTauri, kept: keptHere.has(id) }, held ?? { untagged: 0, streams: [] });
    // The stored "room is tagged" goes in before the first push (should 7).
    await linkSync.start(current, id, () => getSession() === current && current.has_workspace_link());
    refs.current.collab.drive(current);
    await catchUpOpenFile(current);
    return true;
  }, [getSession, catchUpOpenFile, takeHanded]);

  /** Links the open workspace, however its open went. */
  const resume = useCallback(async () => {
    for (let tries = 0; tries < LINK_TRIES && !(await linkOpen()); tries += 1);
  }, [linkOpen]);

  const writerNotice = useCallback((text: string) => showHistoryNotice(text, 8000, "canvas", "alert"), [showHistoryNotice]);
  const { pump: pumpWriter, stop: stopWriter } = useWorkspaceWriter(getSession, collab.drive, writingRef, writerNotice);
  useSharedTree(getSession, project, workspace, writingRef);

  // One resume at a time (c1 UX pass 4, N16): two that overlapped made two holders of one room.
  const resumeSerial = useRef<(() => Promise<void>) | null>(null);
  resumeSerial.current ??= serial(() => resumeRef.current());

  // My devices finds the open workspace synced and unlinked: its group was known later.
  useEffect(() => {
    onOpenUnlinked(() => void resumeSerial.current?.());
    return () => onOpenUnlinked(null);
  }, []);

  const opened = workspace.open ? workspace.name : "";
  // Each opening asks again, also of the workspace that was open already (Save to cloud into it).
  const opens = workspace.opens;
  useEffect(() => {
    if (opened !== "") {
      void resumeSerial.current?.();
      return undefined;
    }
    // A closed workspace's waiting records stay in its room: the worker ends.
    stopWriter();
    return undefined;
  }, [opened, opens, stopWriter]);

  // A workspace link the cloud refused (login required, account disabled) asks again at window
  // focus and every ten minutes: the ended link is dropped and the marker resumes it
  // (`specs/yccg-cloud` ux-notes 15.3). Never in a loop, and local work never waits for it.
  // A change of the page's session asks at once too: a sign-in readmits what a missing ticket refused.
  useEffect(() => {
    const ask = new AccessAsk((listener) => relayCredentials.onSessionChange(listener));
    const onFocus = () => ask.focus();
    window.addEventListener("focus", onFocus);
    const timer = window.setInterval(() => {
      const session = getSession();
      const refused = session !== null && session.has_workspace_link() && session.cloud_access_kind() !== "";
      if (ask.tick(refused, Date.now()) && session !== null) {
        session.drop_ended_link();
        void resumeSerial.current?.();
      }
    }, 1000);
    return () => {
      ask.dispose();
      window.removeEventListener("focus", onFocus);
      window.clearInterval(timer);
    };
  }, [getSession]);

  /** The join's folders and documents, written in order (criterion 28). */
  const writeJoined = useCallback(
    (writes: { kind: string; path: string[]; document: string; bytes: Uint8Array }[]) => {
      // Aimed at the workspace open now: they never land in the next one (c1 UX pass 5, N20).
      const ticket = openTarget.ticket();
      writingRef.current = writingRef.current.then(async () => {
        if (!openTarget.holds(ticket)) {
          return;
        }
        const id = joiningRef.current;
        if (id) {
          const answer = await invoke<WorkspaceAnswer>("start_joined_workspace", { id }).catch(
            (): WorkspaceAnswer => ({ kind: "refused", code: "not-found" }),
          );
          joiningRef.current = null;
          if (answer.kind !== "opened") {
            return;
          }
          refs.current.workspace.adoptOpened(answer);
          setJoinFolder({ path: "", refusal: "" });
        }
        for (const write of writes) {
          if (!openTarget.holds(ticket)) {
            return;
          }
          if (write.kind === "deleted") {
            // A deleted document's state from the joined snapshot: its kept copy (criterion 40).
            await invoke("write_deleted_document", { document: write.document }, write.bytes).catch(() => undefined);
            getSession()?.workspace_document_written(write.document);
            continue;
          }
          const op =
            write.kind === "folder"
              ? { kind: "create-folder", path: write.path }
              : { kind: "create-document", path: write.path };
          // A folder or file that is already there was written before: it counts as written.
          await (write.kind === "folder"
            ? invoke("apply_workspace_op", { op })
            : invoke("apply_workspace_op", { op }, write.bytes)
          ).catch(() => undefined);
          if (write.kind === "document") {
            joinedIndexRef.current.set(write.document, write.path);
            getSession()?.workspace_document_written(write.document);
          }
        }
        void refs.current.workspace.rescan();
      });
    },
    [getSession],
  );

  // The session's hand-outs: the join's files and the marker.
  useEffect(() => {
    const timer = window.setInterval(() => {
      const session = getSession();
      if (!session) {
        return;
      }
      if (session.workspace_removed() && removedRef.current !== session) {
        // Criterion 44: the workspace is a local one now; every document stays.
        removedRef.current = session;
        setSharedName("");
        const id = openRoomNow();
        // A switch-off drops the share; a removal or leave keeps the marker's ended record and
        // every document's record for the way back (`specs/0097` criteria 15 and 20).
        const ended = Array.from(session.workspace_ended_json());
        const switchedOff =
          id !== "" && endedBySwitchOff(id, session.share_removed_by_hex(), parseEnded(ended)?.left ?? false);
        // Never into a workspace that is opening meanwhile (c1 UX pass 5, N20).
        if (openTarget.ticket() !== null) {
          void (switchedOff || ended.length === 0
            ? invoke("clear_workspace_marker_share")
            : invoke("end_workspace_marker_share", { ended_json: ended })
          ).catch(() => undefined);
        }
        const left = parseEnded(ended)?.left ?? false;
        if (switchedOff) {
          // Switched off for my devices (0096 ux-notes 6.4): a notice, the copy stays.
          showHistoryNotice(devices_no_longer_synced_notice(refs.current.workspace.name), 5000, "canvas", "status");
        } else if (!left) {
          // A leave is told by the session in its own words (`specs/0097` ux-notes 5.2).
          refs.current.workspace.showRemoved(workspace_removed_text());
        }
      }
      if (!session.workspace_removed() && removedRef.current === session && session.has_workspace_link()) {
        // Sync again resumed it (`specs/0097` criterion 21): a later end is handled again.
        removedRef.current = null;
      }
      if (!session.has_workspace_link()) {
        // A join that was cancelled or refused leaves nothing to wait for.
        joiningRef.current = null;
        return;
      }
      if (!session.workspace_removed() && refs.current.workspace.open) {
        setSharedName(refs.current.workspace.name);
      }
      const writes: { kind: string; path: string[]; document: string; bytes: Uint8Array }[] = [];
      for (let write = session.next_workspace_write(); write; write = session.next_workspace_write()) {
        writes.push({
          kind: write.kind,
          path: JSON.parse(write.path) as string[],
          document: write.document,
          bytes: write.bytes,
        });
        write.free();
      }
      if (writes.length > 0) {
        writeJoined(writes);
      }
      pumpWriter(session);
      // The room's tagged fact and (browser) the stored cursors follow the files they cover.
      linkSync.pump(session, session.workspace_id_hex(), (write) => {
        writingRef.current = writingRef.current.then(write);
      });
      const now = Date.now();
      if (sharingRef.current || joiningRef.current || now - lastMarkerRef.current < MARKER_MS) {
        return;
      }
      // The marker names the room of the workspace open now: it is written only there (c1 UX
      // pass 5, N20), never into a workspace that opened while the write waited its turn.
      const ticket = openTarget.ticket();
      if (!refs.current.workspace.open || ticket === null) {
        return;
      }
      const marker = session.take_workspace_marker();
      if (!marker) {
        return;
      }
      lastMarkerRef.current = now;
      const payload = {
        share_json: Array.from(marker.share_json),
        keyring_log: Array.from(marker.keyring_log),
        list: Array.from(marker.list),
      };
      marker.free();
      writingRef.current = writingRef.current.then(async () => {
        if (!openTarget.holds(ticket)) {
          return;
        }
        await invoke("write_workspace_marker_share", { marker: payload }).catch(() => undefined);
        const joined = joinedIndexRef.current;
        if (joined.size > 0) {
          joinedIndexRef.current = new Map();
          await writeIndex(joined);
        }
      });
    }, PUMP_MS);
    return () => window.clearInterval(timer);
  }, [getSession, pumpWriter, showHistoryNotice, writeIndex, writeJoined]);

  /** Waits for the shared workspace's first connection; "" once connected, else the reason
   * ("cancelled" once Share was cancelled; the caller leaves the room then). */
  const connected = useCallback(
    (run: number) =>
      new Promise<string>((resolve) => {
        const started = Date.now();
        const timer = window.setInterval(() => {
          const session = getSession();
          const state = session ? shareState(session) : "";
          if (shareRunRef.current !== run) {
            window.clearInterval(timer);
            resolve("cancelled");
          } else if (state === "connected") {
            window.clearInterval(timer);
            resolve("");
          } else if (session?.cloud_access_kind() === "login-required") {
            // The cloud asks for a login before it makes a room: no waiting for a connection.
            window.clearInterval(timer);
            resolve(LOGIN_REQUIRED);
          } else if (state === "not-connected" || Date.now() - started > SHARE_WAIT_MS) {
            window.clearInterval(timer);
            session?.leave_sync();
            if (session) {
              refs.current.collab.drive(session);
            }
            resolve("cannot reach the server.");
          }
        }, 100);
      }),
    [getSession],
  );

  /** Share workspace (criterion 25): every document read and prepared in memory, the room made,
   * the snapshot uploaded; only then the files, the new id and the marker are written. It runs on
   * the open document's session and keeps it: the open document takes its record in place, so
   * nothing closes or reopens and the Share tab stays (`specs/0105` criterion 20). */
  const runShare = useCallback(async (run: number) => {
    const { workspace: ws, collab } = refs.current;
    const server = normalize_server_address(collab.server);
    const entries: ScannedEntryData[] = ws.scanned();
    /** Cancelled meanwhile (Cancel, the switch turned off, the watchdog): nothing is written. */
    const cancelled = () => shareRunRef.current !== run;
    /** A run that did not finish leaves no link of its attempt on the session. */
    const abandon = (session: WasmSession) => {
      session.leave_sync();
      collab.drive(session);
      session.drop_ended_link();
    };
    sharingRef.current = true;
    try {
      // The device's identity first: the genesis names it.
      const keys = await collab.deviceKeys("", () => void runShareRef.current(run));
      if (cancelled()) {
        return;
      }
      if (!keys) {
        setShare({ kind: "idle" });
        return;
      }
      const deps = {
        progress: (done: number, total: number) => {
          if (shareRunRef.current === run) {
            setShare({ kind: "uploading", done, total });
          }
        },
      };
      const prepared = await prepareShare(entries, deps);
      const { builder } = prepared;
      try {
        if (cancelled()) {
          return;
        }
        setNotAdded(prepared.notAdded);
        const session = getSession();
        if (!session) {
          setShare({ kind: "idle" });
          return;
        }
        setShare({ kind: "waiting" });
        const error = session.share_workspace(
          server,
          collab.name,
          ws.name,
          builder,
          fromHex(keys.identity),
          random(32),
          random(32),
          Date.now(),
        );
        collab.drive(session);
        const failure = error || (await connected(run));
        if (failure === "cancelled" || (failure === "" && shareRunRef.current !== run)) {
          // The room may exist on the server now; this device leaves it and nothing is written.
          abandon(session);
          return;
        }
        if (failure) {
          abandon(session);
          // A cloud that requires a login says what to do, and that the work stays here.
          const text =
            failure === LOGIN_REQUIRED
              ? cloud_requires_login_to_add()
              : `Could not share: ${failure}`;
          setShare({ kind: "failed", text });
          return;
        }
        // The open document takes its record first, so any Save from now on writes it.
        adoptOpenDocument(getSession(), builder, ws.openPathNow());
        await commitShare(prepared);
        // The folder's marker names the new id from now on.
        editorOpens(toHex(prepared.id));
      } finally {
        builder.free();
      }
      lastMarkerRef.current = 0;
      setShare({ kind: "idle" });
      void ws.rescan();
    } finally {
      sharingRef.current = false;
    }
  }, [connected, getSession]);

  const shareWorkspace = useCallback(() => {
    shareRunRef.current += 1;
    setShare({ kind: "idle" });
    setNotAdded([]);
    void runShareRef.current(shareRunRef.current);
  }, []);

  /** Cancels a Share that runs: back to idle at once; the run stops at its next step and leaves a
   * room it made (customer feedback on PR #281). */
  const cancelShare = useCallback(() => {
    shareRunRef.current += 1;
    setShare({ kind: "idle" });
  }, []);

  // A Share that made no progress for `STALL_MS` fails with its reason and can be tried again.
  const shareKey = share.kind === "uploading" ? `uploading:${share.done}` : share.kind;
  useEffect(() => {
    if (share.kind !== "uploading" && share.kind !== "waiting") {
      return undefined;
    }
    const timer = window.setTimeout(() => {
      shareRunRef.current += 1;
      setShare({ kind: "failed", text: devices_text("share-stalled") });
    }, STALL_MS);
    return () => window.clearTimeout(timer);
  }, [share.kind, shareKey]);

  const chooseJoinFolder = useCallback(() => {
    void invoke<{ kind: string; path?: string; code?: string }>("pick_join_folder")
      .then((answer) => {
        if (answer.kind === "picked") {
          setJoinFolder({ path: answer.path ?? "", refusal: "" });
        } else if (answer.kind === "refused") {
          setJoinFolder({ path: "", refusal: join_folder_refusal_text(answer.code ?? "") });
        }
      })
      .catch(() => setJoinFolder({ path: "", refusal: join_folder_refusal_text("not-writable") }));
  }, []);

  /** Joins a workspace (criterion 27): the open workspace and document close after the check;
   * the chosen folder becomes the workspace once the first file arrives. */
  const startJoin = useCallback(
    async (link: string, folder: string) => {
      const { collab } = refs.current;
      const keys = await collab.deviceKeys("", () => void startJoinRef.current(link, folder));
      const session = getSession();
      if (!keys || !session) {
        return;
      }
      joiningRef.current = invite_link_workspace(link);
      // A joiner without a server address takes the link's, so the tab shows where it syncs.
      if (collab.server === "") {
        collab.setServer(invite_link_server(link));
      }
      joinedIndexRef.current = new Map();
      const refusal = session.join_workspace(
        link,
        collab.name,
        folderName(folder),
        fromHex(keys.identity),
        random(32),
        random(32),
        Date.now(),
      );
      if (refusal) {
        joiningRef.current = null;
        setJoinFolder((current) => ({ ...current, refusal }));
      }
      collab.drive(session);
    },
    [getSession],
  );
  useEffect(() => {
    resumeRef.current = resume;
    runShareRef.current = runShare;
    startJoinRef.current = startJoin;
  });

  /** Joins on the session that is open: an open workspace closes (its link ends), the open
   * document stays, so the Share tab stays (`specs/0105` criterion 20). */
  const joinWorkspace = useCallback(
    (link: string) => {
      const folder = joinFolder.path;
      if (folder === "") {
        return;
      }
      void (async () => {
        const ws = refs.current.workspace;
        if (ws.open) {
          await ws.closeNow();
        }
        await startJoinRef.current(link, folder);
      })();
    },
    [joinFolder.path],
  );

  const sharedOpen = opened !== "" && sharedName === opened;
  return {
    share,
    notAdded,
    shareWorkspace,
    cancelShare,
    joinFolder,
    chooseJoinFolder,
    joinWorkspace,
    sharedOpen,
  };
}
