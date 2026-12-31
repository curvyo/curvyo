// The one source of the connector's state in the page (`specs/0125-send-to-machine` S14; architect
// addendum B5; `specs/0118` M11): per machine profile the pairing, the last status, the job this
// app sent, a send that is running and its outcome, and the one press that waits for its answer.
// The Machine block, the Output group and the Machine controls footer read the same entry, so
// they always show equal values; the first reader starts the host's watcher, the last one ends it.
// The host holds the pin and the token; this module only sees fingerprints, answers and statuses.
// No React and no `@/` import, so the tests load it without a bundler.
import {
  type ControllerInfo,
  type Line,
  type LinkError,
  type MachineSummary,
  type Session,
  type StatusMessage,
  type TestAnswer,
  errorLine,
  jobIsActive,
  refusalText,
} from "./connectorText.ts";
import { type JobListMessage } from "./jobList.ts";
import { connectorMachine } from "./connectorMachine.ts";
import { type AddonsMessage, NO_ADDONS, addonsOf } from "./addonsView.ts";
import { type ServiceTasksMessage, tasksOf } from "./serviceState.ts";
import { notStartedText } from "./sendText.ts";
import { type Busy, EMPTY_ENTRY, EMPTY_MACHINE, type HeldJob, type Link, type LinkEntry } from "./connectorEntry.ts";

export type { Busy, HeldJob, Link, LinkEntry };

/** A send from a page that has not ended yet. */
interface Send {
  token: number;
  name: string;
  jobId: string | null;
  lines: number;
  bytes: number;
  /** Called once, with the result, when the connector accepted or lost the job. */
  settle: (accepted: boolean) => void;
  /** Called once when an unresolved send has waited `UNRESOLVED_SEND_MS`. */
  timedOut?: () => void;
  /** The send timed out: Send is free again, a late acceptance still commits. */
  late?: boolean;
  timer?: unknown;
}

/** How long a send whose connection dropped and could not be re-read stays "Sending" (S7, S8;
 * Proposal, vetoable at the demo). */
export const UNRESOLVED_SEND_MS = 30_000;

/** The clock the bound runs on; tests pass their own. */
export interface SendTimers {
  set: (run: () => void, ms: number) => unknown;
  clear: (handle: unknown) => void;
}

const REAL_TIMERS: SendTimers = {
  set: (run, ms) => setTimeout(run, ms),
  clear: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
};

type Payload =
  | { profileId: string; kind: "status"; status: StatusMessage }
  | { profileId: string; kind: "controller"; controller: ControllerInfo | null }
  | { profileId: string; kind: "machines"; machines: MachineSummary[] }
  | { profileId: string; kind: "jobList"; list: JobListMessage }
  | { profileId: string; kind: "service"; tasks: ServiceTasksMessage }
  | { profileId: string; kind: "serviceUnsupported" }
  | { profileId: string; kind: "addons"; addons: AddonsMessage }
  | { profileId: string; kind: "addonsUnsupported" }
  | { profileId: string; kind: "machineConfig"; config: unknown }
  | { profileId: string; kind: "machineConfigUnsupported" }
  | { profileId: string; kind: "toolTable"; table: unknown }
  | { profileId: string; kind: "toolTableUnsupported" }
  | { profileId: string; kind: "sending"; name: string }
  | { profileId: string; kind: "lost" }
  | { profileId: string; kind: "failed"; error: LinkError }
  | { profileId: string; kind: "sendStarted"; jobId: string; lines: number; bytes: number }
  | { profileId: string; kind: "sendResolved"; jobId: string; resolution: Resolution };

/** How a sent job ended its way to the connector (`ResolutionView` of the host). */
export type Resolution = { kind: "accepted" } | { kind: "rejected"; reason: string; text?: string } | { kind: "notReceived" };

