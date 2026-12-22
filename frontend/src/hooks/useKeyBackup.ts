// The browser's passkey key backup in the page (`specs/0096-own-devices-sync` M9, ADR 0040
// decision 13, Frage 145 A): Back up with passkey on a paired browser, Remove backup, and Restore
// with passkey on a browser without a group. The words and every byte rule are Rust's; this keeps
// the state of one run and talks to the passkey, the key store and the server.

import { useCallback, useEffect, useRef, useState } from "react";

import { addressTexts, canRetry, type ChangeForm } from "@/hooks/useAddressChange";
import type { DevicesApi } from "@/hooks/useDevices";
import { browserKeyStore } from "@/lib/deviceKeyStore";
import {
  BACKUP_RECORD,
  type BackupMark,
  type BackupOutcome,
  askPasskey,
  makePasskey,
  runExchange,
  passkeysAvailable,
  sealNonce,
} from "@/lib/keyBackup";
import { linkStored, removeBackupKeys, runTicketed, saveBackupKeys } from "@/lib/backupLinks";
import { type ChangeSteps, changeAddress } from "@/lib/addressChange";
import { backupProof } from "@/lib/plainRestore";
import { invoke } from "@/platform/host";
import { addressRefusal } from "@/lib/relaySocket";
import { deviceTabRule, groupDrawn } from "@/lib/restoreSteps";
import {
  WasmKeyBackup,
  address_change_problem,
  address_checking,
  address_used_by,
  key_backup_text,
  key_backup_writer_bytes,
  normalize_server_address,
  server_shown,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface KeyBackupApi {
  /** Whether this browser holds a backup mark (a backup was stored from here). */
  backedUp: boolean;
  /** "Waiting for the passkey..." while a run is on, else "". */
  busy: string;
  /** The last run's sentence, and whether it is an alert. */
  message: { text: string; alert: boolean } | null;
  /** Whether this page can ask for a passkey at all; without one, the no-PRF sentence shows. */
  available: boolean;
  backUp: () => void;
  remove: () => void;
  /** After Leave my devices: deletes the backup on the server (the passkey is asked) and forgets
   * the mark either way, so a later pairing starts without a stale backup. */
  forget: () => void;
  /** Restores this device from the passkey's backup on `server` (a browser without a group). */
  restore: (server: string) => void;
  /** A restore whose record names a plain address (`ux-notes.md` 3.6): the "Change address..."
   * form that asks for the encrypted address, prefilled with the server the record came from;
   * `null` when no restore waits for one. */
  plainRestore: { form: ChangeForm; initial: string; submit: (text: string) => void; cancel: () => void } | null;
}

/** A restore that read a record naming a plain address and waits for the encrypted one. Nothing
 * is written until it completes; the passkey's secret stays in this tab's memory meanwhile. */
interface PlainRestore {
  /** The record, as read. */
  identity: string;
  room: string;
  label: string;
  /** The server the record was read from (where the backup lives). */
  readFrom: string;
  credential: Uint8Array;
  form: ChangeForm;
}

interface GroupRecord {
  server: string;
  room: string;
}

function fromHex(hex: string): Uint8Array {
  const bytes = new Uint8Array(hex.length / 2);
  for (let i = 0; i < bytes.length; i += 1) {
    bytes[i] = Number.parseInt(hex.slice(2 * i, 2 * i + 2), 16);
  }
  return bytes;
}

async function readMark(): Promise<BackupMark | null> {
  const bytes = await browserKeyStore.load(BACKUP_RECORD).catch(() => null);
  return bytes ? (JSON.parse(new TextDecoder().decode(bytes)) as BackupMark) : null;
}

/** Whether this browser made a passkey backup (its own mark; answer A7 of `specs/yccg-cloud` 18). */
export async function ownBackupMarked(): Promise<boolean> {
  return (await readMark()) !== null;
}

function writeMark(mark: BackupMark): Promise<void> {
  return browserKeyStore.save(BACKUP_RECORD, new TextEncoder().encode(JSON.stringify(mark)));
}

/** Keeps the passkey record's write key sealed here and links the record when signed in. */
async function keepWriter(prf: Uint8Array, server: string): Promise<void> {
  const bytes = key_backup_writer_bytes(prf);
  if (bytes.length !== 80) {
    return;
  }
  await saveBackupKeys(bytes).catch(() => undefined);
  await linkStored(server, bytes).catch(() => undefined);
  bytes.fill(0);
}

function failure(outcome: BackupOutcome): string {
  return "text" in outcome ? outcome.text : key_backup_text("failed");
}

/** What the hook reads of a page that has no My devices yet. */
const NO_DEVICES = {
  browser: false,
  view: null,
  deviceName: "",
  restoreGroup: () => Promise.resolve("failed"),
  deviceTab: "mine",
  joining: false,
} as unknown as DevicesApi;

export function useKeyBackup(given: DevicesApi | undefined): KeyBackupApi {
  const devices = given ?? NO_DEVICES;
  const [backedUp, setBackedUp] = useState(false);
  const [busy, setBusy] = useState("");
  const [message, setMessage] = useState<{ text: string; alert: boolean } | null>(null);
  const available = passkeysAvailable();

  useEffect(() => {
    if (devices.browser) {
      void readMark().then((mark) => setBackedUp(mark !== null));
    }
  }, [devices.browser, devices.view?.room]);

  /** Runs `work` once at a time; its answer becomes the message. */
  const run = useCallback(
    (work: () => Promise<{ text: string; alert: boolean }>) => {
      if (busy !== "") {
        return;
      }
      setMessage(null);
      setBusy(key_backup_text("waiting"));
      void work()
        .catch(() => ({ text: key_backup_text("failed"), alert: true }))
        .then((answer) => {
          setBusy("");
          setMessage(answer.text ? answer : null);
        });
    },
    [busy],
  );

  const backUp = useCallback(() => {
    run(async () => {
      const group = await invoke<GroupRecord | null>("read_device_group").catch(() => null);
      const identity = await browserKeyStore.load("identity");
      if (!group || !identity) {
        return { text: key_backup_text("failed"), alert: true };
      }
      // A passkey made for this device before is asked again: same record, no second passkey.
      const mark = await readMark();
      const asked = mark ? await askPasskey(new Uint8Array(mark.credential)) : await makePasskey(devices.deviceName);
      if (asked.kind !== "prf") {
        return { text: key_backup_text(asked.kind), alert: true };
      }
      setBusy(key_backup_text("working"));
      const backup = WasmKeyBackup.write(asked.prf, identity, group.room, group.server, devices.deviceName, sealNonce());
      if (!backup) {
        return { text: key_backup_text("failed"), alert: true };
      }
      const outcome = await runTicketed(group.server, backup);
      if (outcome.kind !== "done") {
        return { text: failure(outcome), alert: true };
      }
      await writeMark({ server: group.server, credential: Array.from(asked.credential) });
      // The write key stays in this browser's key store: the record is listed under the account
      // with no passkey prompt, now and at every signed-in session (criterion 33a).
      await keepWriter(asked.prf, group.server);
      setBackedUp(true);
      return { text: key_backup_text("stored"), alert: false };
    });
  }, [devices.deviceName, run]);

  const remove = useCallback(() => {
    run(async () => {
      const mark = await readMark();
      if (!mark) {
        return { text: "", alert: false };
      }
      const asked = await askPasskey(new Uint8Array(mark.credential));
      if (asked.kind !== "prf") {
        return { text: key_backup_text(asked.kind), alert: true };
      }
      setBusy(key_backup_text("working"));
      const backup = WasmKeyBackup.delete(asked.prf);
      const outcome = backup ? await runTicketed(mark.server, backup) : null;
      // A backup the server no longer has is removed as well.
      if (!outcome || (outcome.kind !== "done" && outcome.kind !== "refused-unknown")) {
        return { text: outcome ? failure(outcome) : key_backup_text("failed"), alert: true };
      }
      await browserKeyStore.remove(BACKUP_RECORD);
      await removeBackupKeys();
      setBackedUp(false);
      return { text: key_backup_text("removed"), alert: false };
    });
  }, [run]);

  const forget = useCallback(() => {
    void (async () => {
      const mark = await readMark();
      if (!mark) {
        return;
      }
      const asked = await askPasskey(new Uint8Array(mark.credential));
      const backup = asked.kind === "prf" ? WasmKeyBackup.delete(asked.prf) : null;
      if (backup) {
        await runTicketed(mark.server, backup);
      }
      await browserKeyStore.remove(BACKUP_RECORD).catch(() => undefined);
      await removeBackupKeys();
      setBackedUp(false);
    })().catch(() => undefined);
  }, []);

  // A removed device's backup holds an identity the group no longer admits: the mark goes.
  useEffect(() => {
    if (devices.browser && devices.view?.removed) {
      void browserKeyStore
        .remove(BACKUP_RECORD)
        .catch(() => undefined)
        .then(() => removeBackupKeys())
        .then(() => setBackedUp(false));
    }
  }, [devices.browser, devices.view?.removed]);

  const { restoreGroup } = devices;
  const [plain, setPlain] = useState<PlainRestore | null>(null);
  const plainRef = useRef<PlainRestore | null>(null);
  const prfRef = useRef<Uint8Array | null>(null);
  const checkingRef = useRef<AbortController | null>(null);
  const shownRef = useRef(false);
  const tabRef = useRef(devices.deviceTab);
  const joiningRef = useRef(false);
  useEffect(() => {
    plainRef.current = plain;
    shownRef.current = groupDrawn(devices.view, devices.joining);
    tabRef.current = devices.deviceTab;
    joiningRef.current = devices.joining === true;
  });
  const endPlain = useCallback(() => {
    checkingRef.current?.abort();
    checkingRef.current = null;
    prfRef.current?.fill(0);
    prfRef.current = null;
    setPlain(null);
  }, []);
  const restore = useCallback(
    (server: string) => {
      if (plainRef.current) {
        return;
      }
      run(async () => {
        const address = normalize_server_address(server);
        // A browser in a group keeps its identity: nothing is overwritten.
        const group = await invoke<GroupRecord | null>("read_device_group").catch(() => null);
        // A tab that does not hold the device lock never restores: "paired already", as for a group
        // that is drawn (UX review b4b pass 8, M1).
        const rule = deviceTabRule({ lock: tabRef.current, stored: group !== null, drawn: shownRef.current, joining: joiningRef.current });
        if (!rule.offered || rule.retry === "paired") {
          return { text: key_backup_text("in-group"), alert: true };
        }
        const asked = await askPasskey();
        if (asked.kind !== "prf") {
          return { text: key_backup_text(asked.kind), alert: true };
        }
        setBusy(key_backup_text("working"));
        const backup = WasmKeyBackup.read(asked.prf);
        const outcome = backup ? await runExchange(address, backup) : null;
        if (!outcome || outcome.kind !== "read" || !("identity" in outcome)) {
          return { text: outcome ? failure(outcome) : key_backup_text("failed"), alert: true };
        }
        // A record that names a plain address is never dialled (R-SYS-015, criterion 128): the
        // restore waits for the encrypted address in the "Change address..." form, nothing is
        // written and the device stays unpaired until it completes.
        if (addressRefusal(outcome.server) !== "") {
          prfRef.current = asked.prf.slice();
          setPlain({
            identity: outcome.identity,
            room: outcome.room,
            label: outcome.label,
            readFrom: address,
            credential: asked.credential,
            form: {
              scope: "group",
              old: server_shown(outcome.server),
              usedBy: address_used_by(true, "[]"),
              checking: "",
              problem: "",
              text: "",
              retry: false,
            },
          });
          return { text: "", alert: false };
        }
        const groupServer = outcome.server;
        // The identity first: the group's join reads it from the store.
        await browserKeyStore.save("identity", fromHex(outcome.identity));
        await writeMark({ server: groupServer, credential: Array.from(asked.credential) });
        await keepWriter(asked.prf, groupServer);
        setBackedUp(true);
        // "Restored" only once the group is attached and stored (UX review b4b pass 4, M1).
        if ((await restoreGroup(groupServer, outcome.room, outcome.label)) !== "joined") {
          return { text: key_backup_text("join-failed"), alert: true };
        }
        return { text: key_backup_text("restored"), alert: false };
      });
    },
    [restoreGroup, run],
  );

  /** "Restore" in the form: the same sequence as "Change address..." (checks, then the same-cloud
   * proof, then the write), with the proof read from the typed server's backup record; the restore
   * then completes as it does for an encrypted record. */
  const submitPlain = useCallback(
    (typed: string) => {
      const pending = plainRef.current;
      const prf = prfRef.current;
      if (!pending || !prf || pending.form.checking !== "") {
        return;
      }
      const controller = new AbortController();
      checkingRef.current = controller;
      const steps: ChangeSteps = {
        old: normalize_server_address(pending.form.old),
        normalize: normalize_server_address,
        refusal: addressRefusal,
        probe: async (address) => {
          setPlain((now) =>
            now ? { ...now, form: { ...now.form, text: typed, problem: "", retry: false, checking: address_checking(server_shown(address)) } } : now,
          );
          const backup = WasmKeyBackup.read(prf);
          return backupProof(backup ? await runExchange(address, backup) : null, pending.room);
        },
        commit: async (address) => {
          try {
            if (tabRef.current !== "mine") {
              return { ok: false, what: "" };
            }
            await browserKeyStore.save("identity", fromHex(pending.identity));
            await writeMark({ server: pending.readFrom, credential: Array.from(pending.credential) });
            await keepWriter(prf, address);
            setBackedUp(true);
            if ((await restoreGroup(address, pending.room, pending.label)) !== "joined") {
              return { ok: false, what: "" };
            }
            return { ok: true };
          } catch {
            return { ok: false, what: "" };
          }
        },
      };
      void changeAddress(typed, steps, controller.signal).then((outcome) => {
        if (checkingRef.current === controller) {
          checkingRef.current = null;
        }
        if (outcome.kind === "done") {
          endPlain();
          setMessage({ text: key_backup_text("restored"), alert: false });
        } else if (outcome.kind === "problem") {
          const problem =
            outcome.problem === "plain"
              ? addressRefusal(normalize_server_address(typed)) || addressTexts().notEncrypted
              : address_change_problem(outcome.problem, outcome.address === "" ? "" : server_shown(outcome.address), "");
          setPlain((now) => (now ? { ...now, form: { ...now.form, text: typed, problem, retry: canRetry(outcome.problem), checking: "" } } : now));
        } else {
          setPlain((now) => (now ? { ...now, form: { ...now.form, checking: "" } } : now));
        }
      });
    },
    [endPlain, restoreGroup],
  );

  return {
    backedUp,
    busy,
    message,
    available,
    backUp,
    remove,
    forget,
    restore,
    plainRestore: plain
      ? { form: plain.form, initial: server_shown(plain.readFrom), submit: submitPlain, cancel: endPlain }
      : null,
  };
}
