// "Delete from server" of the open shared workspace (`specs/yccg-cloud` ux-notes 7.4 and 7.5):
// the control's state, the 30 s answer, and the hand-over to a local workspace once the server
// deleted the room. The rules are `lib/serverDelete.ts`; every word comes from the share view.

import { useCallback, useEffect, useRef, useState } from "react";

import type { CollaborationApi } from "@/hooks/useCollaboration";
import {
  DELETE_ANSWER_MS,
  type DeleteState,
  IDLE,
  answered,
  askedHere,
  cancel,
  openConfirm,
  sent,
  timedOut,
  wentLocal,
} from "@/lib/serverDelete";
import { invoke } from "@/platform/host";
import { cloud_delete_timeout } from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface ServerDeleteApi {
  state: DeleteState;
  /** The button was pressed: the confirm opens. */
  open: () => void;
  /** Cancel or Escape. */
  cancel: () => void;
  /** Delete (after the guard) or Try again. */
  request: () => void;
  /** OK on the deleted alert of a device that did not ask. */
  ok: () => void;
  /** Counts up each time a deleted workspace went local here: the block puts the focus on Invite
   * person (ux-notes 7.4 Done). */
  wentLocal: number;
}

/** `stopSyncing` writes the workspace off in the devices list (a synced workspace). */
export function useServerDelete(
  collab: CollaborationApi,
  name: string,
  stopSyncing: ((id: string, name: string) => void) | undefined,
): ServerDeleteApi {
  const { view } = collab;
  const [state, setState] = useState<DeleteState>(IDLE);
  const [pressedOk, setPressedOk] = useState(false);
  const [local, setLocal] = useState(0);
  const finished = useRef(false);
  const phase = useRef(state.phase);
  phase.current = state.phase;
  const deleted = view.deleted ?? null;
  const failure = view.workspace?.delete?.failed ?? "";
  const workspaceId = view.workspace?.id ?? "";
  const refs = useRef({ collab, stopSyncing, name, workspaceId });
  useEffect(() => {
    refs.current = { collab, stopSyncing, name, workspaceId };
  });

  useEffect(() => {
    if (state.phase !== "deleting") {
      return undefined;
    }
    const timer = window.setInterval(
      () => setState((now) => timedOut(now, Date.now(), cloud_delete_timeout(refs.current.name))),
      Math.min(1000, DELETE_ANSWER_MS),
    );
    return () => window.clearInterval(timer);
  }, [state.phase]);

  useEffect(() => {
    setState((now) => answered(now, failure));
  }, [failure]);

  // The deleted workspace is local from now on: its link goes, its marker's share files go, the
  // devices list stops syncing it. Nothing of its files is touched.
  useEffect(() => {
    if (deleted === null) {
      finished.current = false;
      return;
    }
    if (!wentLocal(deleted && { requested: askedHere(deleted, phase.current) }, pressedOk, finished.current)) {
      return;
    }
    finished.current = true;
    const { collab: api, stopSyncing: stop, name: shown, workspaceId: id } = refs.current;
    if (id !== "") {
      stop?.(id, shown);
    }
    api.endDeleted();
    void invoke("clear_workspace_marker_share").catch(() => undefined);
    setState(IDLE);
    setPressedOk(false);
    setLocal((n) => n + 1);
  }, [deleted, pressedOk, state.phase]);

  const request = useCallback(() => {
    const refusal = refs.current.collab.deleteFromServer();
    setState((now) => sent(now, refusal, Date.now()));
  }, []);

  return {
    state,
    open: () => setState(openConfirm),
    cancel: () => setState(cancel),
    request,
    ok: () => setPressedOk(true),
    wentLocal: local,
  };
}