/** What the start step of a page send did (`StartView` of the host, `0134`). */
export type StartAnswer = { kind: "started" } | { kind: "notStarted"; reason: string } | { kind: "noAnswer" };

/** The answer of `connector_send_page_job`. */
export type PageSendAnswer =
  | { kind: "resolved"; jobId: string; resolution: Resolution; start?: StartAnswer }
  | { kind: "resolvedElsewhere"; start?: StartAnswer }
  | { kind: "unresolved"; error: LinkError }
  | { kind: "failed"; error: LinkError };

type PairingState =
  | { kind: "none" }
  | { kind: "paired"; connectorName: string; fingerprint: string; thisComputer?: boolean }
  | { kind: "noStore" }
  | { kind: "failed"; message: string };

/** The host calls the store needs: Tauri's `invoke` and `listen`, or a stand-in. */
export interface LinkHost {
  invoke: <T>(command: string, args?: Record<string, unknown>, bytes?: Uint8Array) => Promise<T>;
  listen: <T>(event: string, handler: (event: { payload: T }) => void) => Promise<() => void>;
}

/** The job's name, "Home" or "Frame" when `next` shows that a member's own waiting request was
 * discarded by someone else (`specs/0128` UX notes V16): it waited, now nothing is held, and this
 * app did not press Stop; `null` otherwise. */
export function discardedName(
  last: StatusMessage | null,
  next: StatusMessage,
  session: Session | null,
  ownStop: boolean,
): string | null {
  const waited = last?.state.name === "AwaitingLocalStart" && Boolean(last.requested_by);
  const mine = session?.role === "Member" && last?.requested_by === session.clientName;
  // A waiting frame carries its id (`specs/0118` 2b, W35); a waiting Home carries no job. Thrown
  // away, either leaves a kept Ready job where it was (`specs/0118` 37, UX notes W25).
  const frame = Boolean(last?.frame_id);
  const home = !frame && last?.job === null;
  const ended = next.state.name === "Idle" || ((home || frame) && next.state.name === "Ready");
  if (!waited || !mine || ownStop || !ended) return null;
  return frame ? "Frame" : home ? "Home" : (last?.job_name ?? "the job");
}

/** Whether the name of a send in progress stays: while its job arrives, and while it waits behind
 * a job that is held (`specs/0132` UX notes section 2), the answer of the send ends it then. */
export function keepsSendingName(last: StatusMessage | null, next: StatusMessage): boolean {
  if (next.state.name === "Receiving") return true;
  const held = ["Ready", "AwaitingLocalStart", "Running", "Paused"].includes(next.state.name);
  return held && last !== null && last.state.name !== "Receiving";
}

/** The text of a send that ended without an accepted job (S7, S11). */
export function resolutionText(resolution: Resolution, alarm: string | null): string | null {
  switch (resolution.kind) {
    case "accepted":
      return null;
    case "rejected":
      return refusalText(resolution.reason, alarm, resolution.text);
    case "notReceived":
      return "Not received";
  }
}

/** The spelling `set_send_link` takes for an entry. */
export function sendLinkOf(entry: LinkEntry): string {
  if (entry.link === "paired" && entry.machineError?.kind === "noMachinePicked") return "no_machine";
  if (entry.link === "paired" && entry.machineError?.kind === "machineRemoved") return "machine_removed";
  return entry.link === "unknown" ? "not_paired" : entry.link;
}

/** What the frames of a machine take, as its entry in `Machines` says (`specs/0140` criteria 1
 * and 2); `null` where the connector predates it. */
function framesOf(machine: MachineSummary): Pick<LinkEntry, "frameLoop" | "framePowerCap"> {
  return { frameLoop: machine.frame?.looped ?? null, framePowerCap: machine.frame?.power_cap_permille ?? null };
}

