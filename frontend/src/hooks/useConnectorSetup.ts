// The setup form of a connector that runs, on another computer (`specs/crx6-connector-three-ways`
// slice 1) or on this one (`specs/0177` criterion 58): the connector's setup read through the host,
// a draft of the maker's changes, Apply and Cancel. The host holds the key and the token and
// decides what the form is; this hook keeps the draft.
import { useSeedKey } from "@/hooks/useSeedKey";
import { useCallback, useEffect, useRef, useState } from "react";

import { linkStore } from "@/hooks/useLinkEntry";
import {
  DEFAULT_FORM,
  type Form,
  type HostSettings,
  type Issue,
  type MachineKind,
  formOf,
  formsDiffer,
  hostOf,
  issueOf,
} from "@/lib/connectorLaunch";
import {
  type MaintenanceInfo,
  type DeviceOffer,
  type SetupAnswer,
  type SetupRead,
  type SetupView,
  applyCause,
  failureShown,
  failureText,
  fieldIssue,
  freshForm,
  frozenFrom,
  mergeDraft,
  readFailureText,
  slotText,
  windowClosedOf,
} from "@/lib/connectorSetup";
import { announceApplied, followApplies } from "@/lib/connectorApplied";
import { applyLocalSetup, readLocalSetup } from "@/lib/connectorLocalSetup";
import { movedDraft } from "@/lib/connectorDraft";
import { THIS_KEY, connectorKey } from "@/lib/connectorViews";
import type { JobState } from "@/lib/connectorText";
import { invoke } from "@/platform/host";
import { connector_apply_wait } from "@/wasm-bindings/curvyo_editor_wasm.js";

const NO_DEVICES: DeviceOffer = { ports: [], taken: [] };
const failed = (): SetupAnswer => ({ kind: "failed", error: { kind: "other", message: "Connector error" } });

/** What of the draft an answer replaces: all of it, the machine's rows, or only untouched rows. */
type Replace = "all" | "machine" | "untouched";

interface Params {
  profileId: string;
  /** The machine the profile holds: another one starts the form over. */
  machineId: string | null;
  unbound?: boolean;
  profileName: string;
  address: string;
  /** The connector runs on this computer: it is reached on the port it uses now. */
  here?: boolean;
  /** The connector has several machines, so a cause names "this machine". */
  several?: boolean;
  /** The profile is paired (the form reads the setup) or the connector is in maintenance mode. */
  paired: boolean;
  maintenance: MaintenanceInfo | null;
  /** What the machine does, for the causes that grey Apply. */
  state: JobState | null;
  linkLost: boolean;
  /** Counts the Test presses that reached the connector: the setup is read again at each. */
  tested: number;
  /** The kind a fresh form takes from the machine's family. */
  kind: MachineKind;
  /** After a first setup: the link is read again and the focus goes on. */
  onConfigured?: () => void;
  /** After an Apply that was taken. */
  onApplied?: () => void;
}

export interface ConnectorSetupModel {
  /** What the host says the form is; `null` before the first answer. */
  view: SetupView | null;
  /** Why the setup could not be read. */
  readFailure: string | null;
  form: Form;
  setForm: (next: Form) => void;
  devices: DeviceOffer;
  /** The id of the machine the form was read for; "" while it is not known. */
  machine: string;
  detecting: boolean;
  detect: () => void;
  /** The link to the connector is lost. */
  linkLost: boolean;
  firstSetup: boolean;
  slot: string;
  changed: boolean;
  applying: boolean;
  /** Test answered with the setup window already closed: the form is read-only (UX notes 13.3). */
  windowClosed: boolean;
  /** Why Apply is greyed, `null` when it is not. */
  cause: string | null;
  failure: string | null;
  /** The row the refused field belongs to, marked invalid. */
  failedIssue: Issue | null;
  setRefused: (issue: Issue, refused: boolean) => void;
  /** How the press ended; `null` when nothing was sent. */
  /** `settled`: the change was refused and the form no longer differs from the connector's values. */
  apply: () => Promise<SetupAnswer["kind"] | "settled" | null>;
  cancel: () => void;
}

/** The id of the machine that was read. */
function machineOf(from: SetupRead | null): string | null {
  const machine = from?.machine as { id?: string } | undefined;
  return machine?.id ?? null;
}

