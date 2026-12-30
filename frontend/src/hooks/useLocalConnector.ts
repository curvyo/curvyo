// The Start form of the "Connector program" group (`specs/0169-connector-launch`, UX notes
// sections 4 to 8): the rows, the status the host reads from the file, the lock and a pinned
// `Hello`, and the Start and Stop presses. The host writes the file only at Start (ADR 0107
// decision 4); the rows survive a restart of the app as a draft kept in the page's storage.
import { useCallback, useEffect, useRef, useState } from "react";

import { linkStore, useLinkEntry } from "@/hooks/useLinkEntry";
import {
  DEFAULT_FORM,
  type Form,
  type HostSettings,
  type Issue,
  type LocalView,
  STOPPING,
  addressPort,
  addressToFill,
  addressWithPort,
  appliesAtNextStart,
  jobRuns,
  formOf,
  hostOf,
  isThisComputer,
  issueOf,
  kindOfFamily,
  seedForm,
} from "@/lib/connectorLaunch";
import { FROZEN_ISSUES, type SetupView, withFileFrozen } from "@/lib/connectorSetup";
import { invoke } from "@/platform/host";

const DRAFT_KEY = "curvyo.connector-launch.draft";
/** How often the status is read while the group is shown. */
const POLL_MS = 2000;

function readDraft(): Partial<Form> | null {
  try {
    const text = window.localStorage.getItem(DRAFT_KEY);
    return text === null ? null : (JSON.parse(text) as Partial<Form>);
  } catch {
    return null;
  }
}

function writeDraft(form: Form | null): void {
  try {
    if (form === null) window.localStorage.removeItem(DRAFT_KEY);
    else window.localStorage.setItem(DRAFT_KEY, JSON.stringify(form));
  } catch {
    /* The draft is a convenience; without storage the rows start from the file. */
  }
}

interface Params {
  profileId: string;
  profileName: string;
  address: string;
  /** The profile's stored Controller port and Baud rate: they seed a first form (criterion 28). */
  stored: { port: string; baud: number };
  /** The machine's family: a fresh form is a Mill on a CNC body, else a Laser (`specs/crx6` X5). */
  family: string;
  /** Writes the Connector address of the machine (a library write, no History step). */
  onAddress: (address: string) => void;
}

export interface LocalConnectorModel {
  form: Form;
  setForm: (next: Form) => void;
  /** Commits the Listen port and rewrites a local address to the same port. */
  setListenPort: (port: number) => void;
  ports: string[];
  detecting: boolean;
  detect: () => void;
  view: LocalView | null;
  /** The status line's words, `Starting` and `Stopping` included. */
  statusText: string;
  working: "start" | "stop" | null;
  /** "Applies at the next start". */
  pending: boolean;
  /** This computer's file names a controller of a family the form does not edit: its rows as text. */
  otherKind: SetupView | null;
  /** The first row the connector would refuse, or that was refused in place: Start waits. */
  issue: Issue | null;
  setRefused: (key: Issue, refused: boolean) => void;
  /** A job runs (the link store says so, or Stop was refused for one). */
  jobRunning: boolean;
  start: () => void;
  stop: (stopRunning: boolean) => void;
}

