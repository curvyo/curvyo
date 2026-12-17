// "Restore my devices" in a fresh browser (`specs/yccg-cloud` criterion 31, ux-notes 17.4, 17.5):
// the form, the code way (a `WasmRecoveryRestore` with its own transport), and the line after a
// restore that was cut off. Nothing is written before Restore is pressed. The typed code lives in
// this hook's state and in the wasm object; both are dropped at the end (see the security
// document 5.5).

import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { mintPeerId, wasmLoaded, wasmReady } from "@/lib/editorSession";
import { runPort } from "@/lib/keyBackup";
import { type DeviceTab, type RestoreJoin, type RestoreStage, JOINED_STATUS_MS, PARTLY_KEY, restoreKey, restoreStep, restoreTimeoutKey, restoreWake } from "@/lib/restoreSteps";
import { partlyShown } from "@/lib/recoveryCode";
import { prepareGroup, sessionWatch } from "@/lib/relayCredentialState";
import { relaySocketFor } from "@/lib/relaySocket";
import { SyncTransport, type SyncSessionPort } from "@/lib/syncTransport";
import type { DevicesView } from "@/lib/devicesApi";
import {
  WasmRecoveryRestore,
  normalize_server_address,
  devices_browser_text,
  recovery_code_text,
} from "@/wasm-bindings/curvyo_editor_wasm.js";
import { fieldReading, regrouped } from "@/lib/recoveryCodeField";

const TICK_MS = 50;

export interface RestoreForm {
  /** Where the form is open: the Account block's row or My devices. */
  where: "account" | "devices";
  /** The field as shown: regrouped as typed (`recovery_code_regroup`). */
  text: string;
  /** Where the caret goes after the regroup (UTF-16 units). */
  caret: number;
  /** "", "reading" or "adding". */
  busy: "" | "reading" | "adding";
  /** The line under the field, `""` when none. */
  error: string;
  /** "I have none of these" was pressed: the honest text shows. */
  honest: boolean;
  /** The form of "Use the recovery code": the code way only. */
  codeOnly: boolean;
}

