// My devices in the page (`specs/0096-own-devices-sync`, ADR 0040): the device group's session
// and its socket, one pairing attempt and its socket, the files and keys the host keeps, and the
// open workspace's reconciliation with the group; the synced workspaces that are not open run in
// `useSyncedWorkspaces`. Every rule and word is Rust's; this carries bytes, time, entropy and keys
// across.

import { useCallback, useEffect, useRef, useState } from "react";

import type { CollaborationApi } from "@/hooks/useCollaboration";
import type { EditorSession } from "@/hooks/useEditorSession";
import type { WorkspaceApi } from "@/hooks/useWorkspace";
import { useFontSync } from "@/hooks/useFontSync";
import { useRecoveryCode } from "@/hooks/useRecoveryCode";
import { leaveRoute } from "@/lib/leaveRoute";
import { useRestoreDevices } from "@/hooks/useRestoreDevices";
import { forgetLinks, linkHeldRecords } from "@/lib/backupLinks";
import { type OfferedWorkspace, useSyncedWorkspaces } from "@/hooks/useSyncedWorkspaces";
import type { WorkspaceSyncApi } from "@/hooks/useWorkspaceSync";
import { type DevicesApi, type DevicesView, type LibrarySyncApi, type PairingView, type SyncedFolder, keepLastWord, ownLabelToKeep, plainDevicesView } from "@/lib/devicesApi";
import { stampRefusal } from "@/lib/pairingEnd";
import {
  decodeLibrarySync,
  firstSyncAsked,
  type FirstSyncAnswer,
  type LibrarySyncView,
} from "@/lib/librarySyncView";
import { openRoomNow, setGroupWorkspaces } from "@/lib/backgroundWorkspace";
import { AccessAsk } from "@/lib/accessAsk";
import { flushMaterialWrites } from "@/lib/materialsFile";
import { flushCncToolWrites } from "@/lib/cncToolsFile";
import { flushGeneratorPresetWrites } from "@/lib/generatorPresetsFile";
import { flushPaletteWrites } from "@/lib/palettesFile";
import { flushMachineWrites } from "@/lib/machineProfilesFile";
import { type StallWatch, lookAt, startWatch } from "@/lib/stallWatch";
import { mintPeerId, wasmLoaded, wasmReady } from "@/lib/editorSession";
import { addressTexts, useAddressChange } from "@/hooks/useAddressChange";
import { startGroup } from "@/lib/groupStart";
import { type FoundResult, foundReason, foundResult, foundStep, reuseFounded } from "@/lib/startOver";
import { type DeviceTab, type RestoreJoin, deviceTabOnAnswer, deviceTabRule, quietRefusal, quietSavedView, restoreJoinStep, tabGroupView } from "@/lib/restoreSteps";
import { prepareGroup, relayCredentials, sessionWatch } from "@/lib/relayCredentialState";
import { relaySocketFor } from "@/lib/relaySocket";
import { SyncTransport, type SyncSessionPort } from "@/lib/syncTransport";
import { onStorageFull, workspaceNames } from "@/platform/browserWorkspaces";
import { invoke, isTauri } from "@/platform/host";
import {
  WasmDeviceGroup,
  WasmPairing,
  devices_browser_storage,
  devices_browser_storage_full,
  devices_browser_text,
  devices_text,
  group_deleted_alert,
  membership_word,
  devices_synced_folder_refusal,
  normalize_server_address,
  workspace_not_admitted_text,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

const TICK_MS = 50;
/** How often the files, keys, reconciliation and arrivals are looked at (ms). */
const SLOW_MS = 1000;
const DEVICE_NAME_KEY = "curvyo.device-name";
/** The answer of the libraries' first-sync confirm, per group room (`specs/0116-library-sync`). */
const FIRST_SYNC_KEY = "curvyo.library-first-sync.";
/** How long the switch says "Leaving..." at most before it is usable again (ux-notes 5.4). */
const LEAVING_MS = 30_000;

export type {
  DeviceDetail,
  DeviceRow,
  DevicesApi,
  DevicesView,
  GroupWorkspace,
  PairingView,
  SyncedFolder,
} from "@/lib/devicesApi";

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

function stored(key: string): string {
  try {
    return window.localStorage.getItem(key) ?? "";
  } catch {
    return "";
  }
}

function store(key: string, value: string) {
  try {
    window.localStorage.setItem(key, value);
  } catch {
    // A refused write keeps the value for this run only.
  }
}

interface GroupPayload {
  server: string;
  room: string;
  server_seq: number;
  synced_version: string;
  synced_folder: string;
  folders: Record<string, string>;
  keyring_log: number[];
  list: number[];
  library: number[];
}

/** The browser's mixed-content case (`specs/yccg-cloud/ux-notes.md` 3.1): an `https` page cannot
 * open a loopback `ws://` address. Every other plain address is the transport rule's (R1), and an
 * `http` page opens `ws://localhost` as it is. */
export function needsTls(desktop: boolean, address: string, pageProtocol: string): boolean {
  return !desktop && pageProtocol === "https:" && address.startsWith("ws://");
}

/** The group as this device saved it, resumed with its keys and the list version the room
 * acknowledged: a list change saved but not acknowledged goes out again (c1 UX pass 6, N26). */
function resumeFrom(saved: GroupPayload, keys: { identity: string; keys: [number, string][] }): WasmDeviceGroup | null {
  const group =
    WasmDeviceGroup.resume(
      saved.server,
      saved.room,
      new Uint8Array(saved.keyring_log),
      new Uint8Array(saved.list),
      new Uint8Array(saved.library ?? []),
      saved.server_seq,
      JSON.stringify(keys.keys),
      fromHex(keys.identity),
      random(32),
      random(32),
      mintPeerId(),
      Date.now(),
    ) ?? null;
  group?.set_acknowledged(saved.synced_version ?? "");
  return group;
}

function transport(
  isLive: (session: SyncSessionPort) => boolean,
  beforeOpen: ((session: SyncSessionPort, address: string) => Promise<boolean>) | null = null,
): SyncTransport {
  return new SyncTransport(relaySocketFor, undefined, isLive, beforeOpen, beforeOpen ? sessionWatch : null);
}

export function useDevices(
  editor: EditorSession,
  collab: CollaborationApi,
  workspace: WorkspaceApi,
  workspaceSync: WorkspaceSyncApi,
): DevicesApi {
  const { getSession } = editor;
  const showNotice = editor.showHistoryNotice;
  const showQueued = editor.showQueuedNotice;
  const refs = useRef({ collab, workspace, workspaceSync });
  useEffect(() => {
    refs.current = { collab, workspace, workspaceSync };
  });
  /** The editor's re-read, reached through a ref so the timer's interval is not rebuilt. */
  const syncRef = useRef(editor.sync);
  useEffect(() => {
    syncRef.current = editor.sync;
  });
  const groupRef = useRef<WasmDeviceGroup | null>(null);
  /** The group `foundGroup` made last (Start over); it is the one a retry waits for again. */
  const foundedRef = useRef<WasmDeviceGroup | null>(null);
  const pairingRef = useRef<WasmPairing | null>(null);
  const groupTransport = useRef<SyncTransport | null>(null);
  const pairTransport = useRef<SyncTransport | null>(null);
  // The group's connection carries its ticket and names its own room; a pairing carries neither
  // (pairing needs no login, ADR zway note 2026-12-14).
  groupTransport.current ??= transport((s) => (s as unknown) === groupRef.current, prepareGroup);
  pairTransport.current ??= transport((s) => (s as unknown) === pairingRef.current);
  /** The group's server, Synced workspaces folder and where each synced workspace is here. */
  const recordRef = useRef({ server: "", syncedFolder: "", folders: {} as Record<string, string> });
  /** The paired device the opener adds, until its `AddMember` went out. */
  const addingRef = useRef<Uint8Array | null>(null);
  /** The record's folders changed since the group's files were written. */
  const foldersDirtyRef = useRef(false);
  /** Whether the pairing on screen is this device's code (Add device). */
  const openerRef = useRef(false);
  const pendingSwitchRef = useRef<"" | "on" | "off">("");
  const [view, setView] = useState<DevicesView | null>(null);
  /** A restore attached its group and waits for it (pass 5, M1): the panel does not draw it yet. */
  const [joining, setJoining] = useState(false);
  const viewRef = useRef<DevicesView | null>(null);
  /** The per-user libraries' view (`specs/0116-library-sync`): the rows' toggles and the
   * stream's state, `null` while this device is in no group (the rows grey). */
  const [libraryView, setLibraryView] = useState<LibrarySyncView | null>(null);
  /** The maker's answer to the first-sync confirm, kept per group room. */
  const [libraryAnswer, setLibraryAnswer] = useState<FirstSyncAnswer>("");
  useEffect(() => {
    viewRef.current = view;
    // A workspace the maker left ends as a leave with its record, not as a switch-off.
    const shown = view && !view.removed ? view : null;
    setGroupWorkspaces(
      shown ? shown.workspaces.filter((w) => !w.left) : [],
      shown ? shown.rows.map((row) => row.member).filter((m) => m !== "") : [],
    );
  });
  const [pairing, setPairing] = useState<{ view: PairingView; opener: boolean } | null>(null);
  /** The cloud refused the group of the pairing on screen (stored into its view when it ends, S5b). */
  const refusedByCloudRef = useRef(false);
  /** When a refused group was last read again (the own row keeps its state word meanwhile, S6). */
  const recheckRef = useRef<number | null>(null);
  const [deviceName, setDeviceNameState] = useState(() => stored(DEVICE_NAME_KEY));
  /** The name as set last, for a pairing started in the same press (Connect after typing it). */
  const deviceNameRef = useRef(deviceName);
  useEffect(() => {
    deviceNameRef.current = deviceName;
  }, [deviceName]);
  const [syncedFolder, setSyncedFolder] = useState<SyncedFolder>({ path: "", refusal: "" });
  const [switching, setSwitching] = useState<"" | "on" | "off" | "leave">("");
  /** When the person leave's mark went out (0 when none runs): "Leaving..." until it ends. */
  const leavingRef = useRef(0);
  /** Why the last switch failed, or empty (ux-notes 6.2: the alert under the switch, with Try
   * again). */
  const [switchFailure, setSwitchFailure] = useState("");
  /** What the running switch did last and when (`lib/stallWatch`). */
  const switchWatchRef = useRef<StallWatch>(startWatch("", 0));
  const [removedShown, setRemovedShown] = useState(false);
  /** The "your devices were deleted" notice was shown for the group on screen. */
  const deletedNoticeRef = useRef(false);
  const [justPaired, setJustPaired] = useState("");
  const [loaded, setLoaded] = useState<{ label: string; rows: OfferedWorkspace[] }>({ label: "", rows: [] });

  /** The open shared workspace's id (hex), or "". */
  const openWorkspaceId = useCallback((): string => {
    const shown = refs.current.collab.view.workspace;
    return shown && !shown.joining ? shown.id : "";
  }, []);

  /** `stopSyncing`, defined below: the background workspaces call it for a deleted room. */
  const stopSyncingRef = useRef<(id: string, name: string) => void>(() => undefined);
  /** Whether a restore runs or its cut-off line stands, for the notices of the background workspaces. */
  const restoreStateRef = useRef({ running: false, partly: false });
  const synced = useSyncedWorkspaces({
    group: () => groupRef.current,
    record: recordRef,
    recordChanged: () => {
      foldersDirtyRef.current = true;
    },
    label: () => refs.current.collab.name,
    keys: (room) => refs.current.collab.deviceKeys(room, () => undefined),
    notice: (text, alert) => {
      // The relay refuses the rooms a restore has not added this browser to yet: not an alert
      // while the restore runs or its cut-off line says what is missing (b4a UX review 2, m3).
      if (alert && quietRefusal(text, wasmLoaded() ? workspace_not_admitted_text() : "", restoreStateRef.current)) {
        return;
      }
      showNotice(text, alert ? 8000 : 5000, "canvas", alert ? "alert" : "status");
    },
    openId: openWorkspaceId,
    workspaceOpen: () => refs.current.workspace.open,
    openSession: getSession,
    ownMember: () => viewRef.current?.rows.find((row) => row.own)?.member ?? "",
    recentsChanged: () => refs.current.workspace.reloadRecents(),
    tabServer: () => refs.current.collab.server,
    stopSyncing: (id, name) => stopSyncingRef.current(id, name),
    firstSummary: (id, json) => {
      if (json !== "") {
        groupRef.current?.write_missing_summary(id, json, Date.now());
      }
    },
    summary: (id, json) => {
      groupRef.current?.write_summary(id, json, Date.now());
    },
    adopted: (id) => {
      recordRef.current.folders = { ...recordRef.current.folders, [id]: "browser" };
      foldersDirtyRef.current = true;
    },
  });
  const syncedRef = useRef(synced);
  useEffect(() => {
    syncedRef.current = synced;
  });

  // The default device name is the host name (criterion 2).
  useEffect(() => {
    if (deviceName !== "") {
      return;
    }
    void invoke<string>("device_host_name")
      .then((name) => {
        setDeviceNameState(name);
        store(DEVICE_NAME_KEY, name);
      })
      .catch(() => undefined);
  }, [deviceName]);

  const identity = useCallback(async (): Promise<Uint8Array | null> => {
    const keys = await refs.current.collab.deviceKeys("", () => undefined);
    return keys ? fromHex(keys.identity) : null;
  }, []);

  /** It is known whether this browser is in a device group (or in none): Start over's `done` waits. */
  const [groupKnown, setGroupKnown] = useState(false);
  const attachGroup = useCallback((group: WasmDeviceGroup | null) => {
    const old = groupRef.current;
    groupRef.current = group;
    setGroupKnown(true);
    // Room sessions name this group on every connection (Frage n3zg: A).
    relayCredentials.setGroup(group ? group.room() : "", group ? group.server() : "");
    groupTransport.current?.attach(group);
    if (old && old !== group) {
      old.free();
    }
    if (group && !isTauri) {
      // The other devices show this one as a browser (ADR 0040 decision 1).
      group.set_browser();
    }
    if (group) {
      // The confirmed first sync of an earlier run: a new item starts on (criterion 4).
      const answer = stored(FIRST_SYNC_KEY + group.room());
      const known: FirstSyncAnswer = answer === "yes" || answer === "no" ? answer : "";
      setLibraryAnswer(known);
      group.set_library_new_items(known === "yes");
    }
    if (!group) {
      setView(null);
      setLibraryView(null);
      setLibraryAnswer("");
    }
  }, []);

  /** Re-reads the group's library view (the rows of `specs/0116-library-sync`). */
  const readLibrary = useCallback(() => {
    const group = groupRef.current;
    setLibraryView(group ? decodeLibrarySync(group.library_view_json()) : null);
  }, []);

  /** The font rows' sync (`specs/0116-library-sync` slice 2). */
  const libraryAnswerRef = useRef<FirstSyncAnswer>("");
  useEffect(() => {
    libraryAnswerRef.current = libraryAnswer;
  });
  const fontSync = useFontSync(editor, libraryView, groupRef, showNotice, readLibrary);
  const pumpFonts = fontSync.pump;

  /** What a failed write left unwritten, for the next `persist` of the same group: the taken keys
   * and files are not offered again by the group. */
  const unwrittenRef = useRef<{ group: WasmDeviceGroup; keys: string; files: string } | null>(null);

  /** Writes the group's files and keys when they changed; `false` when a write failed (the data is
   * held and written again by the next call). */
  const persistNow = useCallback(async (group: WasmDeviceGroup): Promise<boolean> => {
    // Let go while it waited its turn (a failed restore drops its group): nothing is written for it.
    if (groupRef.current !== group) {
      return true;
    }
    const held = unwrittenRef.current?.group === group ? unwrittenRef.current : null;
    const keys = group.take_key_update() || held?.keys || "";
    let keysFailed = "";
    if (keys) {
      const written = await invoke("write_document_keys", { room: group.room(), keys: JSON.parse(keys) as [number, string][] }).then(
        () => true,
        () => false,
      );
      keysFailed = written ? "" : keys;
    }
    // The group may have been let go (removed, left) and freed while the keys were written.
    if (groupRef.current !== group) {
      return true;
    }
    const files = group.take_files_json(foldersDirtyRef.current) || held?.files || "";
    let filesFailed = "";
    if (files) {
      foldersDirtyRef.current = false;
      const parsed = JSON.parse(files) as { keyring_log: number[]; list: number[]; library: number[]; server_seq: number; synced_version: string };
      const record = recordRef.current;
      const payload: GroupPayload = {
        server: record.server,
        room: group.room(),
        server_seq: parsed.server_seq,
        synced_version: parsed.synced_version,
        synced_folder: record.syncedFolder,
        folders: record.folders,
        keyring_log: parsed.keyring_log,
        list: parsed.list,
        library: parsed.library,
      };
      const written = await invoke("write_device_group", { group: payload }).then(
        () => true,
        () => false,
      );
      filesFailed = written ? "" : files;
    }
    unwrittenRef.current = keysFailed || filesFailed ? { group, keys: keysFailed, files: filesFailed } : held ? null : unwrittenRef.current;
    return keysFailed === "" && filesFailed === "";
  }, []);

  /** The writes of every group, one after the other: a failed restore waits for the ones in flight
   * before it clears the record, so none lands after the clearing. */
  const writesRef = useRef<Promise<void>>(Promise.resolve());
  const persist = useCallback(
    (group: WasmDeviceGroup): Promise<boolean> => {
      const run = writesRef.current.then(() => persistNow(group));
      writesRef.current = run.then(
        () => undefined,
        () => undefined,
      );
      return run;
    },
    [persistNow],
  );

  // A browser profile is one device: only the tab holding the lock runs it (criterion 39).
  const [deviceTab, setDeviceTab] = useState<DeviceTab>(() =>
    isTauri || !(navigator as Navigator & { locks?: LockManager }).locks ? "mine" : "pending",
  );
  // The acting functions look at the lock again (not only the buttons).
  const deviceTabRef = useRef<DeviceTab>(deviceTab);
  useEffect(() => {
    deviceTabRef.current = deviceTab;
  }, [deviceTab]);
  const [storageLine, setStorageLine] = useState("");
  useEffect(() => {
    if (isTauri) {
      return undefined;
    }
    const locks = (navigator as Navigator & { locks?: LockManager }).locks;
    if (!locks) {
      return undefined;
    }
    let release: (() => void) | null = null;
    let ended = false;
    const waiting = new AbortController();
    // Held while the page lives.
    const hold = (lock: Lock | null) => {
      // An effect run that ended before the lock answered (React's development double run) must
      // not keep it: the next run, or the tab waiting in line, gets it.
      if (ended || !lock) {
        return undefined;
      }
      setDeviceTab(deviceTabOnAnswer(true).tab);
      return new Promise<void>((resolve) => {
        release = resolve;
      });
    };
    void locks.request("curvyo-device", { ifAvailable: true }, (lock) => {
      if (ended) {
        return undefined;
      }
      if (lock) {
        return hold(lock);
      }
      // Another tab (or this page's first development run) holds it: this one shows "other" and
      // waits in line, so it becomes the device when the holder goes (UX review b4b pass 8).
      setDeviceTab(deviceTabOnAnswer(false).tab);
      void locks.request("curvyo-device", { signal: waiting.signal }, hold).catch(() => undefined);
      return undefined;
    });
    return () => {
      ended = true;
      waiting.abort();
      release?.();
    };
  }, []);

  /** The browser asks to keep its data at pairing and shows the answer (ADR 0040 decision 9). */
  const askPersist = useCallback(() => {
    if (!isTauri) {
      void navigator.storage?.persist?.().catch(() => undefined);
    }
  }, []);

  // The browser's storage: what it holds of what it may hold, and an alert when it is full
  // (criterion 37).
  useEffect(() => {
    if (isTauri || deviceTab !== "mine") {
      return undefined;
    }
    const measure = async () => {
      const estimate = await navigator.storage?.estimate?.().catch(() => null);
      return { used: estimate?.usage ?? 0, quota: estimate?.quota ?? 0 };
    };
    const refresh = async () => {
      const { used, quota } = await measure();
      // The words are Rust's: the module may still be loading at the first measure.
      await wasmReady();
      setStorageLine(devices_browser_storage(used, quota, JSON.stringify(await workspaceNames().catch(() => []))));
    };
    void refresh();
    const timer = window.setInterval(() => void refresh(), 10_000);
    const stop = onStorageFull((name) => {
      void measure().then(({ used, quota }) =>
        showNotice(devices_browser_storage_full(name, used, quota), 8000, "canvas", "alert"),
      );
    });
    return () => {
      window.clearInterval(timer);
      stop();
    };
  }, [deviceTab, showNotice]);

  // The group as this device saved it reconnects at start. Connections wait until it is known
  // which group this device is in (or that it is in none), since they name it to the cloud.
  useEffect(() => {
    if (deviceTab === "other") {
      relayCredentials.setGroup("");
    }
    if (deviceTab !== "mine") {
      return undefined;
    }
    let cancelled = false;
    void (async () => {
      const started = await startGroup({
        wasmReady,
        readSaved: () => invoke<GroupPayload | null>("read_device_group").catch(() => null),
        keys: (saved) => refs.current.collab.deviceKeys(saved.room, () => undefined),
        resume: resumeFrom,
        cancelled: () => cancelled,
        found: (saved) => {
          recordRef.current = { server: saved.server, syncedFolder: saved.synced_folder, folders: saved.folders };
        },
      });
      if (started.kind === "cancelled") {
        return;
      }
      if (started.kind === "group") {
        attachGroup(started.group);
      } else {
        relayCredentials.setGroup("");
        setGroupKnown(true);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [attachGroup, deviceTab]);

  // A tab that does not hold the device lock draws the group as this device saved it, read only
  // and never connected (c1 review R3, UX pass 5): its rows greyed with the other-tab reason, not
  // "Only this device", Restore my devices or Join, which would make a second device of one
  // browser. Read again every 10 s, as the device tab writes it.
  const [otherView, setOtherView] = useState<{ view: DevicesView; server: string } | null>(null);
  useEffect(() => {
    // The saved group is drawn only in a tab without the lock (`tabGroupView`).
    if (deviceTab !== "other") {
      return undefined;
    }
    let cancelled = false;
    const look = async () => {
      let server = "";
      const started = await startGroup({
        wasmReady,
        readSaved: () => invoke<GroupPayload | null>("read_device_group").catch(() => null),
        keys: (saved) => refs.current.collab.deviceKeys(saved.room, () => undefined),
        resume: resumeFrom,
        cancelled: () => cancelled,
        found: (saved) => {
          server = saved.server;
        },
      });
      if (started.kind !== "group") {
        if (started.kind === "none") {
          setOtherView(null);
        }
        return;
      }
      try {
        const shown = JSON.parse(started.group.view_json(-new Date().getTimezoneOffset(), "[]")) as DevicesView;
        if (!cancelled) {
          setOtherView({ view: shown, server });
        }
      } finally {
        started.group.free();
      }
    };
    void look();
    const timer = window.setInterval(() => void look(), 10_000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [deviceTab]);

  /** When the cloud refused the group (login required, account disabled) and it was asked again
   * last (ms), `null` while it admits it. A refused group is asked again at window focus and
   * every ten minutes, never in a loop (`specs/yccg-cloud` ux-notes 15.3). */
  const accessAskRef = useRef<AccessAsk | null>(null);
  accessAskRef.current ??= new AccessAsk((listener) => relayCredentials.onSessionChange(listener));
  const [linkOutcome, setLinkOutcome] = useState<{ id: number; word: string } | null>(null);
  const linkPendingRef = useRef(false);

  /** "Link to my account" for this device's group: `""` when it was asked (the answer arrives
   * as `linkOutcome`), else why not. The next connections of the group carry the `Link` until
   * the relay answered, so an answer that waited for a ticketed connection still comes. */
  const linkGroup = useCallback((): string => {
    const group = groupRef.current;
    if (!group) {
      return "ended";
    }
    relayCredentials.wantGroupLink(true);
    linkPendingRef.current = true;
    // A connection opened without a ticket under the other session state reconnects first
    // instead of the Link waiting for the timeout (M3).
    groupTransport.current?.sessionChanged();
    const answer = group.link_to_account();
    if (answer !== "") {
      linkPendingRef.current = false;
      relayCredentials.wantGroupLink(false);
    }
    return answer;
  }, []);

  /** A group the cloud refused is built again from its saved files: the old session ended with
   * the refusal and cannot be asked again. */
  const reviveGroup = useCallback(async () => {
    const old = groupRef.current;
    if (!old) {
      return;
    }
    await persist(old);
    const saved = await invoke<GroupPayload | null>("read_device_group").catch(() => null);
    if (!saved || groupRef.current !== old) {
      return;
    }
    const keys = await refs.current.collab.deviceKeys(saved.room, () => undefined);
    if (!keys || groupRef.current !== old) {
      return;
    }
    await wasmReady();
    let fresh: WasmDeviceGroup | null = null;
    try {
      const label = ownLabelToKeep(old.view_json(-new Date().getTimezoneOffset(), "[]"));
      const built = resumeFrom(saved, keys);
      fresh = built;
      if (built && label !== "") {
        built.set_own_label(label);
      }
    } catch {
      // The refused group stays as it is; the next revive tries again.
    }
    if (fresh && groupRef.current === old) {
      attachGroup(fresh);
    } else {
      fresh?.free();
    }
  }, [attachGroup, persist]);

  /** Try again on the Server field and the switch row: every link reconnects at once. */
  const retryNow = useCallback(() => {
    groupTransport.current?.networkBack();
    syncedRef.current.networkBack();
  }, []);

  /** Reconciles the open workspace with the group, and finishes a pending switch. */
  const reconcileOpen = useCallback(() => {
    const group = groupRef.current;
    const session = getSession();
    const id = openWorkspaceId();
    if (
      leavingRef.current !== 0 &&
      (!session || id === "" || session.workspace_removed() || Date.now() - leavingRef.current > LEAVING_MS)
    ) {
      // The person leave ended here (or gave up waiting): the switch is no longer busy.
      leavingRef.current = 0;
      setSwitching((now) => (now === "leave" ? "" : now));
    }
    const share = refs.current.workspaceSync.share;
    if (pendingSwitchRef.current === "on" && share.kind === "failed") {
      // A failed Share ends the switch-on; the switch row says why.
      pendingSwitchRef.current = "";
      setSwitching("");
      setSwitchFailure(share.text);
      return;
    }
    if (pendingSwitchRef.current !== "") {
      // A switch that made no progress for `STALL_MS` fails with Try again, never "Uploading..."
      // for good (customer feedback on PR #281).
      const key = `${pendingSwitchRef.current}:${share.kind}:${share.kind === "uploading" ? share.done : ""}`;
      const look = lookAt(switchWatchRef.current, key, Date.now());
      switchWatchRef.current = look.watch;
      if (look.stalled) {
        const off = pendingSwitchRef.current === "off";
        pendingSwitchRef.current = "";
        setSwitching("");
        refs.current.workspaceSync.cancelShare();
        setSwitchFailure(devices_text(off ? "not-connected" : openWorkspaceId() === "" ? "share-stalled" : "sync-failed"));
        return;
      }
    }
    if (!group || !session || id === "" || !group.is_online()) {
      return;
    }
    if (group.workspace_left(id)) {
      // `specs/0097` criterion 16: the maker left it from every device. The leaving device waits
      // for the relay to store the mark first; then every device runs the left plan.
      if (pendingSwitchRef.current !== "") {
        // A switch pressed meanwhile ends: the leave goes on (no busy switch is left behind).
        pendingSwitchRef.current = "";
        setSwitching("");
      }
      if (group.list_acked()) {
        session.reconcile_left_workspace(group);
        refs.current.collab.drive(session);
      }
      return;
    }
    const pending = pendingSwitchRef.current;
    if (pending === "off" && group.is_switched_on(id)) {
      // Off: the list entry first, then the devices leave (ADR 0040 decision 6).
      group.switch_workspace(id, refs.current.workspace.name, false);
    }
    const on = pending === "on" || group.is_switched_on(id);
    const answer = session.reconcile_workspace(group, on);
    refs.current.collab.drive(session);
    if (pending === "on" && answer !== "") {
      // On: the devices were admitted, then the list entry (criterion 11).
      group.switch_workspace(id, refs.current.workspace.name, true);
    }
    if (group.is_switched_on(id) && !recordRef.current.folders[id]) {
      // Where the open synced workspace lives here, so it syncs in the background once closed.
      recordRef.current.folders = { ...recordRef.current.folders, [id]: "" };
      void invoke<string>("register_synced_workspace", { id, path: "" }).then(
        (path) => {
          recordRef.current.folders = { ...recordRef.current.folders, [id]: path };
          foldersDirtyRef.current = true;
        },
        () => undefined,
      );
    }
    if (pending === "off" && answer !== "") {
      // My other devices are out: this device ends its link too, without a keyring entry, and the
      // marker drops its share files, so the workspace is Local here and reopens without a
      // connection (`specs/0105` criterion 12, ADR 0044 decision 7).
      if (session.stop_sharing() === "") {
        refs.current.collab.drive(session);
        session.drop_ended_link();
        void invoke("clear_workspace_marker_share").catch(() => undefined);
      }
    }
    if (pending !== "" && answer !== "") {
      pendingSwitchRef.current = "";
      setSwitching("");
    }
  }, [getSession, openWorkspaceId]);

  // The timer: both transports, the views, and every second the files, reconciliation and
  // arrivals.
  useEffect(() => {
    let groupRevision = -1;
    let pairRevision = -1;
    let lastFacts = "";
    let slow = 0;
    const timer = window.setInterval(() => {
      const group = groupRef.current;
      const attempt = pairingRef.current;
      groupTransport.current?.attach(group);
      pairTransport.current?.attach(attempt);
      groupTransport.current?.tick();
      pairTransport.current?.tick();
      if (attempt && attempt.revision() !== pairRevision) {
        pairRevision = attempt.revision();
        const shown = JSON.parse(attempt.view_json()) as PairingView;
        if (shown.phase === "paired" && openerRef.current) {
          // The opener's side is done: the block closes and the workspaces are chosen (3.1).
          setJustPaired(shown.label ?? "");
          pairingRef.current = null;
          pairTransport.current?.attach(null);
          attempt.free();
          setPairing(null);
          return;
        }
        setPairing((current) => ({
          view: stampRefusal(shown, current?.view, refusedByCloudRef.current),
          opener: current?.opener ?? false,
        }));
      }
      if (attempt && addingRef.current && groupRef.current?.has_device(addingRef.current)) {
        // The joiner is a member now: the welcome names the group room (criterion 3).
        addingRef.current = null;
        attempt.pair(groupRef.current.room());
      } else if (attempt && addingRef.current && groupRef.current?.access_kind() === "login-required") {
        // A group started without an owner on a cloud that requires a login: the cloud refuses
        // its room, so the pairing ends with the room-creation sentence (ux-notes 15.3).
        addingRef.current = null;
        refusedByCloudRef.current = true;
        attempt.refuse_add();
        pairTransport.current?.drain();
        // The opener's panel carries the sentence as its one alert (`OpenerBlock`), so no canvas
        // notice follows it (S5).
      } else if (attempt && addingRef.current && groupRef.current?.add_refused(addingRef.current)) {
        // The group refused the device: the pairing ends with the reason, not "Pairing ..." for good.
        addingRef.current = null;
        attempt.refuse_add();
        pairTransport.current?.drain();
      }
      syncedRef.current.tick(Date.now());
      if (group) {
        // The workspaces' facts are read once a second (the slow branch).
        if (slow + TICK_MS >= SLOW_MS) {
          lastFacts = syncedRef.current.facts();
          groupRevision = -1;
        }
        if (group.revision() !== groupRevision) {
          const facts = lastFacts === "" ? "[]" : lastFacts;
          groupRevision = group.revision();
          const shown = JSON.parse(group.view_json(-new Date().getTimezoneOffset(), facts)) as DevicesView;
          const at = Date.now();
          setView((current) => keepLastWord(current, shown, recheckRef.current, at));
          readLibrary();
          if (group.removed()) {
            setRemovedShown(true);
          }
          if (group.deleted() && !deletedNoticeRef.current) {
            // The cloud deleted the group's room with its account (ux-notes 7.5): the same
            // words once as a canvas alert; the block keeps them until OK.
            deletedNoticeRef.current = true;
            showNotice(group_deleted_alert(isTauri), 8000, "canvas", "alert");
          }
        }
        for (let notice = group.take_notice(); notice !== ""; notice = group.take_notice()) {
          showQueued(notice, 5000);
        }
        if (linkPendingRef.current) {
          const word = group.take_link_outcome();
          if (word !== "") {
            linkPendingRef.current = false;
            relayCredentials.wantGroupLink(false);
            setLinkOutcome((before) => ({ id: (before?.id ?? 0) + 1, word }));
          }
        }
      }
      slow += TICK_MS;
      if (slow < SLOW_MS) {
        return;
      }
      slow = 0;
      if (group) {
        const ended = openRoomNow();
        if (ended !== "" && getSession()?.workspace_removed() && recordRef.current.folders[ended] !== undefined) {
          // The open workspace was switched off: its copy stays a local workspace, and switched
          // on again it is offered to connect (ux-notes 6.4), as a background one is.
          const folders = { ...recordRef.current.folders };
          delete folders[ended];
          recordRef.current.folders = folders;
          foldersDirtyRef.current = true;
        }
        const session = getSession();
        if (session) {
          // The library sync's pump: the session's local library edits go to the group's list,
          // the entries that arrived are applied to the session's libraries (`specs/0116`).
          const notice = session.library_sync_pump(group);
          if (notice !== "") {
            showNotice(notice, 5000, "canvas", "status");
          }
          // An arrival changed the session's libraries, a notice or none (an edit of a held item
          // has none): the rows re-read, and the host writes it queued are flushed (their flush
          // also taps them for the group's list). The writes never wait for a notice.
          if (session.take_library_applied()) {
            syncRef.current();
          }
          void flushMachineWrites(session, syncRef.current);
          void flushMaterialWrites(session, syncRef.current);
          void flushGeneratorPresetWrites(session);
          // The palettes the group brought (R6): flushed and tapped for the group's list; the colour
          // block re-reads its view when something was written.
          void flushPaletteWrites(session).then((result) => {
            if (result.wrote) {
              syncRef.current();
            }
          });
          void flushCncToolWrites(session, syncRef.current);
        }
        pumpFonts(group, libraryAnswerRef.current === "yes");
        void persist(group);
        reconcileOpen();
        syncedRef.current.slow();
        // The cloud refused this device: it asks again at focus and every ten minutes.
        const now = Date.now();
        if (accessAskRef.current?.tick(group.access_kind() !== "", now)) {
          recheckRef.current = now;
          void reviveGroup();
          // The background workspaces the cloud refused ask with it (a sign-in readmits them).
          syncedRef.current.networkBack();
        }
        if (group.removed()) {
          void syncedRef.current.stopAll();
          void invoke("remove_device_group").catch(() => undefined);
          attachGroup(null);
        }
      }
    }, TICK_MS);
    const onOnline = () => retryNow();
    const onFocus = () => {
      accessAskRef.current?.focus();
      // A workspace the cloud refused asks again at focus too.
      syncedRef.current.networkBack();
    };
    window.addEventListener("online", onOnline);
    window.addEventListener("focus", onFocus);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("online", onOnline);
      window.removeEventListener("focus", onFocus);
    };
  }, [attachGroup, pumpFonts, getSession, persist, readLibrary, reconcileOpen, retryNow, reviveGroup, showNotice, showQueued]);

  /** OK on the deleted-group alert: the dead group is let go, every local file stays. */
  const dismissDeleted = useCallback(() => {
    void syncedRef.current.stopAll();
    void invoke("remove_device_group").catch(() => undefined);
    deletedNoticeRef.current = false;
    attachGroup(null);
  }, [attachGroup]);

  const setDeviceName = useCallback((text: string) => {
    const trimmed = text.trim();
    if (trimmed === "") {
      return "Enter a name.";
    }
    if (trimmed.length > 24) {
      return "Use at most 24 characters.";
    }
    setDeviceNameState(trimmed);
    deviceNameRef.current = trimmed;
    store(DEVICE_NAME_KEY, trimmed);
    groupRef.current?.set_own_label(trimmed);
    return "";
  }, []);

  const startPairing = useCallback((attempt: WasmPairing | undefined, opener: boolean) => {
    if (!attempt) {
      return;
    }
    pairingRef.current?.free();
    pairingRef.current = attempt;
    refusedByCloudRef.current = false;
    openerRef.current = opener;
    pairTransport.current?.attach(attempt);
    setPairing({ view: JSON.parse(attempt.view_json()) as PairingView, opener });
    pairTransport.current?.drain();
  }, []);

  const addDevice = useCallback(() => {
    void (async () => {
      if (deviceTabRef.current !== "mine") {
        return;
      }
      const id = await identity();
      const server = normalize_server_address(groupRef.current ? recordRef.current.server : refs.current.collab.server);
      if (!id || server === "") {
        return;
      }
      startPairing(WasmPairing.open(server, id, deviceName, random(32), Date.now()), true);
    })();
  }, [deviceName, identity, startPairing]);

  const joinDevices = useCallback(
    (code: string) => {
      void (async () => {
        if (deviceTabRef.current !== "mine") {
          return;
        }
        const id = await identity();
        const server = normalize_server_address(refs.current.collab.server);
        if (!id || server === "") {
          return;
        }
        let folder = syncedFolder.path;
        if (folder === "") {
          const answer = await invoke<{ kind: string; path?: string; code?: string }>("prepare_synced_folder", {
            path: "",
          }).catch((): { kind: string; path?: string; code?: string } => ({ kind: "refused", code: "not-writable" }));
          if (answer.kind !== "picked") {
            setSyncedFolder({ path: "", refusal: devices_synced_folder_refusal(answer.code ?? "not-writable") });
            return;
          }
          folder = answer.path ?? "";
          setSyncedFolder({ path: folder, refusal: "" });
        }
        recordRef.current = { server, syncedFolder: folder, folders: {} };
        askPersist();
        startPairing(WasmPairing.join(server, code, id, deviceNameRef.current, random(32), Date.now()), false);
      })();
    },
    [askPersist, identity, startPairing, syncedFolder.path],
  );

  // The joiner's pairing finished: it joins the group room (criterion 3).
  useEffect(() => {
    const attempt = pairingRef.current;
    if (!pairing || pairing.opener || pairing.view.phase !== "paired" || !attempt || groupRef.current) {
      return;
    }
    void (async () => {
      const id = await identity();
      if (!id) {
        return;
      }
      const group = WasmDeviceGroup.join(
        recordRef.current.server,
        attempt.group_room(),
        deviceName,
        id,
        random(32),
        random(32),
        mintPeerId(),
        Date.now(),
      );
      if (group) {
        attachGroup(group);
      }
      // The new device's block closes; the list shows both devices (ux-notes 4.4).
      pairingRef.current = null;
      pairTransport.current?.attach(null);
      attempt.free();
      setPairing(null);
    })();
  }, [attachGroup, deviceName, identity, pairing]);

  const joinRestored = useCallback(
    async (server: string, room: string, label: string): Promise<RestoreJoin> => {
      // Another tab runs this browser's device: no second group is attached here (criterion 39).
      if (deviceTabRef.current !== "mine") {
        return "failed";
      }
      const id = await identity();
      const present = groupRef.current;
      if (present) {
        // A browser in a group restores into that group only (the restore refuses another).
        return present.room() === room && !present.removed() ? "joined" : "failed";
      }
      const made =
        id && room !== ""
          ? WasmDeviceGroup.join(server, room, label || deviceName, id, random(32), random(32), mintPeerId(), Date.now())
          : undefined;
      if (!made) {
        // No room was read, the stored identity is out, or the room is no group room.
        return "failed";
      }
      recordRef.current = { server, syncedFolder: "browser", folders: {} };
      askPersist();
      if (label !== "") {
        setDeviceNameState(label);
        store(DEVICE_NAME_KEY, label);
      }
      attachGroup(made);
      setJoining(true);
      // "Joined" only once the group is online and its keys and files are stored (UX review b4b
      // pass 4, M1): a reload then resumes it.
      const began = Date.now();
      for (;;) {
        if (groupRef.current !== made) {
          return "failed";
        }
        const step = restoreJoinStep({
          room,
          made: true,
          online: made.is_online(),
          refused: made.access_kind() !== "" || made.deleted() || made.removed(),
          elapsedMs: Date.now() - began,
        });
        if (step === "store" && (await persist(made))) {
          return "joined";
        }
        if (step !== "wait") {
          // Not joined: the group goes, so nothing here says otherwise (a reload would not have it).
          if (groupRef.current === made) {
            attachGroup(null);
            // The tick may have written the half-joined group's record already (it saves any attached
            // group): it goes too, so a reload and a second press both start from nothing (pass 7, N3).
            await writesRef.current;
            if (groupRef.current === null) {
              await invoke("remove_device_group").catch(() => undefined);
            }
          }
          return "failed";
        }
        await new Promise((resolve) => window.setTimeout(resolve, TICK_MS));
      }
    },
    [askPersist, attachGroup, deviceName, identity, persist],
  );

  /** A restore attached the group and waits for it to come online and be stored: held back. */
  const restoreGroup = useCallback(
    async (server: string, room: string, label: string): Promise<RestoreJoin> => {
      try {
        return await joinRestored(server, room, label);
      } finally {
        setJoining(false);
      }
    },
    [joinRestored],
  );

  /** Founds this browser's new group at Start over (`specs/yccg-cloud` ux-notes 17.7): a new group
   * with new keys, this browser its first device, and waits for its first connection (which carries
   * the session's ticket, so the cloud links the room to the account) and for its keys and files to
   * be stored; a failed write is `failed`/`store` and no `Link` follows. The `Link` is sent after this
   * resolves `started` (`useStartOver`). A group this call made earlier is kept and waited for again
   * (the retry; its unwritten data is written again) unless the cloud refused it. */
  const foundGroup = useCallback(async (): Promise<FoundResult> => {
    if (deviceTabRef.current !== "mine") {
      return { kind: "has-group" };
    }
    const kept = foundedRef.current;
    const attached = kept !== null && groupRef.current === kept;
    const reuse = reuseFounded({ kept: kept !== null, attached, refused: kept !== null && attached && (kept.access_kind() !== "" || kept.deleted()) });
    if (!reuse) {
      if (attached) {
        // The cloud refused that group's genesis: it made no room. Let it go and found anew.
        attachGroup(null);
      }
      foundedRef.current = null;
      const id = await identity();
      const present = groupRef.current;
      if (present && !present.removed()) {
        return { kind: "has-group" };
      }
      const server = normalize_server_address(refs.current.collab.server);
      if (!id) {
        // The browser's own key store is out: its failure, not the cloud's.
        return { kind: "failed", reason: "keys" };
      }
      const made = WasmDeviceGroup.create(server, random(16), deviceName, id, random(32), random(32), mintPeerId(), Date.now());
      if (!made) {
        return { kind: "failed", reason: "store" };
      }
      recordRef.current = { server, syncedFolder: "browser", folders: {} };
      askPersist();
      foundedRef.current = made;
      attachGroup(made);
    }
    const group = groupRef.current;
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
        return { kind: "failed", reason: foundReason({ refused, reach: refs.current.collab.reach }) };
      }
      await new Promise((resolve) => window.setTimeout(resolve, TICK_MS));
      if (groupRef.current !== group) {
        return { kind: "failed", reason: "store" };
      }
    }
    return foundResult(await persist(group));
  }, [askPersist, attachGroup, deviceName, identity, persist]);

  const linkBackups = useCallback((again: boolean) => {
    const group = groupRef.current;
    if (again) {
      forgetLinks();
    }
    if (group) {
      void linkHeldRecords(group.server(), group).catch(() => undefined);
    }
  }, []);

  const pair = useCallback(() => {
    const attempt = pairingRef.current;
    if (!attempt) {
      return;
    }
    void (async () => {
      if (deviceTabRef.current !== "mine") {
        return;
      }
      const id = await identity();
      if (!id) {
        return;
      }
      attempt.mark_pairing();
      let group = groupRef.current;
      if (!group) {
        const server = normalize_server_address(refs.current.collab.server);
        recordRef.current = { server, syncedFolder: "", folders: {} };
        group =
          WasmDeviceGroup.create(server, random(16), deviceName, id, random(32), random(32), mintPeerId(), Date.now()) ??
          null;
        if (!group) {
          return;
        }
        attachGroup(group);
      }
      const peer = attempt.peer_identity();
      addingRef.current = peer;
      group.add_device(peer, attempt.peer_label());
    })();
  }, [attachGroup, deviceName, identity]);

  const cancelPairing = useCallback((wordsDiffer: boolean) => {
    const attempt = pairingRef.current;
    if (attempt) {
      attempt.cancel(wordsDiffer);
      pairTransport.current?.drain();
    }
    addingRef.current = null;
    pairingRef.current = null;
    pairTransport.current?.attach(null);
    attempt?.free();
    setPairing(null);
  }, []);

  const closePairing = useCallback(() => {
    const attempt = pairingRef.current;
    pairingRef.current = null;
    pairTransport.current?.attach(null);
    attempt?.free();
    setPairing(null);
  }, []);

  const chooseSyncedFolder = useCallback(() => {
    void invoke<{ kind: string; path?: string; code?: string }>("pick_synced_folder")
      .then((answer) => {
        if (answer.kind === "picked") {
          setSyncedFolder({ path: answer.path ?? "", refusal: "" });
        } else if (answer.kind === "refused") {
          setSyncedFolder({ path: "", refusal: devices_synced_folder_refusal(answer.code ?? "") });
        }
      })
      .catch(() => setSyncedFolder({ path: "", refusal: devices_synced_folder_refusal("not-writable") }));
  }, []);

  const remove = useCallback(
    (member: string) => {
      const group = groupRef.current;
      if (!group) {
        return "";
      }
      const refusal = group.remove_device(member);
      groupTransport.current?.drain();
      if (refusal === "") {
        // The open workspace drops the device at once (criterion 23).
        reconcileOpen();
      }
      return refusal;
    },
    [reconcileOpen],
  );

  const leave = useCallback(() => {
    const group = groupRef.current;
    if (!group) {
      return "";
    }
    // A deleted or removed group has no room to tell: no server step, the group is forgotten here
    // like the last device's (UX review b4b pass 5, M2).
    const gone = leaveRoute({ deleted: group.deleted(), removed: group.removed(), recoveryRows: 0 }) === "local";
    const last = gone || group.is_last_device();
    const openOn = group.is_switched_on(openWorkspaceId());
    const refusal = gone ? "" : group.leave();
    groupTransport.current?.drain();
    if (refusal === "") {
      // Criterion 27: its own removal in every synced workspace too; the files stay, and the
      // folder is a local workspace from now on, never reconnecting to the room it left.
      const session = getSession();
      const left = session && !gone ? openOn && session.leave_synced_workspace() : false;
      if (session && left) {
        refs.current.collab.drive(session);
      }
      if (left || (openOn && last)) {
        void invoke("clear_workspace_marker_share").catch(() => undefined);
      }
      // The last device makes every synced workspace plain local files, also one not running;
      // the host forgets the group only after, while it still knows where they are.
      const synced = last ? Object.keys(recordRef.current.folders) : [];
      recordRef.current = { server: "", syncedFolder: "", folders: {} };
      void syncedRef.current
        .leaveAll(synced)
        .then(() => invoke("remove_device_group"))
        .catch(() => undefined);
      deletedNoticeRef.current = false;
      attachGroup(null);
    }
    return refusal;
  }, [attachGroup, getSession, openWorkspaceId]);

  /** Leave of the open synced workspace for the person (`specs/0097` criterion 16): the `left`
   * mark first; every device then runs the left plan once the relay stored it. */
  const leavePerson = useCallback((): string => {
    const group = groupRef.current;
    const session = getSession();
    const id = openWorkspaceId();
    if (!group || !session || id === "") {
      return "";
    }
    if (!group.is_online() || !session.sync_online()) {
      return membership_word("not-connected");
    }
    if (!session.person_leave_allowed(group)) {
      return membership_word("person-only-admin");
    }
    group.leave_workspace(id, refs.current.workspace.name);
    groupTransport.current?.drain();
    leavingRef.current = Date.now();
    setSwitching("leave");
    return "";
  }, [getSession, openWorkspaceId]);

  /** Writes workspace `id` switched off after the server deleted its room. */
  const stopSyncing = useCallback(
    (id: string, name: string) => {
      const group = groupRef.current;
      if (!group || !group.is_online() || !viewRef.current?.workspaces.some((w) => w.id === id && w.on)) {
        return;
      }
      group.switch_workspace(id, name, false);
      groupTransport.current?.drain();
      void persist(group);
    },
    [persist],
  );

  useEffect(() => {
    stopSyncingRef.current = stopSyncing;
  }, [stopSyncing]);

  /** Clears the `left` mark of workspace `id` (Sync again, ux-notes 5.4): the entry is written
   * switched off without the mark, and this resolves once the relay stored it (`false` after
   * 10 s or offline: nothing connects then). */
  const clearLeft = useCallback((id: string, name: string): Promise<boolean> => {
    const group = groupRef.current;
    if (!group || !group.workspace_left(id)) {
      return Promise.resolve(true);
    }
    if (!group.is_online()) {
      return Promise.resolve(false);
    }
    group.switch_workspace(id, name, false);
    groupTransport.current?.drain();
    const started = Date.now();
    return new Promise((resolve) => {
      const timer = window.setInterval(() => {
        if (groupRef.current?.list_acked()) {
          window.clearInterval(timer);
          resolve(true);
        } else if (Date.now() - started > 10_000) {
          window.clearInterval(timer);
          resolve(false);
        }
      }, TICK_MS);
    });
  }, []);

  /** The per-item library toggle (criteria 3, 4, 10): on writes the local record's text, off
   * keeps the local copy with its marker entry (`specs/0116-library-sync`). */
  const librarySwitch = useCallback(
    (kind: "machine" | "material" | "generator_preset" | "tool" | "palette", id: string, on: boolean) => {
      const group = groupRef.current;
      const session = getSession();
      if (!group || !session) {
        return;
      }
      session.library_switch(group, kind, id, on);
      groupTransport.current?.drain();
      readLibrary();
      void persist(group);
    },
    [getSession, persist, readLibrary],
  );

  /** The first sync (criterion 3): every local machine and material on, behind the confirm the
   * pairing block shows (`specs/0116-library-sync`). The answer is kept for this group. */
  const libraryFirstSync = useCallback(() => {
    const group = groupRef.current;
    const session = getSession();
    if (!group || !session) {
      return;
    }
    session.library_first_sync(group);
    store(FIRST_SYNC_KEY + group.room(), "yes");
    setLibraryAnswer("yes");
    groupTransport.current?.drain();
    readLibrary();
    void persist(group);
  }, [getSession, persist, readLibrary]);

  /** Declines the first sync: nothing leaves, the items stay local until their toggles are
   * pressed; the confirm does not come back for this group. */
  const libraryDeclineFirstSync = useCallback(() => {
    const group = groupRef.current;
    if (!group) {
      return;
    }
    store(FIRST_SYNC_KEY + group.room(), "no");
    setLibraryAnswer("no");
  }, []);

  /** The per-user libraries' rows and actions (`specs/0116-library-sync`). */
  const library: LibrarySyncApi = {
    view: libraryView,
    fonts: fontSync.api,
    switch: librarySwitch,
    firstSync: libraryFirstSync,
    declineFirstSync: libraryDeclineFirstSync,
    askFirstSync: firstSyncAsked(libraryView, libraryAnswer),
  };

  const switchOn = useCallback(() => {
    pendingSwitchRef.current = "on";
    switchWatchRef.current = startWatch("", Date.now());
    setSwitching("on");
    setSwitchFailure("");
    if (openWorkspaceId() === "") {
      // Not shared yet: Share as `0095` first (ADR 0040 decision 6); the switch finishes once
      // the workspace room is online.
      refs.current.workspaceSync.shareWorkspace();
    }
  }, [openWorkspaceId]);

  const switchOff = useCallback(() => {
    // Refused before anything is written while not connected (ux-notes 6.3).
    if (!groupRef.current?.is_online()) {
      return devices_text("not-connected");
    }
    pendingSwitchRef.current = "off";
    switchWatchRef.current = startWatch("", Date.now());
    setSwitching("off");
    setSwitchFailure("");
    reconcileOpen();
    return "";
  }, [reconcileOpen]);

  /** Turns a running switch back (customer feedback on PR #281): a switch-on stops its Share,
   * which leaves a room it made, and the switch is off again; a switch-off that did not go out
   * yet stays on. Nothing is asked: nothing was written to the devices list. */
  const cancelSwitch = useCallback(() => {
    if (pendingSwitchRef.current === "on") {
      refs.current.workspaceSync.cancelShare();
    }
    pendingSwitchRef.current = "";
    setSwitching((now) => (now === "leave" ? now : ""));
    setSwitchFailure("");
  }, []);



  // The workspaces offered right after Pair (ux-notes 3.1).
  useEffect(() => {
    if (justPaired === "") {
      return undefined;
    }
    let cancelled = false;
    void syncedRef.current.loadOffered().then((rows) => {
      if (!cancelled) {
        setLoaded({ label: justPaired, rows });
      }
    });
    return () => {
      cancelled = true;
    };
  }, [justPaired]);

  const syncChosen = useCallback(
    (chosen: OfferedWorkspace[]) => {
      if (chosen.some((c) => c.open)) {
        switchOn();
      }
      syncedRef.current.syncChosen(chosen);
    },
    [switchOn],
  );

  // The page renders once before the wasm module is ready; the words follow on the next render.
  const words = wasmLoaded();
  const browserServer = words ? normalize_server_address(collab.server) : "";
  const tabReason = words && deviceTabRule({ lock: deviceTab, stored: false, drawn: false, joining: false }).reason !== "" ? devices_browser_text("other-tab") : "";
  const pairReason = !words
    ? ""
    : tabReason !== ""
      ? tabReason
      : collab.serverRefusal !== ""
        ? addressTexts().useWss
        : needsTls(isTauri, browserServer, typeof window === "undefined" ? "" : window.location.protocol)
          ? devices_browser_text("needs-tls")
          : "";
  // Only the storage status: the browser's loss hints are gone (customer 2026-11-09).
  const browserLines = isTauri || !words || !storageLine ? [] : [storageLine];

  const address = useAddressChange({
    collab,
    group: () => groupRef.current,
    record: recordRef,
    workspaces: () => (viewRef.current?.workspaces ?? []).filter((w) => !w.left).map((w) => ({ id: w.id, name: w.name })),
    openSession: getSession,
    openWorkspace: () => {
      const shown = collab.view.workspace;
      return shown && !shown.joining ? { id: shown.id, name: refs.current.workspace.name } : null;
    },
    moveGroup: (address) => {
      recordRef.current.server = address;
      groupRef.current?.set_server(address, Date.now());
      relayCredentials.setGroup(groupRef.current?.room() ?? "", groupRef.current?.server() ?? "");
      groupTransport.current?.drain();
    },
    endPairing: () => {
      if (pairingRef.current) {
        cancelPairing(false);
      }
    },
  });
  const recovery = useRecoveryCode({
    group: () => groupRef.current,
    drain: () => groupTransport.current?.drain(),
    view,
    plainGroup: address.groupPlain !== "",
  });
  const restore = useRestoreDevices({
    identity,
    deviceName,
    server: collab.server,
    view,
    restoreGroup,
    tab: deviceTab,
    onProgress: () => syncedRef.current.networkBack(),
  });
  useEffect(() => {
    restoreStateRef.current = { running: restore.running, partly: restore.cutOff };
  });
  const openId = collab.view.workspace && !collab.view.workspace.joining ? collab.view.workspace.id : "";
  const openSynced = view !== null && openId !== "" && view.workspaces.some((w) => w.id === openId && w.on);
  const otherNames = view ? view.rows.filter((row) => !row.own).map((row) => row.label) : [];
  const drawn = tabGroupView(deviceTab, view, otherView ? quietSavedView(otherView.view) : null);
  const shown = drawn && removedShown ? { ...drawn, removed: true } : drawn;
  const plainShown = plainDevicesView(shown, address.groupPlain !== "", address.plainWorkspaceIds, addressTexts().mustChangeShort);
  return {
    view: removedShown && !view
      ? { room: "", online: false, removed: true, rows: [], count: "", workspaces: [] }
      : plainShown,
    pairing,
    deviceName,
    setDeviceName,
    addDevice,
    joinDevices,
    pair,
    cancelPairing,
    closePairing,
    justPaired,
    clearJustPaired: () => setJustPaired(""),
    syncedFolder,
    chooseSyncedFolder,
    remove,
    leave,
    dismissRemoved: () => setRemovedShown(false),
    dismissDeleted,
    openSynced,
    switchOn,
    switchOff,
    cancelSwitch,
    retryNow,
    linkGroup,
    linkOutcome,
    leavePerson,
    clearLeft,
    stopSyncing,
    leftIds: view ? view.workspaces.filter((w) => w.left).map((w) => w.id) : [],
    ownMembers: view && !view.removed ? view.rows.map((row) => row.member).filter((m) => m !== "") : [],
    ownCodes: view && !view.removed ? (view.codes ?? []) : [],
    switching,
    switchFailure,
    otherNames,
    offered: loaded.label === justPaired && justPaired !== "" ? loaded.rows : [],
    syncChosen,
    syncProgress: synced.progress,
    syncAlerts: synced.alerts,
    decisions: synced.decisions,
    connectCopy: synced.connectCopy,
    secondCopy: synced.secondCopy,
    browser: !isTauri,
    pairReason,
    deviceTab,
    tabReason,
    plainServer: collab.serverRefusal !== "",
    browserLines,
    library,
    restoreGroup,
    cloud: {
      server: recordRef.current.server || (deviceTab === "other" ? (otherView?.server ?? "") : ""),
      group: () => groupRef.current,
      keys: (room) => refs.current.collab.deviceKeys(room, () => undefined),
      label: () => refs.current.collab.name,
      newWorkspaceBlock: (otherTab, signedIn) => groupRef.current?.new_workspace_block(otherTab, signedIn) ?? "",
      otherKeyHolder: () => (groupRef.current?.other_key_holder() ?? "unknown") as "yes" | "no" | "unknown",
      writeSummary: (id, json) => groupRef.current?.write_summary(id, json, Date.now()) ?? false,
      writeMissingSummary: (id, json) => groupRef.current?.write_missing_summary(id, json, Date.now()) ?? false,
      held: () => new Set(Object.keys(recordRef.current.folders)),
      folderOf: (id) => recordRef.current.folders[id] ?? "",
      adopted: (id) => {
        recordRef.current.folders = { ...recordRef.current.folders, [id]: "browser" };
        foldersDirtyRef.current = true;
      },
    },
    joining,
    startGroup: foundGroup,
    groupKnown,
    linkBackups,
    recovery,
    restore,
    address,
  };
}
