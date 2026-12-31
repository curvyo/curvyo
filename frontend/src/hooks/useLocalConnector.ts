// The connector of this computer in the "Connector program" group (`specs/0169-connector-launch`,
// UX notes sections 4 to 8; `specs/0177` 6.3): its status from the file, the lock and a pinned
// `Hello`, the Start and Stop presses, and the rows while it is stopped. The host writes the file
// only at Start (ADR 0107 decision 4); typed rows are drafts in the page's storage until then.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { linkStore, useLinkEntry } from "@/hooks/useLinkEntry";
import { localStatus } from "@/hooks/useLocalStatus";
import { useSeedKey } from "@/hooks/useSeedKey";
import { type Drafts, afterStart, draftedForm, startDrafts, withDraft } from "@/lib/connectorDraft";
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
  formOf,
  hostOf,
  isThisComputer,
  issueOf,
  jobRuns,
  kindOfFamily,
  portBefore,
  seedForm,
} from "@/lib/connectorLaunch";
import { readDevices } from "@/lib/connectorListEdit";
import { type DeviceOffer, type SetupView, withFileFrozen } from "@/lib/connectorSetup";
import { readLocalDrafts, writeLocalDrafts } from "@/lib/localDrafts";
import { invoke } from "@/platform/host";

/** How often the status is read while the group is shown. */
const POLL_MS = 2000;
const NO_DEVICES: DeviceOffer = { ports: [], taken: [] };

interface Params {
  profileId: string;
  profileName: string;
  address: string;
  /** The address was typed while the group was open: its port is the maker's wish. */
  typed: boolean;
  /** The profile's stored Controller port and Baud rate: they seed a first form (criterion 28). */
  stored: { port: string; baud: number };
  /** The machine's family: a fresh form is a Mill on a CNC body, else a Laser (`specs/crx6` X5). */
  family: string;
  /** Writes the Connector address of the machine (a library write, no History step). */
  onAddress: (address: string) => void;
  /** The machine id the profile's record holds. */
  machineId: string | null;
  /** No machine is bound: the machine's rows are absent. */
  unbound?: boolean;
  /** The connector started (`specs/0177` criterion 59): its port, the one the app changed it
   * from (0 when it did not) and its machines' ids. */
  onStarted: (port: number, oldPort: number, machines: string[]) => void;
}

export interface LocalConnectorModel {
  /** The rows of a stopped connector: its file's, and the drafts over them. */
  form: Form;
  setForm: (next: Form) => void;
  /** Commits the Listen port and rewrites a local address to the same port. */
  setListenPort: (port: number) => void;
  devices: DeviceOffer;
  detecting: boolean;
  detect: () => void;
  view: LocalView | null;
  /** The connector runs, started here or elsewhere: its form is the running connector's. */
  running: boolean;
  /** The status line's words, `Starting` and `Stopping` included. */
  statusText: string;
  working: "start" | "stop" | null;
  /** The stopped connector's machine is fixed or of a family the form does not edit: its rows as text. */
  otherKind: SetupView | null;
  /** The first row the connector would refuse, or that was refused in place: Start waits. */
  issue: Issue | null;
  setRefused: (key: Issue, refused: boolean) => void;
  /** A job runs (the link store says so, or Stop was refused for one). */
  jobRunning: boolean;
  /** The machines that run one, when the connector has several. */
  runningNames: string[];
  /** Another machine's form began: typed text that was refused is gone with the rows. */
  seedKey: number;
  start: () => void;
  stop: (stopRunning: boolean) => void;
  /** Reads the file and the status now. */
  refresh: () => void;
}