export function useLocalConnector({ profileId, profileName, address, stored, family, onAddress }: Params): LocalConnectorModel {
  const [form, setFormState] = useState<Form>(DEFAULT_FORM);
  const [ready, setReady] = useState(false);
  const [ports, setPorts] = useState<string[]>([]);
  const [detecting, setDetecting] = useState(false);
  const [view, setView] = useState<LocalView | null>(null);
  const [fileForm, setFileForm] = useState<Form | null>(null);
  const [otherKind, setOtherKind] = useState<SetupView | null>(null);
  const [working, setWorking] = useState<"start" | "stop" | null>(null);
  const [refusedKeys, setRefusedKeys] = useState<ReadonlySet<Issue>>(new Set());
  const [jobSeen, setJobSeen] = useState(false);
  const workingRef = useRef(working);
  workingRef.current = working;
  const formRef = useRef(form);
  const addressRef = useRef(address);
  addressRef.current = address;

  const detect = useCallback(async () => {
    setDetecting(true);
    const found = await invoke<string[]>("connector_local_ports").catch((): string[] => []);
    setPorts(found);
    setDetecting(false);
    return found;
  }, []);

  const setForm = useCallback((next: Form) => {
    formRef.current = next;
    setFormState(next);
    writeDraft(next);
  }, []);

  // Curvyo's own connector runs and the row names none: the row gets its address, as at Start,
  // so its link and jobs reach it too (`specs/crx6`).
  const fillAddress = useCallback(
    (status: LocalView | null) => {
      const address = addressToFill(status?.status ?? null, addressRef.current, formRef.current.listenPort);
      if (address === null) return;
      addressRef.current = address;
      onAddress(address);
    },
    [onAddress],
  );

  const refresh = useCallback(async () => {
    if (workingRef.current !== null) return;
    const next = await invoke<LocalView>("connector_local_status").catch((): null => null);
    const file = await invoke<HostSettings | null>("connector_local_settings").catch((): null => null);
    const other = await invoke<SetupView | null>("connector_local_other_kind").catch((): null => null);
    if (workingRef.current !== null) return;
    setOtherKind(other);
    if (next !== null) setView(next);
    fillAddress(next);
    setFileForm(file === null ? null : formOf(file));
    if (other?.kind === "fixed") {
      // A mark set while the app is open: the file's frozen values replace what was typed before.
      const frozen = withFileFrozen(formRef.current, other);
      if (JSON.stringify(frozen) !== JSON.stringify(formRef.current)) setForm(frozen);
      setRefusedKeys((old) => (FROZEN_ISSUES.some((key) => old.has(key)) ? new Set([...old].filter((key) => !FROZEN_ISSUES.includes(key))) : old));
    }
  }, [setForm, fillAddress]);

  // The first read: the file's values, or the draft of a running connector, or the stored port.
  useEffect(() => {
    let live = true;
    void (async () => {
      const found = await detect();
      const [file, first, other] = await Promise.all([
        invoke<HostSettings | null>("connector_local_settings").catch((): null => null),
        invoke<LocalView>("connector_local_status").catch((): null => null),
        invoke<SetupView | null>("connector_local_other_kind").catch((): null => null),
      ]);
      if (!live) return;
      setOtherKind(other);
      const running = first?.status.kind === "running" || first?.status.kind === "ownerNeeded";
      const draft = running ? readDraft() : null;
      const fromFile = file === null ? seedForm(stored.port, stored.baud, found, kindOfFamily(family)) : formOf(file);
      // A draft kept before the machine kind existed has none: the file's flag stays (a router's
      // `spindle = true` is not lost by a Stop and a Start).
      const initial: Form = withFileFrozen(
        draft === null ? fromFile : { ...DEFAULT_FORM, ...draft, machineKind: draft.machineKind ?? fromFile.machineKind },
        other,
      );
      formRef.current = initial;
      setFormState(initial);
      setFileForm(file === null ? null : formOf(file));
      setView(first);
      fillAddress(first);
      setReady(true);
    })();
    return () => {
      live = false;
    };
    // The stored values seed the form once, when the group opens.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [profileId, detect]);

  useEffect(() => {
    if (!ready) return undefined;
    const timer = window.setInterval(() => void refresh(), POLL_MS);
    return () => window.clearInterval(timer);
  }, [ready, refresh]);

  // A local address with a port is the Listen port: the two never disagree (L6).
  useEffect(() => {
    const port = addressPort(address);
    if (ready && port !== null && port !== formRef.current.listenPort) {
      setForm({ ...formRef.current, listenPort: port });
    }
  }, [address, ready, setForm]);

  const setListenPort = useCallback(
    (port: number) => {
      setForm({ ...formRef.current, listenPort: port });
      const current = addressRef.current;
      if (current.trim() !== "" && isThisComputer(current)) onAddress(addressWithPort(current, port));
    },
    [onAddress, setForm],
  );

  const setRefused = useCallback((key: Issue, refused: boolean) => {
    setRefusedKeys((old) => {
      if (old.has(key) === refused) return old;
      const next = new Set(old);
      if (refused) next.add(key);
      else next.delete(key);
      return next;
    });
  }, []);

  const start = useCallback(async () => {
    const settings = hostOf(formRef.current);
    if (settings === null || workingRef.current !== null) return;
    setWorking("start");
    setJobSeen(false);
    const answer = await invoke<LocalView>("connector_local_start", { profileId, profileName, settings }).catch(
      (): null => null,
    );
    setWorking(null);
    if (answer === null) return;
    setView(answer);
    if (answer.status.kind === "running") {
      writeDraft(null);
      const port = answer.status.port ?? formRef.current.listenPort;
      const current = addressRef.current;
      if (current.trim() === "") onAddress(`127.0.0.1:${port}`);
      else void linkStore.reread(profileId, current);
    }
    await refresh();
  }, [profileId, profileName, onAddress, refresh]);

  const stop = useCallback(
    async (stopRunning: boolean) => {
      if (workingRef.current !== null) return;
      setWorking("stop");
      const answer = await invoke<LocalView>("connector_local_stop", { stopRunning }).catch(
        (): null => null,
      );
      setWorking(null);
      if (answer === null) return;
      setView(answer);
      setJobSeen(answer.jobRunning);
      await refresh();
    },
    [refresh],
  );

  const kind = view?.status.kind ?? null;
  const running = kind === "running" || kind === "ownerNeeded";
  const issue = issueOf(form);
  const refused = [...refusedKeys][0] ?? null;
  const statusText = working === "stop" ? STOPPING : working === "start" ? "Starting" : (view?.text ?? "Not running");
  const entry = useLinkEntry(profileId, address, false, false);
  const entryState = entry.status?.state.name ?? "";
  return {
    form,
    setForm,
    setListenPort,
    ports,
    detecting,
    detect: () => void detect(),
    view,
    statusText,
    working,
    pending: running && appliesAtNextStart(form, fileForm),
    otherKind,
    issue: refused ?? issue,
    setRefused,
    jobRunning: jobSeen || jobRuns(entryState),
    start: () => void start(),
    stop: (stopRunning) => void stop(stopRunning),
  };
}
