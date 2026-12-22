// The founding of this browser's own device group (`specs/yccg-cloud/ux-notes.md` 17.7): the new
// group with new keys, its first connection and its stored keys and files. The rules are
// `lib/founding.ts`; `useDevices` hands over the group it holds and how it is written.

import { type MutableRefObject, useCallback, useEffect, useRef } from "react";

import { mintPeerId } from "@/lib/editorSession";
import { type FoundResult, foundReason, foundResult, foundStep, reuseFounded } from "@/lib/founding";
import type { DeviceTab } from "@/lib/restoreSteps";
import { WasmDeviceGroup, normalize_server_address } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** How often a founding looks at its group (ms). */
const LOOK_MS = 50;

/** The group's server, Synced workspaces folder and where each synced workspace is here. */
export interface GroupRecord {
  server: string;
  syncedFolder: string;
  folders: Record<string, string>;
}

export interface GroupFoundingDeps {
  deviceTab: MutableRefObject<DeviceTab>;
  /** The group this device holds. */
  group: MutableRefObject<WasmDeviceGroup | null>;
  record: MutableRefObject<GroupRecord>;
  /** The Server field's address, and what is known of its reach. */
  server: () => string;
  reach: () => string;
  identity: () => Promise<Uint8Array | null>;
  deviceName: string;
  attachGroup: (group: WasmDeviceGroup | null) => void;
  askPersist: () => void;
  /** Writes the group's keys and files; `false` when a write failed. */
  persist: (group: WasmDeviceGroup) => Promise<boolean>;
}

function random(length: number): Uint8Array {
  const bytes = new Uint8Array(length);
  crypto.getRandomValues(bytes);
  return bytes;
}

export function useGroupFounding(deps: GroupFoundingDeps): { foundGroup: () => Promise<FoundResult> } {
  const { deviceTab, group: held, record, identity, deviceName, attachGroup, askPersist, persist } = deps;
  const latest = useRef(deps);
  useEffect(() => {
    latest.current = deps;
  });
  /** The group `foundGroup` made last (Start over); it is the one a retry waits for again. */
  const foundedRef = useRef<WasmDeviceGroup | null>(null);

  /** Founds this browser's new group at Start over (`specs/yccg-cloud` ux-notes 17.7): a new group
   * with new keys, this browser its first device, and waits for its first connection (which carries
   * the session's ticket, so the cloud links the room to the account) and for its keys and files to
   * be stored; a failed write is `failed`/`store` and no `Link` follows. The `Link` is sent after this
   * resolves `started` (`useStartOver`). A group this call made earlier is kept and waited for again
   * (the retry; its unwritten data is written again) unless the cloud refused it. */
  const foundGroup = useCallback(async (): Promise<FoundResult> => {
    if (deviceTab.current !== "mine") {
      return { kind: "has-group" };
    }
    const kept = foundedRef.current;
    const attached = kept !== null && held.current === kept;
    const reuse = reuseFounded({ kept: kept !== null, attached, refused: kept !== null && attached && (kept.access_kind() !== "" || kept.deleted()) });
    if (!reuse) {
      if (attached) {
        // The cloud refused that group's genesis: it made no room. Let it go and found anew.
        attachGroup(null);
      }
      foundedRef.current = null;
      const id = await identity();
      const present = held.current;
      if (present && !present.removed()) {
        return { kind: "has-group" };
      }
      const address = normalize_server_address(latest.current.server());
      if (!id) {
        // The browser's own key store is out: its failure, not the cloud's.
        return { kind: "failed", reason: "keys" };
      }
      const made = WasmDeviceGroup.create(address, random(16), deviceName, id, random(32), random(32), mintPeerId(), Date.now());
      if (!made) {
        return { kind: "failed", reason: "store" };
      }
      record.current = { server: address, syncedFolder: "browser", folders: {} };
      askPersist();
      foundedRef.current = made;
      attachGroup(made);
    }
    const group = held.current;
    if (!group) {
      return { kind: "failed", reason: "store" };
    }
    const began = Date.now();
    for (;;) {
      const refused = group.access_kind() !== "" || group.deleted();
      const step = foundStep({ online: group.is_online(), refused, elapsedMs: Date.now() - began });
      if (step === "online") {
        break;
      }
      if (step === "fail") {
        return { kind: "failed", reason: foundReason({ refused, reach: latest.current.reach() }) };
      }
      await new Promise((resolve) => window.setTimeout(resolve, LOOK_MS));
      if (held.current !== group) {
        return { kind: "failed", reason: "store" };
      }
    }
    return foundResult(await persist(group));
  }, [askPersist, attachGroup, deviceName, deviceTab, held, identity, persist, record]);

  return { foundGroup };
}
