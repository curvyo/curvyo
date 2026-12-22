// The founding of this browser's own device group (`specs/yccg-cloud/ux-notes.md` 17.7, 19.3, 19.6):
// the new group with new keys, its first connection, its stored keys and files, and the group let
// go again when it lost the race. The rules are `lib/founding.ts` and `lib/dropFounded.ts`;
// `useDevices` hands over the group it holds and how it is written.

import { type MutableRefObject, useCallback, useEffect, useRef, useState } from "react";

import { type Dropped, dropFounded as runDrop } from "@/lib/dropFounded";
import { mintPeerId } from "@/lib/editorSession";
import type { FoundingAct } from "@/lib/freshActs";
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
  /** Forgets the group record and the room's keys in this browser, after the writes in flight. */
  forget: (room: string) => Promise<void>;
  /** A group that is drawn nowhere and saved by nobody but the founding: Start in this browser made
   * it and its keys are not stored yet, or it lost the race and is being dropped. */
  hidden: MutableRefObject<WasmDeviceGroup | null>;
}

export interface GroupFoundingApi {
  foundGroup: (act: FoundingAct) => Promise<FoundResult>;
  dropFounded: (word: string) => Promise<Dropped>;
  /** Restore or Join takes over, or another person is signed in: a hidden group is let go. */
  letGoHidden: () => void;
  /** A group is hidden now: the page shows this browser in no group. */
  hiding: boolean;
}

function random(length: number): Uint8Array {
  const bytes = new Uint8Array(length);
  crypto.getRandomValues(bytes);
  return bytes;
}

export function useGroupFounding(deps: GroupFoundingDeps): GroupFoundingApi {
  const { deviceTab, group: held, record, hidden, identity, deviceName, attachGroup, askPersist, persist, forget } = deps;
  const latest = useRef(deps);
  useEffect(() => {
    latest.current = deps;
  });
  /** The group `foundGroup` made last; it is the one a retry waits for again. */
  const foundedRef = useRef<WasmDeviceGroup | null>(null);
  const [hiding, setHiding] = useState(false);
  const hide = useCallback(
    (group: WasmDeviceGroup | null) => {
      hidden.current = group;
      setHiding(group !== null);
    },
    [hidden],
  );
  /** Takes the group off the page; nothing is sent or saved for it afterwards. */
  const letGo = useCallback(() => {
    foundedRef.current = null;
    record.current = { server: "", syncedFolder: "", folders: {} };
    attachGroup(null);
    hide(null);
  }, [attachGroup, hide, record]);

  /** Founds this browser's new group (`specs/yccg-cloud` ux-notes 17.7, 19.3): a new group
   * with new keys, this browser its first device, and waits for its first connection (which carries
   * the session's ticket, so the cloud links the room to the account) and for its keys and files to
   * be stored; a failed write is `failed`/`keys` and no `Link` follows. The `Link` is sent after this
   * resolves `started` (`useStartOver`). A group this call made earlier is kept and waited for again
   * (the retry; its unwritten data is written again) unless the cloud refused it. For Start in this
   * browser the group stays hidden until its keys are stored, so a cut or a failure leaves nothing. */
  const foundGroup = useCallback(async (act: FoundingAct): Promise<FoundResult> => {
    if (deviceTab.current !== "mine") {
      return { kind: "has-group" };
    }
    const kept = foundedRef.current;
    const attached = kept !== null && held.current === kept;
    const reuse = reuseFounded({ kept: kept !== null, attached, refused: kept !== null && attached && (kept.access_kind() !== "" || kept.deleted()) });
    if (!reuse) {
      if (attached) {
        // The cloud refused that group's genesis: it made no room. Let it go and found anew.
        hide(null);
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
      if (act === "found") {
        hide(made);
      }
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
    const result = foundResult(await persist(group));
    if (held.current !== group) {
      // Let go while it was stored: nothing is linked.
      return { kind: "failed", reason: "store" };
    }
    if (result.kind === "started") {
      hide(null);
    }
    return result;
  }, [askPersist, attachGroup, deviceName, deviceTab, held, hide, identity, persist, record]);

  /** The loser of the founding race deletes the empty room it just made and keeps no group
   * (criterion 133 e). Refused, with nothing touched, for any other group (`mayDrop`). */
  const dropFounded = useCallback(
    async (word: string): Promise<Dropped> => {
      const group = held.current;
      if (!group) {
        return { kind: "refused" };
      }
      const room = group.room();
      const here = () => held.current === group;
      const dropped = await runDrop({
        facts: () => ({ word, foundedHere: foundedRef.current === group, alone: group.other_key_holder() === "no" }),
        askDelete: () => {
          hide(group);
          return group.delete_from_server();
        },
        deleted: () => !here() || group.deleted(),
        letGo: () => {
          if (here()) {
            letGo();
          }
        },
        forget: () => forget(room),
        now: Date.now,
        sleep: (ms) => new Promise((resolve) => window.setTimeout(resolve, ms)),
      });
      return dropped;
    },
    [forget, held, hide, letGo],
  );

  const letGoHidden = useCallback(() => {
    const group = hidden.current;
    if (group === null || group !== held.current || group !== foundedRef.current) {
      return;
    }
    const room = group.room();
    letGo();
    void forget(room);
  }, [forget, held, hidden, letGo]);

  return { foundGroup, dropFounded, letGoHidden, hiding };
}