export function useLocalConnector({ profileId, profileName, address, typed, stored, family, onAddress, machineId, unbound = false, onStarted }: Params): LocalConnectorModel {
  const [seed, setSeed] = useState<Form>(DEFAULT_FORM);
  const [ready, setReady] = useState(false);
  const [devices, setDevices] = useState<DeviceOffer>(NO_DEVICES);
  const [detecting, setDetecting] = useState(false);
  const [view, setView] = useState<LocalView | null>(localStatus.get);
  const [fileForm, setFileForm] = useState<Form | null>(null);
  const [drafts, setDraftState] = useState<Drafts>(readLocalDrafts);
  const [otherKind, setOtherKind] = useState<SetupView | null>(null);
  const [working, setWorking] = useState<"start" | "stop" | null>(null);
  const [refusedKeys, setRefusedKeys] = useState<ReadonlySet<Issue>>(new Set());
  const [jobSeen, setJobSeen] = useState(false);
  const workingRef = useRef(working);
  workingRef.current = working;
  const addressRef = useRef(address);
  addressRef.current = address;
  const seedKey = useSeedKey(machineId, unbound);

  const base = fileForm ?? seed;
  const draftOf = unbound ? null : (machineId ?? "");
  const form = useMemo(() => withFileFrozen(draftedForm(base, drafts, draftOf), otherKind), [base, drafts, draftOf, otherKind]);
  const formRef = useRef(form);
  formRef.current = form;

  const setDrafts = useCallback((change: (old: Drafts) => Drafts) => {
    // Another profile's form may have written since: the stored drafts are the current ones.
    const next = change(readLocalDrafts());
    writeLocalDrafts(next);
    setDraftState(next);
  }, []);
  const setForm = useCallback(
    (next: Form) => {
      formRef.current = next;
      setDrafts((old) => withDraft(old, draftOf, next, base));
    },
    [setDrafts, draftOf, base],
  );

  const detect = useCallback(async () => {
    setDetecting(true);
    const answer = await readDevices("here");
    const found = answer.kind === "devices" ? { ports: answer.ports, taken: answer.taken } : NO_DEVICES;
    setDevices(found);
    setDetecting(false);
    return found;
  }, []);

  // Curvyo's own connector runs and the row names none: the row gets its address, as at Start,
  // so its link and jobs reach it too (`specs/crx6`).
  const fillAddress = useCallback(
    (status: LocalView | null) => {
      const next = addressToFill(status?.status ?? null, addressRef.current, formRef.current.listenPort);
      if (next === null) return;
      addressRef.current = next;
      onAddress(next);
    },
    [onAddress],
  );

  // Every form shows the same reading; the answer of this form's own press comes from the press.
  useEffect(
    () =>
      localStatus.subscribe(() => {
        if (workingRef.current === null) setView(localStatus.get());
      }),
    [],
  );

  const readFile = useCallback(async (changed = false) => {
    const [status, file, other] = await Promise.all([
      changed ? localStatus.readAgain() : localStatus.read(),
      invoke<HostSettings | null>("connector_local_settings", { profileId }).catch((): null => null),
      invoke<SetupView | null>("connector_local_other_kind", { profileId }).catch((): null => null),
    ]);
    return { status, file, other };
  }, [profileId]);

  const show = useCallback(
    ({ status, file, other }: Awaited<ReturnType<typeof readFile>>) => {
      setOtherKind(other);
      if (status !== null) setView(status);
      setFileForm((old) => {
        const next = file === null ? null : formOf(file);
        return JSON.stringify(next) === JSON.stringify(old) ? old : next;
      });
      // Another profile's form or its Start may have changed the drafts.
      setDraftState((old) => {
        const next = readLocalDrafts();
        return JSON.stringify(next) === JSON.stringify(old) ? old : next;
      });
      fillAddress(status);
    },
    [fillAddress],
  );

  const refresh = useCallback(async (changed = false) => {
    if (workingRef.current !== null) return;
    const read = await readFile(changed);
    if (workingRef.current === null) show(read);
  }, [readFile, show]);

  // The first read: the file's values, else the stored port.
  useEffect(() => {
    let live = true;
    setRefusedKeys(new Set());
    void (async () => {
      const found = await detect();
      const read = await readFile();
      if (!live) return;
      setSeed(seedForm(stored.port, stored.baud, found.ports, kindOfFamily(family)));
      show(read);
      setReady(true);
      // A typed local address names the port; else the file does, which a Start brings to the address.
      const port = addressPort(addressRef.current);
      const runs = read.status?.status.kind === "running" || read.status?.status.kind === "ownerNeeded";
      if (!runs && (typed || read.file === null) && port !== null) {
        setDrafts((old) => {
          const file = read.file === null ? { ...DEFAULT_FORM } : formOf(read.file);
          return withDraft(old, null, { ...draftedForm(file, old, null), listenPort: port }, file);
        });
      }
    })();
    return () => {
      live = false;
    };
    // The stored values seed the form once, when the group opens; a new pick starts it over.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [profileId, seedKey, detect]);

  useEffect(() => {
    if (!ready) return undefined;
    const timer = window.setInterval(() => void refresh(), POLL_MS);
    return () => window.clearInterval(timer);
  }, [ready, refresh]);

  const kind = view?.status.kind ?? null;
  const running = kind === "running" || kind === "ownerNeeded";

  // A changed local address with a port is the Listen port of a stopped connector (L6); a running
  // one keeps the port in use in every address (`specs/0177` criterion 59).
  const seenAddress = useRef(address);
  useEffect(() => {
    if (!ready || seenAddress.current === address) return;
    seenAddress.current = address;
    const port = addressPort(address);
    if (!running && port !== null && port !== formRef.current.listenPort) setForm({ ...formRef.current, listenPort: port });
  }, [address, ready, running, setForm]);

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
    const shown = formRef.current;
    const settings = hostOf(shown, shown.name !== "");
    if (settings === null || workingRef.current !== null) return;
    setWorking("start");
    workingRef.current = "start";
    setJobSeen(false);
    const others = startDrafts(readLocalDrafts(), shown, machineId, view?.listed ?? []);
    const answer = await invoke<LocalView>("connector_local_start", { profileId, profileName, settings, drafts: others }).catch(
      (): null => null,
    );
    setWorking(null);
    workingRef.current = null;
    if (answer === null) return;
    localStatus.put(answer);
    if (answer.status.kind === "running") {
      if (!answer.alreadyRunning) setDrafts((old) => afterStart(old, machineId, others.map(([id]) => id)));
      const port = answer.status.port ?? shown.listenPort;
      // Every profile on this connector follows a changed Listen port.
      const before = portBefore(addressRef.current, fileForm?.listenPort ?? null, port);
      onStarted(port, answer.alreadyRunning ? 0 : before, answer.machines);
      const current = addressRef.current;
      if (current.trim() === "") onAddress(`127.0.0.1:${port}`);
      else void linkStore.reread(profileId, current);
    }
    await refresh();
  }, [profileId, profileName, machineId, view, fileForm, onAddress, onStarted, refresh, setDrafts]);

  const stop = useCallback(
    async (stopRunning: boolean) => {
      if (workingRef.current !== null) return;
      setWorking("stop");
      workingRef.current = "stop";
      const answer = await invoke<LocalView>("connector_local_stop", { stopRunning }).catch(
        (): null => null,
      );
      setWorking(null);
      workingRef.current = null;
      if (answer === null) return;
      localStatus.put(answer);
      setJobSeen(answer.jobRunning);
      await refresh();
    },
    [refresh],
  );

  const issue = [...refusedKeys][0] ?? issueOf(form);
  const statusText = working === "stop" ? STOPPING : working === "start" ? "Starting" : (view?.text ?? "Not running");
  const entry = useLinkEntry(profileId, address, false, false);
  const entryState = entry.status?.state.name ?? "";
  // With several machines the armed Stop counts every job on the connector (`specs/0177` 43).
  const several = entry.machines !== null && entry.machines.length > 1;
  const jobNames = several ? (entry.machines ?? []).filter((m) => jobRuns(m.state.name)).map((m) => m.name) : [];
  return {
    form,
    setForm,
    setListenPort,
    devices,
    detecting,
    detect: () => void detect(),
    view,
    running,
    statusText,
    working,
    otherKind,
    issue,
    setRefused,
    jobRunning: jobSeen || jobRuns(entryState) || jobNames.length > 0,
    runningNames: jobNames,
    seedKey,
    start: () => void start(),
    stop: (stopRunning) => void stop(stopRunning),
    refresh: () => void refresh(true),
  };
}
