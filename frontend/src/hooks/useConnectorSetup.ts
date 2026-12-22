// The setup form of a connector on another computer (`specs/crx6-connector-three-ways` slice 1): the
// connector's setup read through the host, a draft of the maker's changes, Apply and Cancel. The
// host holds the key and the token and decides what the form is; this hook keeps the draft.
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
  type SetupAnswer,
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
import { invoke } from "@/platform/host";

interface Params {
  profileId: string;
  profileName: string;
  address: string;
  /** The profile is paired (the form reads the setup) or the connector is in maintenance mode. */
  paired: boolean;
  maintenance: MaintenanceInfo | null;
  /** The name of the connector job state, for the causes that grey Apply. */
  stateName: string;
  linkLost: boolean;
  /** Counts the Test presses that reached the connector: the setup is read again at each. */
  tested: number;
  /** The kind a fresh form takes from the machine's family. */
  kind: MachineKind;
  /** After a first setup: the link is read again and the focus goes on. */
  onConfigured: () => void;
}

export interface ConnectorSetupModel {
  /** What the host says the form is; `null` before the first answer. */
  view: SetupView | null;
  /** Why the setup could not be read. */
  readFailure: string | null;
  form: Form;
  setForm: (next: Form) => void;
  ports: string[];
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

export function useConnectorSetup(params: Params): ConnectorSetupModel {
  const { profileId, profileName, address, paired, maintenance, stateName, linkLost, tested, kind, onConfigured } = params;
  const [view, setView] = useState<SetupView | null>(null);
  const [readFailure, setReadFailure] = useState<string | null>(null);
  const [baseline, setBaseline] = useState<Form | null>(null);
  const [form, setFormState] = useState<Form>(DEFAULT_FORM);
  const [ports, setPorts] = useState<string[]>([]);
  const [detecting, setDetecting] = useState(false);
  const [applying, setApplying] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [failedIssue, setFailedIssue] = useState<Issue | null>(null);
  const [refusedKeys, setRefusedKeys] = useState<ReadonlySet<Issue>>(new Set());
  const formRef = useRef(form);
  const baselineRef = useRef<Form | null>(baseline);
  baselineRef.current = baseline;

  const setForm = useCallback((next: Form) => {
    formRef.current = next;
    setFormState(next);
    setFailure(null);
    setFailedIssue(null);
  }, []);

  const showAnswer = useCallback((answer: SetupAnswer, replaceDraft: boolean) => {
    if (answer.kind !== "shown") return false;
    setView(answer.view);
    setReadFailure(null);
    if (answer.view.kind === "form" || answer.view.kind === "fixed") {
      const next = formOf(answer.view.settings);
      setPorts(answer.view.kind === "form" ? answer.view.ports : []);
      const old = baselineRef.current;
      setBaseline(next);
      // A draft is merged row by row: a row the maker has not touched takes the connector's value.
      const merged = replaceDraft || old === null ? next : mergeDraft(formRef.current, old, next);
      const shown = answer.view.kind === "fixed" ? frozenFrom(merged, next) : merged;
      formRef.current = shown;
      setFormState(shown);
    }
    return true;
  }, []);

  const read = useCallback(
    async (replaceDraft: boolean) => {
      const answer = await invoke<SetupAnswer>("connector_setup_read", { profileId, address }).catch(
        (): SetupAnswer => ({ kind: "failed", error: { kind: "other", message: "Connector error" } }),
      );
      if (!showAnswer(answer, replaceDraft)) setReadFailure(readFailureText(answer));
    },
    [profileId, address, showAnswer],
  );

  // A paired connector: the form is its setup. A connector in maintenance mode: a fresh form.
  useEffect(() => {
    if (paired) {
      void read(true);
      return undefined;
    }
    if (maintenance !== null) {
      const fresh = freshForm({ ...DEFAULT_FORM, machineKind: kind }, profileName);
      setView({ kind: "form", settings: hostOf({ ...fresh, controller: "fake" }, true) as HostSettings, ports: maintenance.ports });
      setPorts(maintenance.ports);
      setBaseline(fresh);
      formRef.current = fresh;
      setFormState(fresh);
      setReadFailure(null);
    } else {
      setView(null);
    }
    return undefined;
    // The fresh form is made once per reached connector, not on every ports change.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [paired, maintenance !== null, profileId, address]);

  // The link came back after it was lost: the connector's setup is read again, a draft stays.
  const wasLost = useRef(false);
  useEffect(() => {
    if (wasLost.current && !linkLost && paired) void read(false);
    wasLost.current = linkLost;
  }, [linkLost, paired, read]);

  // A successful Test connection: the setup is read again, the draft stays.
  const seenTests = useRef(tested);
  useEffect(() => {
    if (tested !== seenTests.current && paired) void read(false);
    seenTests.current = tested;
  }, [tested, paired, read]);

  const detect = useCallback(() => {
    setDetecting(true);
    const done = () => setDetecting(false);
    if (paired) {
      void read(false).finally(done);
    } else {
      void linkStore.read(profileId, address).finally(done);
    }
  }, [paired, read, profileId, address]);

  useEffect(() => {
    if (!paired && maintenance !== null) setPorts(maintenance.ports);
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
    const fail = (): SetupAnswer => ({ kind: "failed", error: { kind: "other", message: "Connector error" } });
    const answer = await (
      paired
        ? invoke<SetupAnswer>("connector_setup_apply", { profileId, address, settings })
        : invoke<SetupAnswer>("connector_setup_first", { profileId, profileName, address, settings })
    ).catch(fail);
    setApplying(false);
    const before = baselineRef.current?.name;
    if (showAnswer(answer, true)) {
      if (!paired) onConfigured();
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
    if (answer.kind === "ownerRequired") void read(true);
    else if (answer.kind === "refused") {
      await read(false);
      // Apply stays only while the form still differs; otherwise it unmounts and the focus moves on.
      const base = baselineRef.current;
      return base !== null && formsDiffer(formRef.current, base) ? "refused" : "settled";
    }
    return answer.kind;
  }, [applying, paired, profileId, profileName, address, showAnswer, onConfigured, read]);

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
  return {
    view,
    readFailure,
    form,
    setForm,
    ports,
    detecting,
    detect,
    linkLost,
    firstSetup,
    slot: slotText({ maintenance: firstSetup, changed }),
    changed,
    applying,
    windowClosed,
    cause: applyCause({ issue, stateName, linkLost, windowClosed }),
    failure: failureShown(failure, windowClosed),
    failedIssue,
    setRefused,
    apply,
    cancel,
  };
}