export interface RestoreApi {
  form: RestoreForm | null;
  /** The line under the field (a foreign character, too many characters) and why Restore is greyed. */
  field: { line: string; reason: string };
  /** "This browser joined your devices." once, for the hidden status. */
  joinedStatus: string;
  /** The cut-off line shows: "Some workspaces have not arrived on this browser." */
  partly: boolean;
  /** A restore runs (from Restore to its end): nothing of a cut-off shows meanwhile. */
  running: boolean;
  /** The cut-off flag stands for this group, drawn or not (it quiets the relay's refusals). */
  cutOff: boolean;
  open: (where: "account" | "devices") => void;
  openAgain: () => void;
  cancel: () => void;
  /** The field changed: its text and the caret, regrouped where the person types. */
  setText: (text: string, caret: number) => void;
  restore: () => void;
  noneOfThese: () => void;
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

function flag(): string {
  try {
    return window.localStorage.getItem(PARTLY_KEY) ?? "";
  } catch {
    return "";
  }
}

function setFlag(room: string) {
  try {
    if (room === "") {
      window.localStorage.removeItem(PARTLY_KEY);
    } else {
      window.localStorage.setItem(PARTLY_KEY, room);
    }
  } catch {
    // The line is then not remembered across a reload.
  }
}

export function useRestoreDevices(deps: {
  /** This browser's own identity (64 bytes) and its name. */
  identity: () => Promise<Uint8Array | null>;
  deviceName: string;
  /** The cloud's relay address: the Server field. */
  server: string;
  view: DevicesView | null;
  restoreGroup: (server: string, room: string, label: string) => Promise<RestoreJoin>;
  /** Whether this tab holds the browser's device lock: only that tab restores (criterion 39). */
  tab: DeviceTab;
  /** The restore added a room or ended: the rooms that waited for a retry start at once. */
  onProgress: () => void;
}): RestoreApi {
  const { identity, deviceName, server, view, restoreGroup, tab, onProgress } = deps;
  const [running, setRunning] = useState(false);
  const lastKey = useRef<string | null>(null);
  const [form, setForm] = useState<RestoreForm | null>(null);
  const [joinedStatus, setJoinedStatus] = useState("");
  const [flagRoom, setFlagRoom] = useState(flag);
  const runRef = useRef<{ restore: WasmRecoveryRestore; started: number; joined: boolean } | null>(null);
  const transport = useRef<SyncTransport | null>(null);
  transport.current ??= new SyncTransport(
    relaySocketFor,
    undefined,
    (s) => (s as unknown) === runRef.current?.restore,
    prepareGroup,
    sessionWatch,
  );

  const finish = useCallback(() => {
    const run = runRef.current;
    runRef.current = null;
    setRunning(false);
    transport.current?.attach(null);
    // The recovery keys go with the object (wasm memory wiped on drop).
    run?.restore.free();
  }, []);
  useEffect(() => () => finish(), [finish]);

  const failWith = useCallback(
    (text: string) => {
      finish();
      setForm((now) => (now ? { ...now, busy: "", error: text } : now));
    },
    [finish],
  );

  // The running restore's timer: the transport, the stage and what the page does at each.
  useEffect(() => {
    const timer = window.setInterval(() => {
      const run = runRef.current;
      if (!run) {
        return;
      }
      transport.current?.attach(run.restore);
      transport.current?.tick();
      const key = restoreKey(run.restore.stage() as RestoreStage, run.restore.waiting());
      if (restoreWake(lastKey.current, key, run.joined)) {
        onProgress();
      }
      lastKey.current = run.joined ? key : null;
      const step = restoreStep(
        run.restore.stage() as RestoreStage,
        run.joined,
        run.restore.waiting(),
        Date.now() - run.started,
      );
      if (step.kind === "fail") {
        failWith(step.timeout ? recovery_code_text(restoreTimeoutKey(run.restore.stage() as RestoreStage)) : run.restore.error_text());
      } else if (step.kind === "join") {
        run.joined = true;
        const room = run.restore.group_room();
        const label = deviceName;
        const missing = run.restore.stage() !== "done" || run.restore.waiting() > 0;
        setFlag(missing ? room : "");
        setFlagRoom(missing ? room : "");
        // "Joined" only once the group is attached and stored; otherwise the form says it did not
        // join and what stays: the device list's new row (UX review b4b pass 4, M1).
        void restoreGroup(normalize_server_address(server), room, label).then((joined) => {
          if (joined === "joined") {
            setForm(null);
            setJoinedStatus(recovery_code_text("joined"));
          } else {
            setFlag("");
            setFlagRoom("");
            failWith(recovery_code_text("join-failed"));
          }
        });
      } else if (step.kind === "end") {
        setFlag(step.waiting > 0 ? run.restore.group_room() : "");
        setFlagRoom(step.waiting > 0 ? run.restore.group_room() : "");
        finish();
      }
    }, TICK_MS);
    return () => window.clearInterval(timer);
  }, [deviceName, failWith, finish, onProgress, restoreGroup, server]);

  // The hidden "joined" status is said once and leaves after the other status lines' time.
  useEffect(() => {
    if (joinedStatus === "") {
      return undefined;
    }
    const timer = window.setTimeout(() => setJoinedStatus(""), JOINED_STATUS_MS);
    return () => window.clearTimeout(timer);
  }, [joinedStatus]);

  // The typed text crosses into wasm once per change, not on every render (architect review b4a S9).
  const typed = form ? form.text : null;
  const loaded = wasmLoaded();
  const field = useMemo(
    () => (typed !== null && loaded ? fieldReading(typed) : { line: "", reason: "" }),
    [typed, loaded],
  );

  const restore = useCallback(() => {
    const current = form;
    if (!current || current.busy !== "" || field.reason !== "") {
      return;
    }
    // Another tab runs this browser's device: nothing is read, written or joined here.
    if (tab !== "mine") {
      setForm({ ...current, error: devices_browser_text("other-tab") });
      return;
    }
    setForm({ ...current, busy: "reading", error: "" });
    void (async () => {
      await wasmReady();
      const id = await identity();
      const address = normalize_server_address(server);
      const paired = view && !view.removed ? view.room : "";
      const pool = random(64);
      const run = id
        ? WasmRecoveryRestore.open(current.text, id, deviceName, address, paired, pool, mintPeerId(), Date.now())
        : undefined;
      // The page's own copies of the secrets go at once; wasm wiped its copies before it
      // returned (architect follow-up b4a F1). The typed text is a JS string and cannot be wiped.
      pool.fill(0);
      id?.fill(0);
      if (!run) {
        failWith(recovery_code_text("no-backup"));
        return;
      }
      runRef.current = { restore: run, started: Date.now(), joined: false };
      lastKey.current = null;
      setRunning(true);
      // A read needs no login: no ticket, so the server does not learn the account of a record
      // id at read time (architect review b4a S2).
      const outcome = await runPort(address, run, null);
      if (runRef.current?.restore !== run) {
        return;
      }
      if (outcome.kind !== "ok") {
        failWith("text" in outcome ? outcome.text : recovery_code_text("not-connected"));
        return;
      }
      setForm((now) => (now ? { ...now, busy: "adding" } : now));
      transport.current?.attach(run);
      transport.current?.drain();
    })().catch(() => failWith(recovery_code_text("not-connected")));
  }, [deviceName, failWith, field.reason, form, identity, server, tab, view]);

  // The cut-off line: the flag stands for this group and a synced workspace has no line of this device yet.
  const own = view?.rows.find((row) => row.own);
  const on = view ? view.workspaces.filter((w) => w.on && !w.left).length : 0;
  const cutOff = view !== null && !view.removed && flagRoom === view.room;
  const partly = cutOff && partlyShown(true, on, own?.details?.length ?? 0, running);
  useEffect(() => {
    // Every workspace arrived (another device added it): the line leaves without a press.
    if (view && !view.removed && flagRoom === view.room && on > 0 && (own?.details?.length ?? 0) >= on && !runRef.current) {
      setFlag("");
      setFlagRoom("");
    }
  }, [view, flagRoom, on, own?.details?.length]);

  return {
    form,
    field,
    joinedStatus,
    partly,
    running,
    cutOff,
    open: (where) => {
      if (tab === "mine") {
        setForm({ where, text: "", caret: 0, busy: "", error: "", honest: false, codeOnly: false });
      }
    },
    openAgain: () => {
      if (tab === "mine") {
        setForm({ where: "devices", text: "", caret: 0, busy: "", error: "", honest: false, codeOnly: true });
      }
    },
    cancel: () => {
      if (form?.busy === "") {
        setForm(null);
      }
    },
    setText: (text, caret) =>
      setForm((now) => (now && now.busy === "" ? { ...now, ...regrouped(text, caret), error: "" } : now)),
    restore,
    noneOfThese: () => setForm((now) => (now ? { ...now, honest: true } : now)),
  };
}

export { fromHex };
export type { SyncSessionPort };