export function createLinkStore(host: LinkHost, timers: SendTimers = REAL_TIMERS) {
  const entries = new Map<string, LinkEntry>();
  const consumers = new Map<string, { count: number; address: string; bootstrapped: boolean }>();
  const sends = new Map<string, Send>();
  /** The profiles whose host watcher was started and not ended: `live` outlasts the last reader. */
  const watched = new Set<string>();
  const reads = new Map<string, number>();
  const listeners = new Set<() => void>();
  let unlisten: (() => void) | null = null;
  let listening = false;

  const get = (profileId: string): LinkEntry => entries.get(profileId) ?? EMPTY_ENTRY;
  const emit = () => listeners.forEach((listener) => listener());
  const patch = (profileId: string, change: Partial<LinkEntry>) => {
    entries.set(profileId, { ...get(profileId), ...change });
    emit();
  };

  /** A failure of the link itself: the pairing is gone or the key changed. */
  const linkFailure = (profileId: string, error: LinkError) => {
    if (error.kind === "keyChanged") {
      patch(profileId, {
        link: "key_changed",
        keyChanged: { stored: error.stored, presented: error.presented },
        paired: null,
        status: null,
        jobList: null,
      });
    } else if (error.kind === "noLongerPaired") {
      patch(profileId, { link: "no_longer_paired", paired: null, status: null, jobList: null });
    } else if (error.kind === "notPaired") {
      patch(profileId, { link: "not_paired", paired: null, status: null, jobList: null });
    } else if (error.kind === "noMachinePicked" || error.kind === "machineRemoved") {
      patch(profileId, { machineError: error, controller: null, status: null, jobList: null, lost: false });
    } else if (error.kind === "noCredentialStore") {
      patch(profileId, { noStore: true });
    } else if (error.kind === "memberOnly") {
      // The connector knows better than the login answer did (`specs/0128` UX notes 8.4).
      const session = get(profileId).session;
      if (session) patch(profileId, { session: { ...session, role: "Member" } });
    }
  };

  const setStatus = (profileId: string, status: StatusMessage) => {
    const now = get(profileId);
    const jobId = status.job?.job_id ?? null;
    const held =
      now.held && now.held.jobId === null && status.state.name === "Ready" && jobId !== null
        ? { ...now.held, jobId }
        : now.held;
    const changed = now.status?.state.name !== status.state.name;
    const ours = status.state.name === "Ready" && jobId !== null && jobId === now.notStarted?.jobId;
    const started = status.state.name === "Ready" && jobId !== null && jobId === now.startedJob;
    const discarded = discardedName(now.status, status, now.session, now.busy === "stop");
    patch(profileId, {
      discarded: discarded ?? (changed ? null : now.discarded),
      stoppedHere: changed ? now.busy === "stop" : now.stoppedHere,
      notStarted: ours ? now.notStarted : null,
      startedJob: started ? now.startedJob : null,
      handSwitched: status.state.name === "Paused" && now.handSwitched,
      status,
      held,
      lost: false,
      sendFailure: changed && now.sendFailure?.atState !== status.state.name ? null : now.sendFailure,
      sendingName: keepsSendingName(now.status, status) ? now.sendingName : null,
    });
  };

  /** The page's send ended: commit through its `settle` exactly once. */
  const settle = (profileId: string, jobId: string | null, resolution: Resolution) => {
    const send = sends.get(profileId);
    if (!send || (jobId !== null && send.jobId !== null && send.jobId !== jobId)) return;
    sends.delete(profileId);
    if (send.timer !== undefined) timers.clear(send.timer);
    const entry = get(profileId);
    const text = resolutionText(resolution, entry.status?.alarm ?? null);
    if (text === null) {
      patch(profileId, {
        pageSend: null,
        sendingName: null,
        sendFailure: null,
        held: { name: send.name, lines: send.lines, bytes: send.bytes, jobId: send.jobId ?? jobId },
        pageJobId: send.jobId ?? jobId,
      });
    } else {
      patch(profileId, {
        pageSend: null,
        sendingName: null,
        sendFailure: { text, atState: entry.status?.state.name ?? null },
      });
    }
    send.settle(text === null);
  };

  const onEvent = (payload: Payload) => {
    const { profileId } = payload;
    switch (payload.kind) {
      case "status":
        setStatus(profileId, payload.status);
        break;
      case "controller":
        patch(profileId, { controller: payload.controller });
        break;
      case "machines": {
        // The frame capabilities follow the controller the machine has attached now: the
        // connector tells a new list when it changes (`specs/0140` UX review F1).
        const mine = payload.machines.find((m) => m.id === connectorMachine(profileId));
        patch(profileId, { machines: payload.machines, live: true, ...(mine ? framesOf(mine) : {}) });
        break;
      }
      case "jobList":
        patch(profileId, { jobList: payload.list });
        break;
      case "service":
        patch(profileId, { service: { ...tasksOf(payload.tasks), unsupported: false, live: true } });
        break;
      case "serviceUnsupported":
        patch(profileId, { service: { tasks: null, unsupported: true, live: true } });
        break;
      case "addons":
        patch(profileId, { addons: addonsOf(payload.addons) });
        break;
      case "addonsUnsupported":
        patch(profileId, { addons: { ...NO_ADDONS, unsupported: true } });
        break;
      case "machineConfig":
        patch(profileId, { machineConfig: payload.config });
        break;
      case "machineConfigUnsupported":
        patch(profileId, { machineConfig: "unsupported" });
        break;
      case "toolTable":
        patch(profileId, { toolTable: payload.table });
        break;
      case "toolTableUnsupported":
        patch(profileId, { toolTable: "unsupported" });
        break;
      case "sending":
        patch(profileId, { sendingName: payload.name, discarded: null });
        break;
      case "lost":
        patch(profileId, { live: false, service: { ...get(profileId).service, live: false }, addons: NO_ADDONS, machineConfig: null, toolTable: null });
        if (jobIsActive(get(profileId).status?.state ?? { name: "Idle" })) patch(profileId, { lost: true });
        break;
      case "failed":
        patch(profileId, { live: false, service: { ...get(profileId).service, live: false }, addons: NO_ADDONS, machineConfig: null, toolTable: null });
        if (["keyChanged", "noLongerPaired", "noMachinePicked", "machineRemoved"].includes(payload.error.kind)) {
          linkFailure(profileId, payload.error);
        } else if (jobIsActive(get(profileId).status?.state ?? { name: "Idle" })) {
          patch(profileId, { lost: true });
        }
        break;
      case "sendStarted": {
        const send = sends.get(profileId);
        if (send) {
          send.jobId = payload.jobId;
          send.lines = payload.lines;
          send.bytes = payload.bytes;
        }
        break;
      }
      case "sendResolved":
        settle(profileId, payload.jobId, payload.resolution);
        break;
    }
  };

  const startListening = () => {
    if (listening) return;
    listening = true;
    void host
      .listen<Payload>("connector-event", (event) => onEvent(event.payload))
      .then((off) => {
        if (listening) unlisten = off;
        else off();
      });
  };

  const stopListening = () => {
    if (consumers.size > 0) return;
    listening = false;
    unlisten?.();
    unlisten = null;
  };

  /** Reads the pairing and one status of a profile; starts the host's watcher when it connects. */
  const bootstrap = async (profileId: string, address: string) => {
    const stored = await host
      .invoke<PairingState>("connector_pairing", { profileId, address })
      .catch((): PairingState => ({ kind: "failed", message: "The pairing could not be read" }));
    if (!consumers.has(profileId)) return;
    if (stored.kind === "paired") {
      patch(profileId, {
        link: "paired",
        paired: { connectorName: stored.connectorName, fingerprint: stored.fingerprint, thisComputer: stored.thisComputer },
      });
      if (address !== "") await read(profileId, address);
    } else if (stored.kind === "none") {
      patch(profileId, { link: "not_paired", paired: null });
    } else if (stored.kind === "noStore") {
      patch(profileId, { link: "not_paired", noStore: true });
    }
  };

  /** A connection test: the status, or why the connector cannot be used. */
  const read = async (profileId: string, address: string): Promise<TestAnswer> => {
    const mine = (reads.get(profileId) ?? 0) + 1;
    reads.set(profileId, mine);
    patch(profileId, { reading: true });
    const answer = await host
      .invoke<TestAnswer>("connector_test", { profileId, address })
      .catch((): TestAnswer => ({ kind: "failed", error: { kind: "other", message: "Connector error" } }));
    // A later read, of another machine perhaps, is the one that counts.
    if (reads.get(profileId) !== mine) return answer;
    patch(profileId, {
      reading: false,
      live: answer.kind === "connected",
      readError: answer.kind === "connected" || answer.kind === "maintenance" ? null : answer.error,
      maintenance: answer.kind === "maintenance",
      maintenanceInfo:
        answer.kind === "maintenance"
          ? { fingerprint: answer.fingerprint, closesInS: answer.closesInS, ports: answer.ports }
          : null,
    });
    if (answer.kind !== "connected") {
      // Nothing answers (or maintenance mode): the tasks are no longer live; their last values
      // stay for "Last seen" (`specs/zxzg-machine-maintenance` UX 5).
      patch(profileId, { service: { ...get(profileId).service, live: false } });
    }
    if (answer.kind === "connected") {
      const session: Session | null =
        answer.role && answer.clientName
          ? { role: answer.role, clientName: answer.clientName, ownerLabel: answer.ownerLabel ?? null }
          : get(profileId).session;
      patch(profileId, { controller: answer.controllerInfo ?? null, canonical: answer.canonical ?? null, configFormats: answer.configFormats ?? null, frameLoop: answer.frameLoop ?? null, framePowerCap: answer.framePowerCap ?? null, session, discarded: null, machines: answer.machines ?? null, machineError: null });
      if (answer.status) {
        setStatus(profileId, answer.status);
        watched.add(profileId);
        void host.invoke("connector_watch", { profileId, address }).catch(() => undefined);
      } else if (answer.machineError) {
        linkFailure(profileId, answer.machineError);
      }
    } else if (answer.kind === "failed") {
      linkFailure(profileId, answer.error);
    }
    return answer;
  };

  return {
    get,
    subscribe(listener: () => void): () => void {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    patch,
    setStatus,
    linkFailure,
    read,
    /** The followed profile whose connector is on this computer (`isLocal` says so of its address)
     * and reports a job running (`specs/0169` criterion 4), with that address; `null` otherwise. */
    localJob(isLocal: (address: string) => boolean, running: (state: string) => boolean) {
      for (const [profileId, { count, address }] of consumers) {
        const status = get(profileId).status;
        if (count > 0 && status !== null && isLocal(address) && running(status.state.name)) {
          return { profileId, address };
        }
      }
      return null;
    },
    /** The list of the connector on this computer as a followed profile on it hears it, when it
     * has several machines (`specs/0177` criterion 43), with that profile; `null` otherwise. */
    localMachines(isLocal: (address: string) => boolean) {
      let stale = null;
      for (const [profileId, { count, address }] of consumers) {
        const { machines, live, machineError } = get(profileId);
        if (count === 0 || !live || machines === null || machines.length < 2 || !isLocal(address)) continue;
        // A profile without its machine has no watcher: its list is the last read's.
        if (!machineError) return { profileId, address, machines };
        stale = { profileId, address, machines };
      }
      return stale;
    },
    /** Marks `kind` as the press of `profileId` that waits for its answer; `false` (and nothing
     * changes) while another press waits. */
    claim(profileId: string, kind: Busy): boolean {
      if (get(profileId).busy !== null) return false;
      patch(profileId, { busy: kind });
      return true;
    },
    /** The waiting press got its answer. */
    release(profileId: string): void {
      patch(profileId, { busy: null });
    },
    /** The profile holds another machine now: everything read about the one before goes, a send
     * of it ends as not taken. */
    rebind(profileId: string): void {
      const send = sends.get(profileId);
      if (send) {
        sends.delete(profileId);
        if (send.timer !== undefined) timers.clear(send.timer);
        send.settle(false);
      }
      if (entries.has(profileId)) patch(profileId, EMPTY_MACHINE);
    },
    /** Reads the pairing and a status of a followed profile again, as when the first reader came: after the app made
     * itself owner of a connector it just started (`specs/0169` criterion 16). */
    async reread(profileId: string, address: string): Promise<void> {
      // A profile bound through the cloud stores no address: the readers' `cloud:<room>` counts.
      const followed = consumers.get(profileId);
      if (followed) await bootstrap(profileId, address === "" ? followed.address : address);
    },
    /** Counts a reader of `profileId`; the first `bootstrapping` one, whoever read before it, also
     * reads the pairing and a status. The last release ends the host's watcher. */
    acquire(profileId: string, address: string, bootstrapping: boolean): () => void {
      const now = consumers.get(profileId);
      // Another address is another connector: what was read of the first says nothing about it.
      const bootstrapped = now !== undefined && now.address === address && now.bootstrapped;
      consumers.set(profileId, { count: (now?.count ?? 0) + 1, address, bootstrapped: bootstrapped || bootstrapping });
      startListening();
      if (bootstrapping && !bootstrapped) void bootstrap(profileId, address);
      let released = false;
      return () => {
        if (released) return;
        released = true;
        const held = consumers.get(profileId);
        if (!held) return;
        if (held.count > 1) {
          consumers.set(profileId, { ...held, count: held.count - 1 });
          return;
        }
        consumers.delete(profileId);
        watched.delete(profileId);
        void Promise.resolve(host.invoke("connector_unwatch", { profileId })).catch(() => undefined);
        stopListening();
      };
    },
    /** A page's send: `settle` is called once with whether the connector accepted the job. */
    async sendPage(
      profileId: string,
      address: string,
      job: {
        token: number;
        name: string;
        bytes: Uint8Array;
        start?: boolean;
        /** The page's dialect and mode as the session built the job (`specs/0159` criterion 96). */
        dialect?: string;
        mode?: string | null;
        /** A plotter job's step in µm for the connector's cut meter (`specs/zxzg` MM14). */
        stepUm?: number | null;
        /** The tool-change plan of a CNC job with a description (`specs/3q0n` slice 7). */
        changePlan?: unknown;
        /** The job map of a CNC job: its passes and tools by line (`specs/x0k2-continue-job` X1). */
        jobMap?: unknown;
        /** The tool table of a canonical job (`SubmitJob.tools`, `specs/bkdk` S1b-C20). */
        tools?: unknown;
      },
      settleSend: (accepted: boolean) => void,
      timedOut?: () => void,
    ): Promise<void> {
      const previous = sends.get(profileId);
      if (previous?.timer !== undefined) timers.clear(previous.timer);
      sends.set(profileId, {
        token: job.token,
        name: job.name,
        jobId: null,
        lines: 0,
        bytes: job.bytes.length,
        settle: settleSend,
        timedOut,
      });
      const start = job.start === true;
      patch(profileId, {
        pageSend: { token: job.token, name: job.name },
        sendingName: job.name,
        sendFailure: null,
        startStep: start,
        notStarted: null,
        startedJob: null,
      });
      let answer: PageSendAnswer;
      try {
        answer = await host.invoke<PageSendAnswer>(
          "connector_send_page_job",
          { profileId, address, name: job.name, start, dialect: job.dialect, mode: job.mode ?? null, stepUm: job.stepUm ?? null, changePlan: job.changePlan ?? null, jobMap: job.jobMap ?? null, ...(job.tools ? { tools: job.tools } : {}) },
          job.bytes,
        );
      } catch {
        answer = { kind: "failed", error: { kind: "other", message: "Connector error" } };
      }
      const jobId = sends.get(profileId)?.jobId ?? (answer.kind === "resolved" ? answer.jobId : get(profileId).pageJobId);
      const took = answer.kind === "resolved" || answer.kind === "resolvedElsewhere" ? answer.start?.kind === "started" : false;
      const shown = get(profileId).status;
      const stillReady = shown?.state.name === "Ready" && jobId !== null && shown.job?.job_id === jobId;
      const startedJob = start && took && stillReady ? jobId : null;
      patch(profileId, { startStep: false, notStarted: notStartedOf(start, answer, jobId), startedJob });
      // The connector answers but nothing follows it (it was off when the page asked, or the last
      // reader had left): the job that runs now is watched, so its Stop is live.
      const followed = watched.has(profileId) && get(profileId).live;
      if (answer.kind !== "failed" && !followed && consumers.has(profileId)) void read(profileId, address);
      if (answer.kind === "resolved") {
        settle(profileId, answer.jobId || null, answer.resolution);
      } else if (answer.kind === "failed") {
        linkFailure(profileId, answer.error);
        const send = sends.get(profileId);
        if (!send) return;
        sends.delete(profileId);
        if (send.timer !== undefined) timers.clear(send.timer);
        patch(profileId, {
          pageSend: null,
          sendingName: null,
          sendFailure: { text: errorLine(answer.error).text, atState: get(profileId).status?.state.name ?? null },
        });
        send.settle(false);
      }
      // `resolvedElsewhere` and `unresolved`: the watcher's `sendResolved` event ends the send. An
      // unresolved one is bounded: after `UNRESOLVED_SEND_MS` the line reads "Timed out" and Send
      // is free again; a late acceptance of that job id still commits once.
      if (answer.kind === "unresolved") {
        const send = sends.get(profileId);
        if (send && send.token === job.token) {
          send.timer = timers.set(() => {
            if (sends.get(profileId) !== send) return;
            send.late = true;
            send.timer = undefined;
            patch(profileId, {
              pageSend: null,
              sendingName: null,
              sendFailure: { text: "Timed out", atState: get(profileId).status?.state.name ?? null },
            });
            send.timedOut?.();
          }, UNRESOLVED_SEND_MS);
        }
      }
    },
    /** Whether the page has a send that awaits its answer. */
    sending(profileId: string): boolean {
      const send = sends.get(profileId);
      return send !== undefined && !send.late;
    },
  };
}

/** Why a page send that asked for a start left its job `Ready` (`0134` SS6), or `null`. A dropped
 * connection after the transfer reads "Connection lost": no start follows it. */
export function notStartedOf(asked: boolean, answer: PageSendAnswer, jobId: string | null): LinkEntry["notStarted"] {
  if (!asked || jobId === null || jobId === "") return null;
  if (answer.kind === "unresolved") return { jobId, text: notStartedText("ConnectionLost") };
  if (answer.kind !== "resolved" && answer.kind !== "resolvedElsewhere") return null;
  return answer.start?.kind === "notStarted" ? { jobId, text: notStartedText(answer.start.reason) } : null;
}

/** "Not started: <reason>" while the page's job it names is still `Ready` (`0134` architect S3). */
export function notStartedLine(entry: LinkEntry): string | null {
  const status = entry.status;
  const shown = entry.notStarted !== null && status?.state.name === "Ready" && status.job?.job_id === entry.notStarted.jobId;
  return shown ? (entry.notStarted?.text ?? null) : null;
}

/** The failure line of a stored send failure, in the look of the link line. */
export function failureLine(entry: LinkEntry): Line | null {
  return entry.sendFailure ? { text: entry.sendFailure.text, failure: true } : null;
}
