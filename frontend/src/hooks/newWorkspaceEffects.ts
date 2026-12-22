// The effects of one New workspace attempt in the browser (`specs/yccg-cloud` c1, `ux-notes.md`
// 18.10 answer A4): each step of `lib/newWorkspaceFlow.ts` as the wasm calls and host commands
// that carry it out. The order and the rules are the flow's; this file only carries bytes.

import { adoptBackground, type BackgroundWorkspace } from "@/lib/backgroundWorkspace";
import { mintPeerId, wasmReady } from "@/lib/editorSession";
import { type MakeDeps, type Verdict, deleteRoomOf } from "@/lib/newWorkspaceFlow";
import { toHex } from "@/lib/workspaceShare";
import type { CloudGroupApi } from "@/lib/devicesApi";
import { invoke, isTauri, removeBrowserRoomKeys } from "@/platform/host";
import { forgetWorkspace } from "@/platform/browserWorkspaces";
import { WasmSession, WasmWorkspaceShare, cloud_list_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

export const DOCUMENT_FILE = "Untitled.curvyo";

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

const stored = (call: Promise<unknown>) =>
  call.then(
    () => true,
    () => false,
  );

/** What the effects read of the page: the group and the attempt's name. */
export interface EffectsHost {
  cloud: () => CloudGroupApi;
  name: () => string;
  /** The attempt's background runner, shared with the form for Done. */
  runner: { current: BackgroundWorkspace | null };
}

/** Steps 1 and 2: the empty document and the share built in memory, the session started; the
 * builder keeps the document's file for step 4. */
async function startShare(
  host: EffectsHost,
  workspace: Uint8Array,
  document: Uint8Array,
  label: string,
): Promise<{ session: WasmSession; builder: WasmWorkspaceShare }> {
  await wasmReady();
  const empty = new WasmSession(mintPeerId());
  const bytes = empty.pack();
  empty.free();
  const builder = new WasmWorkspaceShare(workspace, mintPeerId(), Date.now(), random(16));
  try {
    if (builder.add_new_document(JSON.stringify([DOCUMENT_FILE]), bytes, document) !== "") {
      throw new Error("empty document refused");
    }
    builder.prepare(random(16));
    const keys = await host.cloud().keys("");
    if (!keys) {
      throw new Error("no device keys");
    }
    const session = new WasmSession(mintPeerId());
    const error = session.share_workspace(
      host.cloud().server,
      host.cloud().label(),
      label,
      builder,
      fromHex(keys.identity),
      random(32),
      random(32),
      Date.now(),
    );
    if (error !== "") {
      session.free();
      throw new Error(error);
    }
    return { session, builder };
  } catch (error) {
    builder.free();
    throw error;
  }
}

/** The effects of one attempt (every step is one wasm or host call). */
export function newWorkspaceEffects(host: EffectsHost): MakeDeps {
  let session: WasmSession | null = null;
  let builder: WasmWorkspaceShare | null = null;
  let workspaceId = "";
  let documentId = "";
  /** The key update, kept until it is written (a refused write keeps it for the retry). */
  let keyUpdate = "";
  const clock = {
    sleep: (ms: number) => new Promise<void>((resolve) => window.setTimeout(resolve, ms)),
    now: () => Date.now(),
  };
  const runnerNow = () => host.runner.current;
  return {
    random,
    hex: toHex,
    ...clock,
    start: async (workspace, document, label) => {
      workspaceId = toHex(workspace);
      documentId = toHex(document);
      ({ session, builder } = await startShare(host, workspace, document, label));
    },
    storeKey: async () => {
      if (keyUpdate === "") {
        keyUpdate = session?.take_key_update() ?? "";
      }
      if (keyUpdate === "") {
        return false;
      }
      const { room, keys } = JSON.parse(keyUpdate) as { room: string; keys: [number, string][] };
      return stored(invoke("write_document_keys", { room, keys }));
    },
    connect: async () => {
      if (session) {
        host.runner.current = adoptBackground(workspaceId, host.name(), session, {
          keys: (room) => host.cloud().keys(room),
          notice: () => undefined,
          ended: () => undefined,
        });
      }
    },
    verdict: () => (runnerNow()?.session.workspace_make_verdict() ?? "waiting") as Verdict,
    retry: () => runnerNow()?.session.workspace_retry_make(Date.now()),
    admitted: () => runnerNow()?.session.workspace_room_admitted() ?? false,
    commit: async () => {
      const runner = runnerNow();
      const bytes = builder?.file_bytes(0);
      if (!runner || !bytes || bytes.length === 0) {
        return false;
      }
      if (!(await stored(invoke("create_synced_workspace", { id: workspaceId, synced: "browser", name: host.name() })))) {
        return false;
      }
      const written = await invoke("apply_workspace_op", { op: { kind: "create-document", path: [DOCUMENT_FILE] }, workspace: workspaceId }, bytes).then(
        () => true,
        (error: unknown) => error === "exists",
      );
      // The index is part of the stored outcome (S4): a refused one is "storage full" too.
      if (!written || !(await stored(invoke("write_workspace_index", { documents: [{ document: documentId, path: [DOCUMENT_FILE] }], workspace: workspaceId })))) {
        return false;
      }
      runner.held = false;
      builder?.free();
      builder = null;
      return true;
    },
    finish: async () => {
      const runner = runnerNow();
      const cloud = host.cloud();
      const group = cloud.group();
      if (!runner || !group) {
        return;
      }
      cloud.adopted(workspaceId);
      // A5 again at the last step (S5): a group that froze meanwhile adds nobody; the workspace
      // stays this browser's until the next start finishes it (`lib/heldSweep.ts`).
      if (cloud.newWorkspaceBlock(false, true) === cloud_list_text("frozen-reason")) {
        return;
      }
      // The group's devices become members, then the list entry last (ADR 0040 decision 6).
      runner.session.reconcile_workspace(group, true);
      runner.drive();
      group.switch_workspace(workspaceId, host.name(), true);
      cloud.writeSummary(workspaceId, runner.session.workspace_summary_json());
    },
    deleteRoom: async () => {
      const runner = runnerNow();
      if (!runner) {
        return false;
      }
      return deleteRoomOf(
        {
          connected: () => runner.state === "connected",
          reconnect: () => runner.networkBack(),
          requestDelete: () => {
            const refusal = runner.session.delete_from_server();
            runner.drive();
            return refusal === "";
          },
          deleted: () => runner.connection.ended === "deleted",
          failed: () => deleteFailed(runner),
        },
        clock,
      );
    },
    discard: async (keepForDeletion) => {
      const runner = runnerNow();
      host.runner.current = null;
      builder?.free();
      builder = null;
      // Stopping writes the marker, which a deletion at the next start resumes from; a session
      // that never dialled (its key was refused) is freed here.
      if (runner) {
        await runner.stop();
      } else {
        session?.free();
      }
      session = null;
      // New workspace is the browser's only (the desktop makes workspaces from folders): its records
      // and keys are the browser store's, never host commands.
      if (!isTauri) {
        await forgetWorkspace(workspaceId, keepForDeletion, host.name()).catch(() => undefined);
      }
      if (!keepForDeletion) {
        await removeBrowserRoomKeys(workspaceId).catch(() => undefined);
      }
    },
  };
}

/** Whether the relay refused the last `DeleteRoom` of `runner`'s room. */
function deleteFailed(runner: BackgroundWorkspace): boolean {
  try {
    const view = JSON.parse(runner.session.share_view_json()) as { workspace?: { delete?: { failed?: string } } };
    return (view.workspace?.delete?.failed ?? "") !== "";
  } catch {
    return false;
  }
}
