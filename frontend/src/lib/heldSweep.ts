// What a browser finishes at its next start (`specs/yccg-cloud` c1, `ux-notes.md` 18.10 answer A4,
// architect review R1 and R4): a room whose deletion a New workspace's Cancel could not confirm is
// deleted, and a workspace it made whose devices-list entry was never written (the tab closed
// between step 4 and step 5) gets its devices and its entry. The rules are `heldSweepRules.ts`;
// `HeldSweep` runs them once the group is online.

import { type BackgroundHost, type BackgroundWorkspace, backgroundWorkspaces, openRoomNow, resumeBackground } from "@/lib/backgroundWorkspace";
import { type HeldWorkspace, deletionStep, unfinished } from "@/lib/heldSweepRules";
import { invoke, removeBrowserRoomKeys } from "@/platform/host";
import { forgetRoomDeletion, roomDeletions } from "@/platform/browserWorkspaces";
import { type WasmDeviceGroup, keyring_is_admin } from "@/wasm-bindings/curvyo_editor_wasm.js";

function fromHex(hex: string): Uint8Array {
  const bytes = new Uint8Array(hex.length / 2);
  for (let i = 0; i < bytes.length; i += 1) {
    bytes[i] = Number.parseInt(hex.slice(2 * i, 2 * i + 2), 16);
  }
  return bytes;
}

/** What one look of the sweep needs of the page. */
export interface SweepContext {
  group: WasmDeviceGroup;
  /** This device's member id (hex). */
  me: string;
  label: string;
  host: BackgroundHost;
  /** The group froze (A5): nobody is added. */
  frozen: boolean;
  /** Workspace `id` is held here now (the group record's folders). */
  adopted: (id: string) => void;
  writeSummary: (id: string, json: string) => void;
}

interface Deleting {
  runner: BackgroundWorkspace;
  started: number;
  sent: boolean;
}

/** The sweep of one page: each kind once per run, each workspace until it is done. */
export class HeldSweep {
  private looked = false;
  private busy = false;
  private readonly deleting = new Map<string, Deleting>();
  private readonly finishing = new Map<string, { runner: BackgroundWorkspace; name: string }>();

  /** One look, from the page's slow timer while the group is online (browser only). */
  step(ctx: SweepContext, now: number): void {
    for (const [id, run] of this.deleting) {
      this.deleteStep(id, run, now);
    }
    for (const [id, run] of this.finishing) {
      this.finishStep(ctx, id, run.runner, run.name);
    }
    if (this.looked || this.busy || ctx.me === "") {
      return;
    }
    this.busy = true;
    void this.start(ctx, now).finally(() => {
      this.busy = false;
    });
  }

  private async start(ctx: SweepContext, now: number): Promise<void> {
    // The sweep runs in the browser only: its records are the browser store's, not host commands.
    const pending: HeldWorkspace[] | null = await roomDeletions().catch(() => null);
    const held = await invoke<{ name: string; path: string }[]>("recent_workspaces").catch(() => null);
    if (!pending || !held) {
      return;
    }
    this.looked = true;
    for (const room of pending) {
      const marker = await invoke<unknown>("workspace_marker_share", { workspace: room.id }).catch(() => null);
      if (!marker) {
        // Nothing to resume the room from: the record and the key are of no use any more.
        await forgetDeletion(room.id);
        continue;
      }
      const runner = await resumeBackground(room.id, room.name, ctx.label, ctx.host);
      if (runner) {
        runner.held = true;
        this.deleting.set(room.id, { runner, started: now, sent: false });
      }
    }
    if (ctx.frozen) {
      return;
    }
    const listed = new Set(listedIds(ctx.group));
    const busy = new Set([...backgroundWorkspaces().keys(), openRoomNow(), ...pending.map((p) => p.id)]);
    const admins = new Map<string, boolean>();
    for (const w of held) {
      const summary = await invoke<{ shared: boolean; keyring: string } | null>("workspace_summary", { path: w.path }).catch(() => null);
      admins.set(w.path, summary !== null && summary.shared && keyring_is_admin(fromHex(summary.keyring), ctx.me));
    }
    const rows = held.map((w) => ({ id: w.path, name: w.name }));
    for (const w of unfinished(rows, listed, busy, (id) => admins.get(id) ?? false)) {
      const runner = await resumeBackground(w.id, w.name, ctx.label, ctx.host);
      if (runner) {
        this.finishing.set(w.id, { runner, name: w.name });
      }
    }
  }

  private deleteStep(id: string, run: Deleting, now: number): void {
    const { state, ended } = run.runner.connection;
    const step = deletionStep({ state, ended, sent: run.sent, elapsed: now - run.started });
    if (step === "send") {
      run.sent = run.runner.session.delete_from_server() === "";
      run.runner.drive();
    } else if (step === "done" || step === "later") {
      this.deleting.delete(id);
      void run.runner.stop().then(() => (step === "done" ? forgetDeletion(id) : undefined));
    }
  }

  /** Step 5 of A4 for a held workspace the list lacks: its devices, then the list entry. */
  private finishStep(ctx: SweepContext, id: string, runner: BackgroundWorkspace, name: string): void {
    if (!runner.live) {
      this.finishing.delete(id);
      return;
    }
    if (runner.state !== "connected" || !runner.session.sync_online() || !ctx.group.is_online()) {
      return;
    }
    this.finishing.delete(id);
    const answer = runner.session.reconcile_workspace(ctx.group, true);
    runner.drive();
    if (answer === "" || (JSON.parse(answer) as { needs_admin?: boolean }).needs_admin) {
      return;
    }
    ctx.adopted(id);
    ctx.group.switch_workspace(id, name, true);
    ctx.writeSummary(id, runner.session.workspace_summary_json());
  }
}

/** The ids the devices list names, switched on or off, left or not. */
function listedIds(group: WasmDeviceGroup): string[] {
  try {
    return (JSON.parse(group.view_json(0, "[]")) as { workspaces: { id: string }[] }).workspaces.map((w) => w.id);
  } catch {
    return [];
  }
}

async function forgetDeletion(id: string): Promise<void> {
  await forgetRoomDeletion(id).catch(() => undefined);
  await removeBrowserRoomKeys(id).catch(() => undefined);
}
