// "Change address..." for a stored plain address (ADR 7xv5 decision 4, `specs/yccg-cloud`
// criteria 126 and 128): the notice's state, the inline form, the same-cloud room probe and the
// rewrite of the device group, of every workspace that named the same old address and of the
// tab's server setting. Sockets, writes and sessions are reached through the host and the
// sessions the hook is given; the sequence itself is `lib/addressChange`.

import { type RefObject, useCallback, useEffect, useRef, useState } from "react";

import { type ChangeProblem, type ChangeSteps, changeAddress } from "@/lib/addressChange";
import { backgroundWorkspaces } from "@/lib/backgroundWorkspace";
import { addressRefusal, openChecked, viewRefusal, viewShown } from "@/lib/relaySocket";
import { type ProbeResult, runRoomProbe } from "@/lib/roomProbe";
import { invoke } from "@/platform/host";
import {
  WasmRoomProbe,
  address_change_problem,
  address_checking,
  address_texts_json,
  address_used_by,
  normalize_server_address,
  server_shown,
  type WasmDeviceGroup,
  type WasmSession,
} from "@/wasm-bindings/curvyo_editor_wasm.js";
import type { CollaborationApi, DeviceKeys } from "@/hooks/useCollaboration";

/** The fixed texts of the rule (T1, T2, T3, S1, R1), read once from Rust. */
export interface AddressTexts {
  notEncrypted: string;
  mustChange: string;
  askNewInvite: string;
  mustChangeShort: string;
  useWss: string;
}

let texts: AddressTexts | null = null;
/** The fixed texts; empty strings before the wasm module is ready. */
export function addressTexts(): AddressTexts {
  try {
    texts ??= JSON.parse(address_texts_json()) as AddressTexts;
  } catch {
    return { notEncrypted: "", mustChange: "", askNewInvite: "", mustChangeShort: "", useWss: "" };
  }
  return texts;
}

/** What a marker or group payload holds that the change reads and writes. */
interface Marker {
  share_json: number[];
  keyring_log: number[];
  list: number[];
}

interface GroupFile {
  server: string;
  room: string;
  keyring_log: number[];
  [other: string]: unknown;
}

/** The inline form's state. */
export interface ChangeForm {
  /** Where the notice that opened it stands: the device group or a workspace. */
  scope: "group" | "workspace";
  old: string;
  usedBy: string;
  /** "Checking cloud.lan..." while the same-cloud check runs, else "". */
  checking: string;
  /** The line under the field, "" when none. */
  problem: string;
  /** Typed text kept across a failed try. */
  text: string;
  /** The problem is one a second try can fix (unreachable, no answer in time): "Try again". */
  retry: boolean;
}

export interface AddressChangeApi {
  /** The group's address when it is plain (a stored one from before the rule), else "". */
  groupPlain: string;
  /** The open workspace's address when it is plain, else "". */
  workspacePlain: string;
  /** The ids of the group's workspaces whose own address is plain (their marker names it), for
   * the state word in the device rows. */
  plainWorkspaceIds: string[];
  form: ChangeForm | null;
  open: (scope: "group" | "workspace") => void;
  cancel: () => void;
  submit: (text: string) => void;
}

/** What `useAddressChange` reaches. */
export interface AddressChangeDeps {
  collab: CollaborationApi;
  group: () => WasmDeviceGroup | null;
  record: RefObject<{ server: string; syncedFolder: string; folders: Record<string, string> }>;
  /** The group's workspaces by id and name. */
  workspaces: () => { id: string; name: string }[];
  openSession: () => WasmSession | null;
  openWorkspace: () => { id: string; name: string } | null;
  /** Moves the live group to `address` (its record and its connection). */
  moveGroup: (address: string) => void;
  /** Ends a pairing on screen (its address is bound into the code). */
  endPairing: () => void;
}

