// The group's recovery code in the page (`specs/yccg-cloud` criteria 31 to 33, ux-notes 17.2,
// 17.3): the Recovery code row, Make, New and Remove, and Leave on the last device taking the code
// out first. The code is drawn in wasm (`WasmRecoveryMake`), shown in step 1 and typed again in
// step 2; nothing is written before Save, and a closed form drops it. It lives in the wasm object
// and, while step 1 shows it, in this hook's state as one string (see the security document 5.5).

import { useCallback, useEffect, useRef, useState } from "react";

import { addressTexts } from "@/hooks/useAddressChange";
import type { DevicesView, RecoveryRow } from "@/lib/devicesApi";
import { runTicketed } from "@/lib/backupLinks";
import { regrouped } from "@/lib/recoveryCodeField";
import { wasmLoaded } from "@/lib/editorSession";
import {
  type MakeForm,
  type MakePlace,
  endSave,
  escapeMake,
  makeReason,
  openMake,
  startSave,
  toStep1,
  toStep2,
  typed as withTyped,
} from "@/lib/recoveryCode";
import { isTauri, invoke } from "@/platform/host";
import { settleStep } from "@/lib/leaveRoute";
import {
  WasmRecoveryMake,
  type WasmDeviceGroup,
  recovery_code_file,
  recovery_code_file_name,
  recovery_code_not_saved,
  recovery_code_text,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

/** How long a save may take before it counts as not answered (ms). */
const SAVE_MS = 30_000;
/** How long Leave waits for the code's removal to reach the relay (ms). */
const SETTLE_MS = 8_000;
const COPIED_MS = 2_000;

export interface RecoveryApi {
  /** The rows under the device list: none, or one per code (two when two devices made one at once). */
  rows: RecoveryRow[];
  /** Why Make and New are greyed, or `""`. */
  reason: string;
  /** The form, or `null` while it is closed. */
  form: MakeForm | null;
  /** The code is being removed (Remove, or Leave on the last device). */
  removing: boolean;
  /** The removal is Leave's: the device leaves after it. */
  leaving: boolean;
  /** Remove refused, as a line under the row; `""` when none. */
  alert: string;
  /** Leave could not remove the code, as a line under the own row; `""` when none. */
  leaveAlert: string;
  /** Opens the form in My devices or in the Account block; `false` when it cannot open now. */
  open: (where?: MakePlace) => boolean;
  cancel: () => void;
  next: () => void;
  back: () => void;
  /** The step 2 field changed: its text and caret, regrouped where the person types. */
  setTyped: (text: string, caret: number) => void;
  save: () => void;
  copy: () => void;
  saveFile: () => void;
  remove: () => void;
  /** Leave on the last device: the code leaves first. `""` to go on leaving, else why not. */
  removeBeforeLeave: () => Promise<string>;
}

function random(length: number): Uint8Array {
  const bytes = new Uint8Array(length);
  crypto.getRandomValues(bytes);
  return bytes;
}

export function useRecoveryCode(deps: {
  group: () => WasmDeviceGroup | null;
  drain: () => void;
  view: DevicesView | null;
  plainGroup: boolean;
}): RecoveryApi {
  const { group, drain, view, plainGroup } = deps;
  const [form, setForm] = useState<MakeForm | null>(null);
  const [removing, setRemoving] = useState(false);
  const [alert, setAlert] = useState("");
  const [leaving, setLeaving] = useState(false);
  const [leaveAlert, setLeaveAlert] = useState("");
  const makeRef = useRef<WasmRecoveryMake | null>(null);
  const formRef = useRef<MakeForm | null>(null);
  useEffect(() => {
    formRef.current = form;
  });

  const close = useCallback(() => {
    makeRef.current?.free();
    makeRef.current = null;
    setForm(null);
  }, []);
  // A group that is gone (left, removed) drops the code too.
  const inGroup = view !== null && !view.removed;
  useEffect(() => {
    if (!inGroup && formRef.current) {
      close();
    }
  }, [inGroup, close]);
  // The form never survives the hook (a closed tab drops it with the page).
  useEffect(() => () => makeRef.current?.free(), []);

  // The page renders once before the wasm module is ready; the words follow on the next render.
  const reason = !wasmLoaded()
    ? ""
    : view
      ? makeReason(
        {
          plainGroup,
          online: view.online,
          access: view.access ? { kind: view.access.kind, reason: view.access.state } : null,
          frozen: view.frozen === true,
        },
        {
          useWss: addressTexts().useWss,
          signIn: recovery_code_text("sign-in"),
          frozen: recovery_code_text("frozen"),
          notConnected: recovery_code_text("not-connected"),
        },
      )
      : recovery_code_text("not-connected");

  const open = useCallback((where: MakePlace = "devices"): boolean => {
    const g = group();
    if (!g || reason !== "" || formRef.current || g.recovery_refusal() !== "") {
      return false;
    }
    makeRef.current?.free();
    const made = WasmRecoveryMake.open(g, random(16));
    if (!made) {
      return false;
    }
    makeRef.current = made;
    setAlert("");
    setForm(openMake(made.grouped(), made.replaces(), where));
    return true;
  }, [group, reason]);

  const deleteQueued = useCallback(async (g: WasmDeviceGroup) => {
    for (let record = g.take_record_delete(); record; record = g.take_record_delete()) {
      // A record that stays is only a record nobody can open the code of; the next New or Remove
      // does not know it, so it is a debt entry, not an alert.
      await runTicketed(g.server(), record).catch(() => undefined);
    }
  }, []);

  const save = useCallback(() => {
    const g = group();
    const made = makeRef.current;
    const current = formRef.current;
    if (!g || !made || !current) {
      return;
    }
    const started = startSave(current, made.matches(current.typed), recovery_code_text("no-match"));
    setForm(started.form);
    if (!started.go) {
      return;
    }
    void (async () => {
      let ok = false;
      let timeout = false;
      try {
        const nonce = random(24);
        const put = made.record_put(g, nonce);
        const outcome = put
          ? await Promise.race([
              runTicketed(g.server(), put),
              new Promise<{ kind: string }>((resolve) => window.setTimeout(() => resolve({ kind: "timeout" }), SAVE_MS)),
            ])
          : { kind: "failed" };
        timeout = outcome.kind === "timeout";
        if (outcome.kind === "done") {
          // The record first, then the member and its entry; New takes the old code out last.
          if (made.admit(g, Date.now()) === "") {
            drain();
            if (made.replaces()) {
              made.remove_old(g);
              drain();
            }
            ok = true;
          }
        }
      } catch {
        ok = false;
      }
      if (ok) {
        // The new record joins the account at once when this browser is signed in.
        void deleteQueued(g);
        const next = endSave(formRef.current ?? started.form, true, "");
        makeRef.current?.free();
        makeRef.current = null;
        setForm(next);
        return;
      }
      setForm((now) => (now ? endSave(now, false, recovery_code_not_saved(timeout)) : now));
    })();
  }, [deleteQueued, drain, group]);

  const remove = useCallback(() => {
    const g = group();
    if (!g) {
      return;
    }
    setAlert("");
    setRemoving(true);
    const refusal = g.recovery_remove();
    drain();
    if (refusal !== "") {
      setRemoving(false);
      setAlert(refusal);
      return;
    }
    void deleteQueued(g).then(() => setRemoving(false));
  }, [deleteQueued, drain, group]);

  const removeBeforeLeave = useCallback(async (): Promise<string> => {
    const g = group();
    setLeaveAlert("");
    if (!g || g.recovery_record_count() === 0) {
      return "";
    }
    setLeaving(true);
    setRemoving(true);
    const refused = (text: string) => {
      setRemoving(false);
      setLeaving(false);
      setLeaveAlert(text);
      return text;
    };
    const refusal = g.recovery_remove_before_leave();
    drain();
    if (refusal !== "") {
      return refused(refusal);
    }
    const started = Date.now();
    const look = () =>
      settleStep({ settled: g.recovery_settled(), gone: g.deleted() || g.removed(), elapsedMs: Date.now() - started, limitMs: SETTLE_MS });
    let step = look();
    while (step === "wait") {
      await new Promise((resolve) => window.setTimeout(resolve, 100));
      step = look();
    }
    if (step === "gone") {
      // The room was deleted meanwhile: nothing will be acknowledged and no record can be told; the
      // Leave goes on and forgets the group here (pass 5, M2).
      setRemoving(false);
      setLeaving(false);
      return "";
    }
    if (step === "fail") {
      return refused(recovery_code_text("leave-failed"));
    }
    await deleteQueued(g);
    setRemoving(false);
    setLeaving(false);
    return "";
  }, [deleteQueued, drain, group]);

  const copy = useCallback(() => {
    const current = formRef.current;
    if (!current || current.code === "") {
      return;
    }
    // The OS clipboard keeps it until something else is copied; the security document 5.5 says so.
    void navigator.clipboard
      ?.writeText(current.code)
      .then(() => {
        setForm((now) => (now ? { ...now, copied: true } : now));
        window.setTimeout(() => setForm((now) => (now ? { ...now, copied: false } : now)), COPIED_MS);
      })
      .catch(() => undefined);
  }, []);

  const saveFile = useCallback(() => {
    const g = group();
    const current = formRef.current;
    if (!g || !current || current.code === "") {
      return;
    }
    const text = recovery_code_file(g.server(), current.code, Date.now(), -new Date().getTimezoneOffset());
    const name = recovery_code_file_name(g.server());
    if (isTauri) {
      void invoke("save_recovery_code_file", { name, text }).catch(() => undefined);
      return;
    }
    const url = URL.createObjectURL(new Blob([text], { type: "text/plain;charset=utf-8" }));
    const link = document.createElement("a");
    link.href = url;
    link.download = name;
    link.click();
    URL.revokeObjectURL(url);
  }, [group]);

  return {
    rows: view?.recovery ?? [],
    reason,
    form,
    removing,
    leaving,
    alert,
    leaveAlert,
    open,
    cancel: close,
    next: () => setForm((now) => (now ? toStep2(now) : now)),
    back: () => setForm((now) => (now ? toStep1(now) : now)),
    setTyped: (text, caret) =>
      setForm((now) => {
        if (!now) {
          return now;
        }
        const shown = regrouped(text, caret);
        return withTyped(now, shown.text, shown.caret);
      }),
    save,
    copy,
    saveFile,
    remove,
    removeBeforeLeave,
  };
}

export { escapeMake };