export function useConnectorSetup(params: Params): ConnectorSetupModel {
  const { profileId, machineId, unbound = false, profileName, address, here = false, several = false, paired, maintenance, state, linkLost, tested, kind, onConfigured, onApplied } = params;
  const [view, setView] = useState<SetupView | null>(null);
  const [readFailure, setReadFailure] = useState<string | null>(null);
  const [baseline, setBaseline] = useState<Form | null>(null);
  const [form, setFormState] = useState<Form>(DEFAULT_FORM);
  const [devices, setDevices] = useState<DeviceOffer>(NO_DEVICES);
  const [detecting, setDetecting] = useState(false);
  const [applying, setApplying] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [failedIssue, setFailedIssue] = useState<Issue | null>(null);
  const [refusedKeys, setRefusedKeys] = useState<ReadonlySet<Issue>>(new Set());
  const seedKey = useSeedKey(machineId, unbound);
  const machineRef = useRef(machineId);
  machineRef.current = machineId;
  const formRef = useRef(form);
  /** What the host read for the form shown, for its Apply. */
  const fromRef = useRef<SetupRead | null>(null);
  const baselineRef = useRef<Form | null>(baseline);
  baselineRef.current = baseline;

  const setForm = useCallback((next: Form) => {
    formRef.current = next;
    setFormState(next);
    setFailure(null);
    setFailedIssue(null);
  }, []);

  const showAnswer = useCallback((answer: SetupAnswer, replace: Replace) => {
    if (answer.kind !== "shown") return false;
    setView(answer.view);
    setReadFailure(null);
    if (answer.view.kind === "form" || answer.view.kind === "fixed") {
      const next = formOf(answer.view.settings);
      fromRef.current = answer.view.from;
      setDevices(answer.view.kind === "form" ? { ports: answer.view.ports, taken: answer.view.taken } : NO_DEVICES);
      const old = baselineRef.current;
      setBaseline(next);
      // A draft is merged row by row: a row the maker has not touched takes the connector's value.
      const draft = formRef.current;
      const merged = replace === "all" || old === null ? next : replace === "machine" ? movedDraft(draft, old, next) : mergeDraft(draft, old, next);
      const shown = answer.view.kind === "fixed" ? frozenFrom(merged, next) : merged;
      formRef.current = shown;
      setFormState(shown);
    }
    return true;
  }, []);

  const read = useCallback(
    async (replace: Replace) => {
      const asked = machineRef.current;
      const answer = await (here ? readLocalSetup(profileId) : invoke<SetupAnswer>("connector_setup_read", { profileId, address })).catch(failed);
      // An answer for a machine the profile has left says nothing about the one it holds.
      if (asked !== null && asked !== machineRef.current) return;
      if (!showAnswer(answer, replace)) setReadFailure(readFailureText(answer));
    },
    [profileId, address, here, showAnswer],
  );

  // Another form of this connector applied: its values are taken, a draft stays. So the next
  // Apply here is not refused as changed meanwhile.
  const key = here ? THIS_KEY : connectorKey({ address, room: "" });
  const reread = useCallback(() => void read("untouched"), [read]);
  useEffect(() => (paired ? followApplies(key, reread) : undefined), [paired, key, reread]);

  // A paired connector: the form is its setup. A connector in maintenance mode: a fresh form.
  useEffect(() => {
    if (paired) {
      // Another machine picked: its rows are read, what was typed for the connector stays.
      void read("machine");
      return undefined;
    }
    if (maintenance !== null) {
      const fresh = freshForm({ ...DEFAULT_FORM, machineKind: kind }, profileName);
      setView({ kind: "form", settings: hostOf({ ...fresh, controller: "fake" }, true) as HostSettings, from: null, ports: maintenance.ports, taken: [] });
      setDevices({ ports: maintenance.ports, taken: [] });
      setBaseline(fresh);
      formRef.current = fresh;
      setFormState(fresh);
      setReadFailure(null);
    } else {
      setView(null);
      setBaseline(null);
    }
    return undefined;
    // The fresh form is made once per reached connector, not on every ports change.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [paired, maintenance !== null, profileId, seedKey, address]);

  // The link came back after it was lost: the connector's setup is read again, a draft stays.
  const wasLost = useRef(false);
  useEffect(() => {
    if (wasLost.current && !linkLost && paired) void read("untouched");
    wasLost.current = linkLost;
  }, [linkLost, paired, read]);

  // A successful Test connection: the setup is read again, the draft stays.
  const seenTests = useRef(tested);
  useEffect(() => {
    if (tested !== seenTests.current && paired) void read("untouched");
    seenTests.current = tested;
  }, [tested, paired, read]);

  const detect = useCallback(() => {
    setDetecting(true);
    const done = () => setDetecting(false);
    if (paired) {
      void read("untouched").finally(done);
    } else {
      void linkStore.read(profileId, address).finally(done);
    }
  }, [paired, read, profileId, address]);

  useEffect(() => {
    if (!paired && maintenance !== null) setDevices({ ports: maintenance.ports, taken: [] });
  }, [paired, maintenance]);

  const setRefused = useCallback((issue: Issue, refused: boolean) => {
    setRefusedKeys((old) => {
      if (old.has(issue) === refused) return old;
      const next = new Set(old);
      if (refused) next.add(issue);
      else next.delete(issue);
      return next;
    });
  }, []);

  const apply = useCallback(async () => {
    const settings = hostOf(formRef.current, true);
    if (settings === null || applying) return null;
    setApplying(true);
    setFailure(null);
    setFailedIssue(null);
    const from = fromRef.current;
    const answer = await (
      !paired
        ? invoke<SetupAnswer>("connector_setup_first", { profileId, profileName, address, settings })
        : here && from !== null
          ? applyLocalSetup(profileId, from, settings)
          : invoke<SetupAnswer>("connector_setup_apply", { profileId, address, from, settings })
    ).catch(failed);
    setApplying(false);
    const before = baselineRef.current?.name;
    if (showAnswer(answer, "all")) {
      announceApplied(key, reread);
      onApplied?.();
      if (!paired) onConfigured?.();
      else if (answer.kind === "shown" && (answer.view.kind === "form" || answer.view.kind === "fixed") && answer.view.settings.name !== before) {
        // The trust block shows the connector's name: it is read again, as after a first setup.
        void linkStore.reread(profileId, address);
      }
      return answer.kind;
    }
    setFailure(failureText(answer));
    setFailedIssue(answer.kind === "refused" ? fieldIssue(answer.field) : null);
    // The role changed under the form, or the mark was set at the connector: the form is read
    // again, a member view or the frozen rows replace the fields and the draft of the rest stays.
    if (answer.kind === "ownerRequired") void read("all");
    else if (answer.kind === "changed") await read("untouched");
    else if (answer.kind === "refused") {
      await read("untouched");
      // Apply stays only while the form still differs; otherwise it unmounts and the focus moves on.
      const base = baselineRef.current;
      return base !== null && formsDiffer(formRef.current, base) ? "refused" : "settled";
    }
    return answer.kind;
  }, [applying, paired, here, profileId, profileName, address, showAnswer, onConfigured, onApplied, read, key, reread]);

  const cancel = useCallback(() => {
    const base = baselineRef.current;
    if (base === null) return;
    formRef.current = base;
    setFormState(base);
    setFailure(null);
    setFailedIssue(null);
  }, []);

  const firstSetup = !paired;
  const changed = baseline !== null && formsDiffer(form, baseline);
  const issue = [...refusedKeys][0] ?? issueOf(form, true);
  const windowClosed = !paired && windowClosedOf(maintenance);
  const from = view?.kind === "form" || view?.kind === "fixed" ? view.from : null;
  // Only a change of the machine's rows waits for its job; which change that is, the core says.
  const wait =
    from === null || state === null || !changed
      ? ""
      : connector_apply_wait(JSON.stringify(from), JSON.stringify(hostOf(form.controller === "none" ? { ...form, controller: "fake" } : form, true)), JSON.stringify(state), several);
  return {
    view,
    readFailure,
    form,
    setForm,
    devices,
    machine: machineOf(from) ?? machineId ?? "",
    detecting,
    detect,
    linkLost,
    firstSetup,
    slot: slotText({ maintenance: firstSetup, changed }),
    changed,
    applying,
    windowClosed,
    cause: applyCause({ issue, wait, linkLost, windowClosed }),
    failure: failureShown(failure, windowClosed),
    failedIssue,
    setRefused,
    apply,
    cancel,
  };
}
