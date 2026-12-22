// New workspace in the browser (`specs/yccg-cloud` c1 criterion 44, `ux-notes.md` 18.4 and 18.5):
// the form's state around `NewWorkspaceAttempt`, whose steps are in `lib/newWorkspaceFlow.ts`.
// This file only carries the effects of one attempt: the wasm calls and the host's commands.

import { useCallback, useEffect, useRef, useState } from "react";

import type { ProjectApi } from "@/hooks/useProject";
import type { WorkspaceApi } from "@/hooks/useWorkspace";
import { ownBackupMarked } from "@/hooks/useKeyBackup";
import { DOCUMENT_FILE, newWorkspaceEffects } from "@/hooks/newWorkspaceEffects";
import type { BackgroundWorkspace } from "@/lib/backgroundWorkspace";
import { wasmLoaded } from "@/lib/wasmState";
import {
  createBlocked,
  focusAfterOpen,
  keysStepShown,
  keysStepStays,
  nameProblem,
  newWorkspaceReason,
} from "@/lib/cloudList";
import { cancelStep } from "@/lib/cancelStep";
import { noGroupReason } from "@/lib/startHere";
import { NewWorkspaceAttempt, type NotMadeReason } from "@/lib/newWorkspaceFlow";
import type { CloudGroupApi } from "@/lib/devicesApi";
import {
  cloud_list_free_name,
  cloud_list_name_refusal,
  cloud_list_name_taken,
  cloud_list_not_deleted,
  cloud_list_not_made,
  cloud_list_text,
  devices_browser_text,
  devices_text,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The keys step was shown for this group on this browser (never synced). */
const KEYS_STEP_KEY = "curvyo.cloud-keys-step.";

function storedFlag(key: string): boolean {
  try {
    return window.localStorage.getItem(key) === "1";
  } catch {
    return false;
  }
}

function storeFlag(key: string) {
  try {
    window.localStorage.setItem(key, "1");
  } catch {
    // A refused write shows the step once more at most.
  }
}

export interface NewWorkspaceApi {
  /** The form is open under the heading. */
  open: boolean;
  /** Why the heading button is greyed, empty when it may run. */
  reason: string;
  name: string;
  setName: (text: string) => void;
  /** The field's refusal, empty when the name is fine. */
  refusal: string;
  phase: "form" | "making" | "not-made" | "keys" | "cancelling";
  /** "Box job was not made: ..." under the buttons, or empty. */
  alert: string;
  /** The keys step is shown in the form's box: why Make a recovery code is greyed, or "". */
  keysGrey: string;
  press: () => void;
  /** Create: `keyboard` when Enter or a key press ran it (the focus goes to the tree then). */
  create: (keyboard: boolean) => void;
  /** Cancel: the focus goes back to New workspace (`heading`, Escape or a key press), to the
   * canvas (a mouse press) or stays (`none`: another form opens). */
  cancel: (focus: "heading" | "canvas" | "none") => void;
  makeCode: () => void;
  notNow: () => void;
}

export interface NewWorkspaceDeps {
  cloud: CloudGroupApi;
  /** The names of this cloud's workspaces, for the free name and "exists". */
  taken: () => string[];
  project: ProjectApi;
  workspace: WorkspaceApi;
  /** This tab does not hold the browser's device lock. */
  otherTab: boolean;
  signedIn: boolean;
  /** "Press Start in this browser ..." or "Press Restore my devices ..." while the Account block
   * shows that control, else `""`. */
  startFirst: string;
  /** Shows the Share tab and opens Make a recovery code. */
  showRecoveryCode: () => void;
  /** Why Make a recovery code is greyed now (17.3), empty when it is not. */
  recoveryReason: string;
  /** The group's room id, for the keys step's flag. */
  room: string;
  /** A mouse press's focus goes to the canvas. */
  returnFocus: () => void;
  /** The keyboard goes to the tree row of the open document. */
  focusOpenRow: () => void;
  /** The keyboard goes back to the New workspace button. */
  focusHeading: () => void;
  /** The keyboard goes to Create (a cancelled check, a making that did not finish). */
  focusCreate: () => void;
}

export function useNewWorkspace(deps: NewWorkspaceDeps): NewWorkspaceApi {
  const depsRef = useRef(deps);
  useEffect(() => {
    depsRef.current = deps;
  });
  const [open, setOpen] = useState(false);
  const [name, setNameState] = useState("");
  const [refusal, setRefusal] = useState("");
  const [phase, setPhase] = useState<NewWorkspaceApi["phase"]>("form");
  const [alert, setAlert] = useState("");
  const attemptRef = useRef<NewWorkspaceAttempt | null>(null);
  const attemptName = useRef("");
  const runnerRef = useRef<BackgroundWorkspace | null>(null);
  const busyRef = useRef(false);
  /** The making was started by a key (Enter): the focus goes to the tree when it is done. */
  const keyboardRef = useRef(false);
  const [ownBackup, setOwnBackup] = useState(false);

  const reason = reasonOf(deps);

  const reset = useCallback(() => {
    attemptRef.current = null;
    runnerRef.current = null;
    setOpen(false);
    setPhase("form");
    setAlert("");
    setRefusal("");
  }, []);

  /** The effects of one attempt (`hooks/newWorkspaceEffects.ts`). */
  const effects = useCallback(
    () => newWorkspaceEffects({ cloud: () => depsRef.current.cloud, name: () => attemptName.current, runner: runnerRef }),
    [],
  );

  /** The made workspace is open (the switch opened it): the keys step, or the focus. */
  const finishDone = useCallback(async () => {
    const dep = depsRef.current;
    const known = dep.cloud.otherKeyHolder();
    const backup = await ownBackupMarked();
    setOwnBackup(backup);
    if (keysStepShown(known, backup, storedFlag(KEYS_STEP_KEY + dep.room))) {
      storeFlag(KEYS_STEP_KEY + dep.room);
      setPhase("keys");
      return;
    }
    reset();
    if (focusAfterOpen(keyboardRef.current) === "tree-row") {
      dep.focusOpenRow();
    } else {
      dep.returnFocus();
    }
  }, [reset]);

  /** One run of the attempt: the made workspace's id, `null` when it was not made (the form says
   * why) or was cancelled meanwhile. */
  const run = useCallback(async (): Promise<string | null> => {
    const attempt = attemptRef.current;
    if (!attempt || busyRef.current) {
      return null;
    }
    busyRef.current = true;
    setPhase("making");
    setAlert("");
    try {
      const result = await attempt.run().catch((): { kind: "not-made"; reason: NotMadeReason } => ({ kind: "not-made", reason: "refused" }));
      if (attemptRef.current !== attempt) {
        // Cancelled meanwhile: Cancel owns the form now.
        return null;
      }
      if (result.kind === "made") {
        return result.workspace;
      }
      setAlert(cloud_list_not_made(attemptName.current, result.reason));
      setPhase("not-made");
      return null;
    } finally {
      busyRef.current = false;
    }
  }, []);

  const create = useCallback(
    (keyboard: boolean) => {
      const dep = depsRef.current;
      if (busyRef.current || createBlocked(reasonOf(dep), devices_text("not-connected"), attemptRef.current !== null)) {
        return;
      }
      keyboardRef.current = keyboard;
      const taken = JSON.stringify(dep.taken());
      const problem = nameProblem(cloud_list_name_refusal(name), cloud_list_name_taken(name, taken), cloud_list_text("workspace-exists"));
      setRefusal(problem);
      if (problem !== "") {
        return;
      }
      // One switch (`lib/workspaceSwitch.ts`): the unsaved-changes question comes first and once
      // (`unsavedCheckBefore`), then the making, then the made workspace opens; a save during the
      // making saves the old project before it is let go. A retry asks nothing again.
      let started = false;
      let made = false;
      const making = async () => {
        started = true;
        if (!attemptRef.current) {
          attemptName.current = name.trim();
          attemptRef.current = new NewWorkspaceAttempt(effects(), name.trim());
        }
        const id = await run();
        made = id !== null;
        return id === null ? null : { id, path: [DOCUMENT_FILE] };
      };
      void dep.workspace.switcher.make(making).then((outcome) => {
        if (outcome === true || made) {
          void finishDone();
        } else if (!started) {
          // The question was cancelled, or another switch runs: the form stays.
          dep.focusCreate();
        }
      });
    },
    [effects, finishDone, name, run],
  );

  const phaseRef = useRef<NewWorkspaceApi["phase"]>("form");
  useEffect(() => {
    phaseRef.current = phase;
  });

  const cancel = useCallback((focus: "heading" | "canvas" | "none") => {
    const attempt = attemptRef.current;
    const step = cancelStep(phaseRef.current, attempt !== null);
    if (step === "ignore") {
      return;
    }
    if (step === "wait") {
      // The room's deletion can take long (the link may be down): say so at once.
      setPhase("cancelling");
    }
    attemptRef.current = null;
    void (async () => {
      const result = (await attempt?.cancel()) ?? "clean";
      if (result === "kept" && attempt) {
        // The room could not be deleted now (R1): one line says so; a second Cancel closes.
        runnerRef.current = null;
        setAlert(cloud_list_not_deleted(attempt.name));
        setPhase("not-made");
        return;
      }
      reset();
      if (focus === "heading") {
        depsRef.current.focusHeading();
      } else if (focus === "canvas") {
        depsRef.current.returnFocus();
      }
    })();
  }, [reset]);

  const press = useCallback(() => {
    const dep = depsRef.current;
    if (reasonOf(dep) !== "") {
      return;
    }
    setNameState(cloud_list_free_name(cloud_list_text("untitled"), JSON.stringify(dep.taken())));
    setRefusal("");
    setOpen(true);
    setPhase("form");
  }, []);

  // The keys step leaves by itself when another key holder appears meanwhile (18.5).
  const staying = phase !== "keys" || keysStepStays(deps.cloud.otherKeyHolder(), ownBackup);

  return {
    open: open && staying,
    reason,
    name,
    setName: (text) => {
      setNameState(text);
      setRefusal("");
    },
    refusal,
    phase,
    alert,
    keysGrey: phase === "keys" ? deps.recoveryReason : "",
    press,
    create,
    cancel,
    makeCode: () => {
      if (deps.recoveryReason !== "") {
        return;
      }
      reset();
      deps.showRecoveryCode();
    },
    notNow: () => {
      // Where Done puts the focus (18.5): the tree row after a key press, else the canvas.
      reset();
      if (focusAfterOpen(keyboardRef.current) === "tree-row") {
        requestAnimationFrame(() => depsRef.current.focusOpenRow());
      } else {
        deps.returnFocus();
      }
    },
  };
}

/** Why New workspace is greyed for `dep`, empty when it may run. */
function reasonOf(dep: NewWorkspaceDeps): string {
  // The words are the module's; before it is loaded no form shows, so nothing is greyed yet.
  if (!wasmLoaded()) {
    return "";
  }
  return newWorkspaceReason({
    inGroup: dep.cloud.server !== "" && dep.cloud.group() !== null,
    cannotStart: noGroupReason(dep.startFirst !== "", dep.startFirst, devices_browser_text("cannot-start")),
    block: dep.cloud.newWorkspaceBlock(dep.otherTab, dep.signedIn),
    otherTab: dep.otherTab,
    otherTabText: devices_browser_text("other-tab"),
  });
}
