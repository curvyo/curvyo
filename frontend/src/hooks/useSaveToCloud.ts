// Save to cloud... (`specs/yccg-cloud` c1 criterion 60, `ux-notes.md` 18.6): copies the open
// project into a workspace the maker picks, as a new document of its own with a new document id;
// the file on disk is not touched. The effects of one save are the wasm calls of the workspace's
// session and the host's commands; the rules (names, preselection, greying) are `lib/cloudList.ts`.

import { useCallback, useEffect, useRef, useState } from "react";

import type { EditorSession } from "@/hooks/useEditorSession";
import type { ProjectApi } from "@/hooks/useProject";
import type { WorkspaceApi } from "@/hooks/useWorkspace";
import { backgroundWorkspaces, openRoomNow, resumeBackground } from "@/lib/backgroundWorkspace";
import { firstFree, focusAfterOpen, nameProblem } from "@/lib/cloudList";
import type { CloudGroupApi } from "@/lib/devicesApi";
import { toHex } from "@/lib/workspaceShare";
import { invoke, isTauri } from "@/platform/host";
import {
  type WasmSession,
  cloud_list_document_exists,
  cloud_list_name_refusal,
  cloud_list_name_taken,
  cloud_list_not_saved,
  cloud_list_text,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

function random(length: number): Uint8Array {
  const bytes = new Uint8Array(length);
  crypto.getRandomValues(bytes);
  return bytes;
}

export interface SaveToCloudApi {
  /** The cloud whose form is open, `null` when none. */
  server: string | null;
  name: string;
  setName: (text: string) => void;
  pick: string | null;
  setPick: (id: string) => void;
  refusal: string;
  alert: string;
  busy: boolean;
  open: (server: string, projectName: string, preselect: string | null) => void;
  cancel: () => void;
  save: (workspaceName: (id: string) => string, keyboard: boolean) => void;
}

export interface SaveToCloudDeps {
  cloud: CloudGroupApi;
  editor: Pick<EditorSession, "packProject" | "getSession">;
  project: ProjectApi;
  workspace: WorkspaceApi;
  label: () => string;
  returnFocus: () => void;
  /** The keyboard goes to the tree row of the open document. */
  focusOpenRow: () => void;
}

/** Sends the stored `file` as document `hex`'s stream; the refusal's sentence, or "". */
function adopt(session: WasmSession, hex: string, file: Uint8Array): string {
  try {
    session.workspace_adopt_document(hex, file);
    return "";
  } catch (error) {
    return error instanceof Error ? error.message : String(error);
  }
}

/** The session that holds `workspace`'s list: the editor's when it is the open workspace, else the
 * background runner's (started from its marker when none runs). */
async function sessionOf(deps: SaveToCloudDeps, id: string, name: string): Promise<WasmSession | null> {
  // The editor's session only when the link it carries is this workspace's (c1 UX pass 4, N18 (d):
  // the document went into the workspace that was open, not the one picked).
  const editor = deps.editor.getSession();
  if (openRoomNow() === id && editor?.workspace_id_hex() === id) {
    return editor;
  }
  const running = backgroundWorkspaces().get(id);
  if (running) {
    return running.session;
  }
  const host = { keys: (room: string) => deps.cloud.keys(room), notice: () => undefined, ended: () => undefined };
  return (await resumeBackground(id, name, deps.label(), host))?.session ?? null;
}

/** How storing one document into a workspace ended: its path, a refusal of the name (nothing
 * written), or the alert of a store that failed. */
type StoreOutcome = { path: readonly string[] } | { refusal: string } | { alert: string };

/** Stores the open project as the new document `name` at the root of workspace `workspaceId`
 * (named `target`): the file first, then the list node and the document's stream (R6). */
async function storeDocument(dep: SaveToCloudDeps, workspaceId: string, target: string, name: string): Promise<StoreOutcome> {
  const fileName = `${name.trim()}.curvyo`;
  const taken = JSON.stringify(await rootNames(workspaceId));
  const problem = nameProblem(cloud_list_name_refusal(name), cloud_list_name_taken(name.trim(), taken), cloud_list_document_exists(target));
  if (problem !== "") {
    return { refusal: problem };
  }
  const session = await sessionOf(dep, workspaceId, target);
  if (!session) {
    return { alert: cloud_list_not_saved(target, "unavailable") };
  }
  const document = random(16);
  const hex = toHex(document);
  // The file first, with nothing sent (R6): a refusal of the store leaves the room and the list
  // as they were, so "not saved" is all there is to say.
  let file: Uint8Array;
  try {
    file = session.workspace_mark_document(hex, dep.editor.packProject());
  } catch (error) {
    return { alert: cloud_list_not_saved(target, error instanceof Error ? error.message : String(error)) };
  }
  const path = [fileName];
  const stored = await invoke("apply_workspace_op", { op: { kind: "create-document", path }, workspace: workspaceId }, file).then(
    () => "",
    (error: unknown) => (error instanceof Error && error.message !== "full" ? error.message : typeof error === "string" ? error : "full"),
  );
  if (stored !== "") {
    return { alert: cloud_list_not_saved(target, stored === "full" ? "" : stored) };
  }
  // Then the list node and the document's stream; a list that refuses the name takes the stored
  // file back out, so nothing stays of the attempt.
  const failed = session.workspace_list_edit(JSON.stringify({ kind: "create-document", path, document: hex }), Date.now(), random(16));
  const adopted = failed === "" ? adopt(session, hex, file) : failed;
  if (failed === "" && adopted !== "") {
    // The node went out without its stream: it is deleted again (it shows under Deleted).
    session.workspace_list_edit(JSON.stringify({ kind: "delete", path }), Date.now(), random(16));
  }
  if (adopted !== "") {
    await invoke("apply_workspace_op", { op: { kind: "trash", path }, workspace: workspaceId }).catch(() => undefined);
    return { alert: cloud_list_not_saved(target, adopted) };
  }
  session.workspace_record_document(hex, file, Date.now());
  backgroundWorkspaces().get(workspaceId)?.drive();
  dep.cloud.writeSummary(workspaceId, session.workspace_summary_json());
  // No wait for the room's answer: the file says nothing is acknowledged until the room's `Ack`,
  // and the link with its pushes moves to the session that opens the workspace
  // (`specs/yccg-cloud/adrs.md` note 2026-12-17 "c1: stored means acknowledged").
  return { path };
}

/** Save of the project no file holds into the open workspace `id` (N19): stored as a new
 * document with the first free name, then opened there by the switch; the alert of a failure
 * shows in the workspace's action slot. */
async function saveUntitledInto(dep: SaveToCloudDeps, id: string, workspaceName: string): Promise<"saved" | "cancelled" | "failed"> {
  const info = dep.project.info;
  const wanted = (info.suggestedName ?? info.fileName ?? "").replace(/\.curvyo$/i, "").trim() || cloud_list_text("untitled");
  const name = firstFree(wanted, await rootNames(id));
  const outcome = await dep.workspace.switcher.cloudSave(id, async () => {
    const stored = await storeDocument(dep, id, workspaceName, name);
    if ("path" in stored) {
      return stored.path;
    }
    dep.workspace.showAlert("refusal" in stored ? stored.refusal : stored.alert);
    return null;
  });
  return outcome === true ? "saved" : outcome === "refused" ? "cancelled" : "failed";
}

/** The names (without extension) of the documents at the root of workspace `id`. */
async function rootNames(id: string): Promise<string[]> {
  const scan = await invoke<{ path: string[]; kind: string }[]>("scan_open_workspace", { workspace: id }).catch(() => []);
  return scan.filter((e) => e.kind === "document" && e.path.length === 1).map((e) => (e.path[0] ?? "").replace(/\.curvyo$/i, ""));
}

export function useSaveToCloud(deps: SaveToCloudDeps): SaveToCloudApi {
  const depsRef = useRef(deps);
  useEffect(() => {
    depsRef.current = deps;
  });
  const [server, setServer] = useState<string | null>(null);
  const [name, setNameState] = useState("");
  const [pick, setPick] = useState<string | null>(null);
  const [refusal, setRefusal] = useState("");
  const [alert, setAlert] = useState("");
  const [busy, setBusy] = useState(false);

  const cancel = useCallback(() => {
    setServer(null);
    setRefusal("");
    setAlert("");
  }, []);

  const save = useCallback(
    (workspaceName: (id: string) => string, keyboard: boolean) => {
      const dep = depsRef.current;
      if (busy || pick === null) {
        return;
      }
      const target = workspaceName(pick);
      const workspaceId = pick;
      setBusy(true);
      setAlert("");
      /** Stores the document into the picked workspace: its path, `null` when it was not stored
       * (the form says why). */
      const store = async (): Promise<readonly string[] | null> => {
        const outcome = await storeDocument(dep, workspaceId, target, name);
        if ("refusal" in outcome) {
          setRefusal(outcome.refusal);
          return null;
        }
        setRefusal("");
        if ("alert" in outcome) {
          setAlert(outcome.alert);
          return null;
        }
        cancel();
        return outcome.path;
      };
      // One switch (`lib/workspaceSwitch.ts`): the project becomes the cloud document, so no
      // question; the picked workspace opens with the new document open and selected.
      void dep.workspace.switcher
        .cloudSave(workspaceId, store)
        .then((opened) => {
          if (opened === "refused") {
            setAlert(cloud_list_not_saved(target, "switching"));
          } else if (opened === true) {
            if (focusAfterOpen(keyboard) === "tree-row") {
              dep.focusOpenRow();
            } else {
              dep.returnFocus();
            }
          }
        })
        .finally(() => setBusy(false));
    },
    [busy, cancel, name, pick],
  );

  // Save of a project no file holds while a cloud workspace is open stores it there as a new
  // document (c1 UX pass 5, N19), named like the project or "Untitled", the first free name.
  const { routeSave } = deps.project;
  useEffect(() => {
    if (isTauri) {
      return undefined;
    }
    routeSave(() => {
      const dep = depsRef.current;
      const ws = dep.workspace;
      if (!ws.open || ws.openPath !== null || ws.openId === "") {
        return null;
      }
      return saveUntitledInto(dep, ws.openId, ws.name);
    });
    return () => routeSave(null);
  }, [routeSave]);

  return {
    server,
    name,
    setName: (text) => {
      setNameState(text);
      setRefusal("");
    },
    pick,
    setPick,
    refusal,
    alert,
    busy,
    open: (target, projectName, preselect) => {
      setServer(target);
      setNameState(projectName);
      setPick(preselect);
      setRefusal("");
      setAlert("");
    },
    cancel,
    save,
  };
}

/** The label of the Save button while it runs. */
export const SAVING_KEY = "saving";
export function savingText(): string {
  return cloud_list_text(SAVING_KEY);
}