function fromHex(hex: string): Uint8Array {
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i += 1) {
    out[i] = Number.parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

const decoder = new TextDecoder();
const encoder = new TextEncoder();

function recordOf(bytes: number[]): { server?: string; room?: string } {
  try {
    return JSON.parse(decoder.decode(new Uint8Array(bytes))) as { server?: string; room?: string };
  } catch {
    return {};
  }
}

function withServer(bytes: number[], server: string): number[] {
  const record = JSON.parse(decoder.decode(new Uint8Array(bytes))) as Record<string, unknown>;
  record.server = server;
  return [...encoder.encode(JSON.stringify(record))];
}

/** A workspace the change may touch: its marker, read from the host. */
interface Candidate {
  id: string;
  /** The id the host command takes, undefined for the open workspace. */
  host: string | undefined;
  name: string;
  marker: Marker;
}

export function useAddressChange(deps: AddressChangeDeps): AddressChangeApi {
  const depsRef = useRef(deps);
  useEffect(() => {
    depsRef.current = deps;
  });
  const [form, setForm] = useState<ChangeForm | null>(null);
  const abortRef = useRef<AbortController | null>(null);
  const formRef = useRef<ChangeForm | null>(null);
  useEffect(() => {
    formRef.current = form;
  });
  const { collab } = deps;
  const groupServer = deps.record.current?.server ?? "";
  const groupPlain = deps.group() && groupServer !== "" && viewRefusal(groupServer) !== "" ? groupServer : "";
  const shown = collab.view.workspace?.joining === false ? (collab.view.serverShown ?? "") : "";
  const workspacePlain = shown.startsWith("ws://") && viewRefusal(shown) !== "" ? shown : "";

  /** The workspaces whose marker names `old`: the group's list and the open one. */
  const gather = useCallback(async (old: string): Promise<Candidate[]> => {
    const { workspaces, openWorkspace } = depsRef.current;
    const found: Candidate[] = [];
    const open = openWorkspace();
    const wanted = [
      ...(open ? [{ id: open.id, host: undefined, name: open.name }] : []),
      ...workspaces()
        .filter((w) => w.id !== open?.id)
        .map((w) => ({ id: w.id, host: w.id, name: w.name })),
    ];
    for (const w of wanted) {
      const marker = await invoke<Marker | null>("workspace_marker_share", w.host ? { workspace: w.host } : undefined).catch(
        () => null,
      );
      if (marker && normalize_server_address(recordOf(marker.share_json).server ?? "") === old) {
        found.push({ ...w, marker });
      }
    }
    return found;
  }, []);

  // Which of the group's workspaces (and the open one) sit on a plain address: read from their
  // markers whenever the set of workspaces or the group's address changes.
  const [plainWorkspaceIds, setPlainWorkspaceIds] = useState<string[]>([]);
  const workspaceKey = JSON.stringify([
    deps.workspaces().map((w) => w.id),
    deps.openWorkspace()?.id ?? "",
    groupPlain,
    workspacePlain,
    form === null,
  ]);
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      const { workspaces, openWorkspace } = depsRef.current;
      const open = openWorkspace();
      const wanted = [
        ...(open ? [{ id: open.id, host: undefined }] : []),
        ...workspaces()
          .filter((w) => w.id !== open?.id)
          .map((w) => ({ id: w.id, host: w.id })),
      ];
      const plain: string[] = [];
      for (const w of wanted) {
        const marker = await invoke<Marker | null>("workspace_marker_share", w.host ? { workspace: w.host } : undefined).catch(
          () => null,
        );
        const server = marker ? (recordOf(marker.share_json).server ?? "") : "";
        if (server !== "" && addressRefusal(server) !== "") {
          plain.push(w.id);
        }
      }
      if (!cancelled) {
        setPlainWorkspaceIds((now) => (now.join() === plain.join() ? now : plain));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [workspaceKey]);

  const open = useCallback(
    (scope: "group" | "workspace") => {
      const old = scope === "group" ? groupPlain : workspacePlain;
      if (old === "") {
        return;
      }
      setForm({ scope, old, usedBy: "", checking: "", problem: "", text: "", retry: false });
      void (async () => {
        const normal = scope === "group" ? old : normalize_server_address(old);
        const candidates = await gather(normal);
        const group = scope === "group" || groupServer === normal;
        setForm((now) =>
          now
            ? {
                ...now,
                usedBy: address_used_by(group, JSON.stringify(candidates.map((c) => c.name))),
              }
            : now,
        );
      })();
    },
    [gather, groupPlain, workspacePlain, groupServer],
  );

  const cancel = useCallback(() => {
    abortRef.current?.abort();
    abortRef.current = null;
    setForm(null);
  }, []);

  const submit = useCallback(
    (typed: string) => {
      const current = depsRef.current;
      const form = formRef.current;
      if (!form || form.checking !== "") {
        return;
      }
      const old = normalize_server_address(form.old);
      const controller = new AbortController();
      abortRef.current = controller;
      const sentence = (problem: ChangeProblem | "unreachable", address: string, what: string) =>
        problem === "plain"
          ? addressTexts().notEncrypted
          : address_change_problem(problem, address === "" ? "" : server_shown(address), what);
      setForm((now) => (now ? { ...now, text: typed, problem: "", retry: false } : now));

      const steps: ChangeSteps = {
        old,
        normalize: normalize_server_address,
        refusal: addressRefusal,
        probe: async (address, signal) => {
          setForm((now) => (now ? { ...now, checking: address_checking(server_shown(address)) } : now));
          const candidates = await gather(old);
          return probeOn(address, signal, current, old, candidates);
        },
        commit: async (address) => rewrite(address, old, current, await gather(old)),
      };
      void changeAddress(typed, steps, controller.signal).then((outcome) => {
        if (abortRef.current === controller) {
          abortRef.current = null;
        }
        if (outcome.kind === "done") {
          setForm(null);
        } else if (outcome.kind === "cancelled") {
          setForm((now) => (now ? { ...now, checking: "" } : now));
        } else {
          setForm((now) =>
            now
              ? {
                  ...now,
                  checking: "",
                  problem: sentence(outcome.problem, outcome.address, outcome.what),
                  retry: canRetry(outcome.problem),
                }
              : now,
          );
        }
      });
    },
    [gather],
  );
  return {
    groupPlain: groupPlain === "" ? "" : viewShown(groupPlain),
    workspacePlain,
    plainWorkspaceIds,
    form,
    open,
    cancel,
    submit,
  };
}

/** Whether a second try can fix `problem`: the server was not reached or did not answer in time. */
export function canRetry(problem: ChangeProblem): boolean {
  return problem === "unreachable" || problem === "timed-out";
}

/** The room probe of "Change address...": the group's room, else the first workspace room with a
 * stored keyring. `no-room` when none is stored (nothing was uploaded, nothing can split). */
async function probeOn(
  address: string,
  signal: AbortSignal,
  deps: AddressChangeDeps,
  old: string,
  candidates: Candidate[],
): Promise<ProbeResult | "no-room"> {
  const rooms: { room: string; keyring: number[] }[] = [];
  if (deps.record.current?.server === old) {
    const saved = await invoke<GroupFile | null>("read_device_group").catch(() => null);
    if (saved) {
      rooms.push({ room: saved.room, keyring: saved.keyring_log });
    }
  }
  for (const c of candidates) {
    rooms.push({ room: recordOf(c.marker.share_json).room ?? "", keyring: c.marker.keyring_log });
  }
  for (const { room, keyring } of rooms) {
    if (room === "" || keyring.length === 0) {
      continue;
    }
    const keys: DeviceKeys | null = await deps.collab.deviceKeys(room, () => undefined);
    if (!keys) {
      return "cancelled";
    }
    const probe = WasmRoomProbe.create(room, fromHex(keys.identity), new Uint8Array(keyring));
    if (!probe) {
      continue;
    }
    try {
      return await runRoomProbe(address, probe, openChecked, signal);
    } finally {
      probe.free();
    }
  }
  return "no-room";
}

/** Rewrites everything that named `old`, all or none against the host's write errors: the
 * workspaces' markers, the group's file, the tab's server; then moves the live sessions. */
async function rewrite(
  address: string,
  old: string,
  deps: AddressChangeDeps,
  candidates: Candidate[],
): Promise<{ ok: true } | { ok: false; what: string }> {
  const undo: (() => Promise<unknown>)[] = [];
  const fail = async (what: string) => {
    for (const step of undo.reverse()) {
      await step().catch(() => undefined);
    }
    return { ok: false as const, what };
  };
  for (const c of candidates) {
    const write = (marker: Marker) =>
      invoke("write_workspace_marker_share", c.host ? { marker, workspace: c.host } : { marker });
    try {
      await write({ ...c.marker, share_json: withServer(c.marker.share_json, address) });
      undo.push(() => write(c.marker));
    } catch {
      return fail(c.name);
    }
  }
  const onOld = deps.record.current?.server === old;
  if (onOld) {
    try {
      const saved = await invoke<GroupFile | null>("read_device_group");
      if (saved) {
        await invoke("write_device_group", { group: { ...saved, server: address } });
        undo.push(() => invoke("write_device_group", { group: saved }));
      }
    } catch {
      return fail("");
    }
  }
  // Everything is on disk: the live sessions follow.
  if (normalize_server_address(deps.collab.server) === old) {
    deps.collab.replaceServer(address);
  }
  deps.endPairing();
  const now = Date.now();
  if (onOld) {
    deps.moveGroup(address);
  }
  const open = deps.openWorkspace();
  for (const c of candidates) {
    if (open && c.id === open.id) {
      const session = deps.openSession();
      if (session?.set_workspace_server(address, now)) {
        deps.collab.drive(session);
      }
    } else {
      backgroundWorkspaces().get(c.id)?.moveServer(address);
    }
  }
  return { ok: true };
}
