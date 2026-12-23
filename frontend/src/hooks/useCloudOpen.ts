// Opening a cloud document that is not in this browser (`specs/yccg-cloud` criterion 47, ux-notes
// 20.2): a press fetches it on the workspace's link, the row shows the progress and Cancel, the
// switch runs through the tree's own opening once the file is here, and what was opened is marked
// for the store's eviction rule. The rules are `lib/cloudOpen.ts`'s; this carries the session's
// answers and the store's calls.

import { useCallback, useEffect, useRef, useState } from "react";

import type { WorkspaceApi } from "@/hooks/useWorkspace";
import { awayRows } from "@/lib/awayRows";
import { CloudOpening, type OpenTarget, focusAfterArrival, opensOnArrival, parseProgress } from "@/lib/cloudOpen";
import { type WorkspaceRowData, samePath } from "@/lib/workspaceRows";
import { documentAt, dropPartial, evictWithinCap, markOpened } from "@/platform/browserStreams";
import { isTauri } from "@/platform/host";
import { onStorageFull } from "@/platform/workspaceDb";
import {
  type WasmSession,
  cloud_cancel_opening,
  cloud_not_here_reason,
  cloud_not_opened,
  cloud_receiving_part,
  cloud_receiving_status,
  container_unacknowledged,
  workspace_tree_words_json,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

/** 0095's "Receiving...", read on first use (the module loads after this file). */
let receivingWord = "";
function receivingText(): string {
  receivingWord ||= (JSON.parse(workspace_tree_words_json()) as { receiving: string }).receiving;
  return receivingWord;
}

/** How often a running opening is looked at (ms). */
const LOOK_MS = 100;

export interface CloudOpenDeps {
  getSession: () => WasmSession | null;
  workspace: WorkspaceApi;
  /** The open project has changes (the maker drew in the empty project meanwhile). */
  dirty: () => boolean;
  /** The canvas takes the keyboard. */
  focusCanvas: () => void;
}

/** How a row being received draws. */
export interface ReceivingView {
  path: readonly string[];
  /** Line 2, "" while the delay runs. */
  line: string;
  /** The Cancel button's accessible name. */
  cancelLabel: string;
}

export interface CloudOpenApi {
  /** Whether a press on `row` is this hook's (a document that is not here). */
  handles: (row: WorkspaceRowData) => boolean;
  press: (row: WorkspaceRowData, refocus: () => void) => void;
  cancel: () => void;
  receiving: ReceivingView | null;
  /** The hidden status "Receiving Lid...", once. */
  status: string;
  /** The workspace `id` opened with its newest document not here, or with the document at
   * `path` (a Recent press, ux-notes 21.3): that one is received. */
  openNewest: (id: string, path?: readonly string[]) => void;
}

/** Where the keyboard is now, as 20.2's focus rule reads it. */
function focusPlace(): "row" | "canvas" | "body" | "elsewhere" {
  const active = document.activeElement;
  if (!active || active === document.body) {
    return "body";
  }
  if (active.closest('[role="treegrid"]')) {
    return "row";
  }
  return active.tagName === "CANVAS" ? "canvas" : "elsewhere";
}

export function useCloudOpen(deps: CloudOpenDeps): CloudOpenApi {
  const depsRef = useRef(deps);
  useEffect(() => {
    depsRef.current = deps;
  });
  const openingRef = useRef(new CloudOpening());
  const contextRef = useRef({ workspace: "", emptyAtPress: false, refocus: () => undefined as void });
  const fullRef = useRef(false);
  const newestRef = useRef("");
  const targetRef = useRef<readonly string[] | null>(null);
  const [receiving, setReceiving] = useState<ReceivingView | null>(null);
  const [status, setStatus] = useState("");

  const stop = useCallback((target: OpenTarget | null) => {
    if (!target) {
      return;
    }
    depsRef.current.getSession()?.workspace_cancel_document(target.document);
    void dropPartial(contextRef.current.workspace, target.document, target.path);
  }, []);

  const begin = useCallback(
    (target: OpenTarget, refocus: () => void) => {
      const { getSession, workspace } = depsRef.current;
      const session = getSession();
      if (!session) {
        return;
      }
      const answer = session.workspace_fetch_document(target.document, 0);
      if (answer !== "") {
        // Offline (or the link ended): nothing is sent or queued (20.13 A7).
        workspace.showStatus(cloud_not_here_reason(target.name));
        return;
      }
      stop(openingRef.current.press(target, Date.now()));
      contextRef.current = { workspace: workspace.openId, emptyAtPress: workspace.openPath === null, refocus };
      fullRef.current = false;
      setStatus("");
    },
    [stop],
  );

  const handles = useCallback((row: WorkspaceRowData) => {
    if (isTauri || row.kind !== "document") {
      return false;
    }
    const target = openingRef.current.target;
    return row.state === "away" || row.state === "unavailable" || (target !== null && samePath(target.path, row.path));
  }, []);

  const press = useCallback(
    (row: WorkspaceRowData, refocus: () => void) => {
      const { workspace } = depsRef.current;
      if (row.state === "unavailable") {
        workspace.showStatus(cloud_not_here_reason(row.name));
        return;
      }
      const away = awayRows.at(workspace.openId, row.path);
      if (away) {
        begin({ document: away.document, path: [...row.path], name: row.name }, refocus);
      }
    },
    [begin],
  );

  const cancel = useCallback(() => {
    stop(openingRef.current.cancel());
    setReceiving(null);
    setStatus("");
  }, [stop]);

  const openNewest = useCallback((id: string, path?: readonly string[]) => {
    newestRef.current = id;
    targetRef.current = path ?? null;
  }, []);

  // A full store while an opening runs ends it as "storage is full".
  useEffect(() => onStorageFull(() => (fullRef.current = openingRef.current.target !== null)), []);

  // Close workspace or another workspace cancels the opening (criterion 47 d).
  const openId = deps.workspace.openId;
  useEffect(() => {
    if (openingRef.current.target && contextRef.current.workspace !== openId) {
      openingRef.current.cancel();
      setReceiving(null);
    }
  }, [openId]);

  // Every document opened in this browser is marked for the eviction rule (criterion 52 a).
  const openPath = deps.workspace.openPath;
  useEffect(() => {
    if (isTauri || openId === "" || !openPath) {
      return;
    }
    void documentAt(openId, openPath).then((document) => (document !== "" ? markOpened(openId, document, Date.now()) : undefined));
  }, [openId, openPath]);

  useEffect(() => {
    if (isTauri) {
      return undefined;
    }
    const timer = window.setInterval(() => {
      const { getSession, workspace, dirty, focusCanvas } = depsRef.current;
      const opening = openingRef.current;
      const linked = getSession();
      if (
        newestRef.current !== "" &&
        newestRef.current === workspace.openId &&
        awayRows.knows(workspace.openId) &&
        linked?.sync_online()
      ) {
        // The workspace opened with no document: its newest one is received in its row (20.2).
        const target = targetRef.current;
        const newest = target ? awayRows.at(workspace.openId, target) : awayRows.newest(workspace.openId);
        newestRef.current = "";
        targetRef.current = null;
        if (newest && workspace.openPath === null && !opening.target) {
          begin({ document: newest.document, path: newest.path, name: newest.path[newest.path.length - 1].replace(/\.curvyo$/i, "") }, () => undefined);
        }
      }
      const target = opening.target;
      const session = getSession();
      if (!target || !session) {
        return;
      }
      const row = workspace.view.rows.find((r) => samePath(r.path, target.path)) ?? null;
      const outcome = opening.look(Date.now(), {
        progress: parseProgress(session.workspace_fetch_progress(target.document)),
        fileHere: row !== null && (row.state ?? "") === "",
        online: session.sync_online(),
        refused: !session.has_workspace_link() || session.cloud_access_kind() !== "",
        storageFull: fullRef.current,
      });
      if (outcome.kind === "failed") {
        setReceiving(null);
        setStatus("");
        stop(outcome.target);
        workspace.showAlert(cloud_not_opened(outcome.target.name, outcome.why));
        return;
      }
      if (outcome.kind === "complete") {
        setReceiving(null);
        setStatus("");
        const { workspace: id, emptyAtPress, refocus } = contextRef.current;
        void markOpened(id, target.document, Date.now());
        if (row && opensOnArrival({ emptyProjectAtPress: emptyAtPress, drewMeanwhile: emptyAtPress && dirty() })) {
          const place = focusAfterArrival(focusPlace());
          workspace.openRow(row, place === "row" ? refocus : place === "canvas" ? focusCanvas : () => undefined);
        }
        void evictWithinCap({ workspace: id, document: target.document }, container_unacknowledged).catch(() => 0);
        return;
      }
      const view = opening.row(Date.now());
      if (view?.announce) {
        setStatus(cloud_receiving_status(target.name));
      }
      const line = !view?.shown ? "" : view.numbers ? cloud_receiving_part(view.numbers[0], view.numbers[1]) : receivingText();
      setReceiving((before) =>
        before && before.line === line && samePath(before.path, target.path)
          ? before
          : { path: target.path, line, cancelLabel: cloud_cancel_opening(target.name) },
      );
    }, LOOK_MS);
    return () => window.clearInterval(timer);
  }, [begin, stop]);

  return { handles, press, cancel, receiving, status, openNewest };
}
