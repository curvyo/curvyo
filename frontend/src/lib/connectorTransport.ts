// The way the page reaches a connector (`specs/yccg-cloud` plan D3.2, adrs.md §d.2.12): one
// interface, two implementations chosen per machine profile. `host` is today's Tauri `invoke` and
// `listen` (the desktop's LAN client); `cloud` answers the same commands in the same shapes through
// the end-to-end channel of the machine room (`cloudChannel.ts`). The link store, the Connector
// group and the Machine controls footer call the transport, never the host directly.
//
// The cloud path carries status, the job list, a page job's send, the footer's Send job... with a
// file the browser picks, Start, Pause, Resume and Stop (slice d); everything else answers `Use the
// local network for this`. No React and no `@/` import,
// so the tests load it without a bundler.
import type { Heads } from "./connectorLogHeads.ts";
import type { LinkHost, PageSendAnswer, Resolution, StartAnswer } from "./connectorLink.ts";
import type { CommandAnswer, ControllerInfo, LinkError, MachineSummary, SendAnswer, Session, StatusMessage, TestAnswer } from "./connectorText.ts";

/** Which way a profile's connector is reached. */
export type TransportKind = "host" | "cloud";

/** The calls of the link store, the Connector group and the Machine controls footer. */
export interface ConnectorTransport extends LinkHost {
  kind: TransportKind;
}

/** Today's desktop path: the host's commands as they are. */
/** The connector's own words of a refusal (`JobRejected.detail.text`) as a field, none when it sent none. */
function detailText(detail: unknown): { text?: string } {
  const text = (detail as { text?: unknown } | null | undefined)?.text;
  return typeof text === "string" ? { text } : {};
}

export function hostTransport(host: LinkHost): ConnectorTransport {
  return { kind: "host", invoke: host.invoke, listen: host.listen };
}

/** One routing host for the page's one link store: a call with a `profileId` goes to that
 * profile's cloud transport when it has one, else to the host; events of both arrive. */
export function routingHost(host: LinkHost, cloudOf: (profileId: string) => ConnectorTransport | null): LinkHost {
  return {
    invoke: <T,>(command: string, args?: Record<string, unknown>, bytes?: Uint8Array): Promise<T> => {
      const profileId = typeof args?.profileId === "string" ? args.profileId : null;
      const cloud = profileId === null ? null : cloudOf(profileId);
      return (cloud ?? host).invoke<T>(command, args, bytes);
    },
    listen: async <T,>(event: string, handler: (event: { payload: T }) => void): Promise<() => void> => {
      const offHost = await host.listen<T>(event, handler);
      const offCloud = cloudEvents.listen<T>(event, handler);
      return () => {
        offHost();
        offCloud();
      };
    },
  };
}

/** The events every cloud transport emits, in the shape of the host's `connector-event`. */
export const cloudEvents = (() => {
  const handlers = new Map<string, Set<(event: { payload: unknown }) => void>>();
  return {
    listen<T>(event: string, handler: (event: { payload: T }) => void): () => void {
      const set = handlers.get(event) ?? new Set();
      const wrapped = handler as (event: { payload: unknown }) => void;
      set.add(wrapped);
      handlers.set(event, set);
      return () => void set.delete(wrapped);
    },
    emit(event: string, payload: unknown): void {
      handlers.get(event)?.forEach((handler) => handler({ payload }));
    },
  };
})();

/** Where the channel to a connector stands (ux-notes 22.4's rows, the link's part). */
export type CloudState =
  | "connecting"
  | "ready"
  | "lost"
  | "offline"
  | "notVerified"
  | "ownerDisabled"
  | "deleted"
  | "removed"
  | "enrolledElsewhere"
  | "cloudTooOld"
  | "connectorTooOld";

/** What the channel learnt at its opening: the connector's `Hello`, `Welcome`, `Authenticated`,
 * `Machines`. */
export interface CloudGreeting {
  connectorName: string;
  version: string;
  protocol: number;
  role: "Owner" | "Member";
  clientName: string;
  ownerLabel: string | null;
  controllerInfo: TestAnswer extends { controllerInfo: infer C } ? C : null;
  /** The machine's `formats` in `Machines` (`specs/bkdk` S1-C38): the canonical versions the connector reads; absent
   * from an older connector and from one whose controller takes no canonical job. */
  formats?: { version: string; canonical: number[]; config?: number[] } | null;
  /** The machine's `frame` in `Machines` (`specs/0140`, ADR zc4t): what its frames take; absent
   * from an older connector. */
  frame?: MachineSummary["frame"];
  /** The only machine's status; `null` from a connector with none or several (`statuses`). */
  status: StatusMessage | null;
  /** The connector's machines and the latest status of each by id (`specs/0177` MM14). */
  machines?: MachineSummary[];
  statuses?: Record<string, StatusMessage>;
  /** The `admin.log` head of `Welcome` and each machine's `jobs.log` head of `Machines`
   * (criterion 81). */
  logHeads?: Heads | null;
}

/** A connector message as JSON (`type` and its fields). */
export type ConnectorMessage = { type: string } & Record<string, unknown>;

/** The end-to-end channel to one connector (`cloudChannel.ts` over the wasm machine room). */
export interface CloudChannel {
  /** The record's connector name and its identity's fingerprint; `null` before the record. */
  record(): { name: string; fingerprint: string } | null;
  state(): CloudState;
  /** Opens the channel when it is not open; resolves with the greeting, or the state that
   * stopped it after `ms` (15 s when absent). */
  open(ms?: number): Promise<CloudGreeting | CloudState>;
  send(message: ConnectorMessage, priority?: boolean): void;
  /** Every connector message and every state change, in order. */
  subscribe(handler: (event: { message: ConnectorMessage } | { state: CloudState }) => void): () => void;
}

/** The commands the cloud path carries (adrs.md §d.2.12). */
export const CLOUD_COMMANDS: ReadonlySet<string> = new Set([
  "connector_pairing",
  "connector_test",
  "connector_watch",
  "connector_unwatch",
  "connector_command",
  "connector_list_command",
  "connector_send_page_job",
  "connector_send_job",
]);

/** The job buttons the cloud path carries. */
export const CLOUD_JOB_COMMANDS: ReadonlySet<string> = new Set([
  "start",
  "pause",
  "resume",
  "resume_without_addons",
  "stop",
]);

/** How long a Stop or Pause waits for a channel before it says it did not reach the connector
 * (ux-notes 22.2 S1, Proposal D1). */
export const STOP_REACH_MS = 10_000;

/** How long a command waits for the connector's answer. */
export const CLOUD_ANSWER_MS = 10_000;

/** What the cloud transport needs besides its channel. */
export interface CloudDeps {
  /** `machine_job_messages` of the wasm module: the job's `SubmitJob` and chunks as JSON texts. */
  jobMessages: (jobId: string, name: string, text: string, dialect: string, mode: string, stepUm: number | null, tools?: unknown) => string[];
  newJobId: () => string;
  /** The words: `use-the-lan` and the state words as `LinkError` messages. */
  word: (key: string) => string;
  timers?: { set: (run: () => void, ms: number) => unknown; clear: (handle: unknown) => void };
  /** The machine of the profile's record, `null` for none picked (`specs/0177` MM13); absent: the
   * connector's only one. */
  machine?: () => string | null;
  /** Whether a connector `version` is at least the app's minimum (criterion 83); absent: all are. */
  versionOk?: (version: string) => boolean;
  /** "Update the connector: Laser PC runs 0.4.2, this app needs 0.5.0 or newer." */
  updateText?: (connector: string, has: string) => string;
  /** The footer's Send job...: a job file the person picks, its name and text; `null` when the
   * pick was cancelled, `"unreadable"` when the file could not be read. Absent: the LAN only. */
  pickFile?: () => Promise<{ name: string; text: string } | null | "unreadable">;
  /** What Send job... does with the picked file (`machine_file_check` of the wasm module, `specs/bkdk`
   * S1b-C30, S1b-C31): sent as it is, sent as a canonical job, or refused in the app's words.
   * `canonical` is the connector's `formats.canonical` in `Machines`, `null` when it named none. Required:
   * an E1 file must never go as G-code because nothing was wired. */
  fileCheck: (text: string, canonical: number[] | null) => { kind: "plain" } | { kind: "canonical" } | { kind: "refused"; text: string };
}

/** The lines of a job file as the connector counts them: the non-empty ones. */
export function fileLines(text: string): number {
  return text.split(/\r?\n/).filter((line) => line.trim() !== "").length;
}

/** How long a lost watched channel waits before it opens again (the built 5 s, criterion 82). */
export const CLOUD_RETRY_MS = 5_000;
/** How long a start held for the keyring waits for the entries before it is sent once more. */
export const KEYRING_RETRY_MS = 1_000;

const REAL_TIMERS = {
  set: (run: () => void, ms: number) => setTimeout(run, ms),
  clear: (handle: unknown) => clearTimeout(handle as ReturnType<typeof setTimeout>),
};

/** The `LinkError` of a channel that did not open: its state's word. */
export function stateError(state: CloudState, word: (key: string) => string): LinkError {
  const key: Record<CloudState, string> = {
    connecting: "connecting",
    ready: "connecting",
    lost: "connection-lost",
    offline: "machine-offline",
    notVerified: "not-verified",
    ownerDisabled: "owner-disabled-word",
    deleted: "deleted-word",
    removed: "removed-word",
    enrolledElsewhere: "enrolled-elsewhere-word",
    cloudTooOld: "cloud-too-old",
    connectorTooOld: "cloud-too-old",
  };
  // An older connector lists nothing; the row says what the LAN path says.
  if (state === "connectorTooOld") return { kind: "protocolMismatch", connector: 1 };
  return { kind: "other", message: word(key[state]) };
}

/** The message a job button sends through the cloud; `null` for one the cloud does not carry or
 * a Start without a Ready job (the host's `command_message`). */
export function cloudCommand(command: string, status: StatusMessage | null): { message: ConnectorMessage; priority: boolean } | null {
  switch (command) {
    case "start": {
      const jobId = status?.state.name === "Ready" || status?.state.name === "AwaitingLocalStart" ? status.job?.job_id : null;
      return jobId ? { message: { type: "Start", job_id: jobId }, priority: false } : null;
    }
    case "pause":
      return { message: { type: "Pause" }, priority: true };
    case "resume":
      return { message: { type: "Resume", skip_addons: false }, priority: false };
    case "resume_without_addons":
      return { message: { type: "Resume", skip_addons: true }, priority: false };
    case "stop":
      return { message: { type: "Stop" }, priority: true };
    default:
      return null;
  }
}

/** A job-list call as its connector message (the host's `list_message`). */
export function cloudListMessage(call: { kind: string; jobId: string; from?: number; to?: number; on?: boolean }): ConnectorMessage | null {
  switch (call.kind) {
    case "move":
      return { type: "MoveJob", job_id: call.jobId, from: call.from, to: call.to };
    case "remove":
      return { type: "RemoveJob", job_id: call.jobId };
    case "runNext":
      return { type: "SetRunNext", job_id: call.jobId, on: call.on === true };
    default:
      return null;
  }
}

/** The profile's cloud transport over `channel`: the host's commands in the host's shapes. */
export function createCloudTransport(profileId: string, channel: CloudChannel, deps: CloudDeps): ConnectorTransport {
  const timers = deps.timers ?? REAL_TIMERS;
  let last: StatusMessage | null = null;
  let watching: (() => void) | null = null;
  let retry: unknown = null;
  /** The connector's name and version from the last opening (criterion 83). */
  let greeted: { name: string; version: string } | null = null;
  /** The controller's dialect and mode from the last opening: a job file is what it speaks. */
  let controller: ControllerInfo | null = null;
  /** The canonical versions the machine takes, from the last opening; `null` when it named none. */
  let canonicalVersions: number[] | null = null;

  /** The refusal of a job or a start to a connector older than the minimum, else `null`. */
  const outdated = (): LinkError | null => {
    if (!greeted || !deps.versionOk || greeted.version === "" || deps.versionOk(greeted.version)) return null;
    return { kind: "other", message: deps.updateText?.(greeted.name, greeted.version) ?? deps.word("update-word") };
  };

  /** The profile's machine; `undefined` for the connector's only one. */
  const own = (): string | null | undefined => deps.machine?.();
  /** Whether `message` is about the profile's machine or about the connector itself. */
  const isMine = (message: ConnectorMessage) => own() === undefined || message.machine === undefined || message.machine === own();
  /** `message` naming the profile's machine. */
  const named = (message: ConnectorMessage): ConnectorMessage => {
    const machine = own();
    return machine ? { ...message, machine } : message;
  };

  /** `greeting` as the profile's machine has it: its status, controller, formats and frames. */
  const ownGreeting = (greeting: CloudGreeting): CloudGreeting => {
    const machine = own();
    if (machine === undefined) return greeting;
    const entry = greeting.machines?.find((m) => m.id === machine);
    return {
      ...greeting,
      status: (entry && greeting.statuses?.[entry.id]) ?? null,
      controllerInfo: (entry?.controller ?? null) as CloudGreeting["controllerInfo"],
      formats: entry?.formats ?? null,
      frame: entry?.frame ?? null,
    };
  };
  /** Keeps what the opening said of the profile's machine. */
  const remembers = (opened: CloudGreeting) => {
    last = opened.status;
    greeted = { name: opened.connectorName, version: opened.version };
    controller = (opened.controllerInfo ?? null) as ControllerInfo | null;
    canonicalVersions = opened.formats?.canonical ?? null;
  };
  /** Why the profile has no machine at the connector, `null` when it has one. */
  const machineErrorOf = (opened: CloudGreeting): LinkError | null => {
    const machine = own();
    if (machine === null) return { kind: "noMachinePicked" };
    return machine === undefined || opened.machines?.some((m) => m.id === machine) ? null : { kind: "machineRemoved" };
  };

  /** Opens the channel unless the profile's machine is known on it; why there is none, else
   * `null`. Nothing is sent then. */
  const notReady = async (ms?: number): Promise<LinkError | null> => {
    if (own() === null) return { kind: "noMachinePicked" };
    if (channel.state() === "ready" && last !== null) return null;
    const answered = await channel.open(ms);
    if (typeof answered === "string") return stateError(answered, deps.word);
    const opened = ownGreeting(answered);
    remembers(opened);
    return machineErrorOf(opened);
  };

  const lanOnly = (): LinkError => ({ kind: "other", message: deps.word("use-the-lan") });

  /** Waits for the first message `pick` takes, or `null` after `ms` or when the channel ends. */
  const next = <T,>(pick: (message: ConnectorMessage) => T | null, ms = CLOUD_ANSWER_MS): Promise<T | null> =>
    new Promise((resolve) => {
      let done = false;
      const finish = (value: T | null) => {
        if (done) return;
        done = true;
        off();
        timers.clear(timer);
        resolve(value);
      };
      const off = channel.subscribe((event) => {
        if ("state" in event) {
          if (event.state !== "ready") finish(null);
          return;
        }
        const taken = isMine(event.message) ? pick(event.message) : null;
        if (taken !== null) finish(taken);
      });
      const timer = timers.set(() => finish(null), ms);
    });

  const remember = (message: ConnectorMessage) => {
    if (message.type === "Status" && isMine(message)) last = message as unknown as StatusMessage;
  };
  // A command builds on the last status the connector sent, watched or not (a Start needs its
  // Ready job).
  channel.subscribe((event) => {
    if ("message" in event) remember(event.message);
    // What the last opening said of the machine ends with it.
    else if (event.state !== "ready") last = null;
  });

  const test = async (): Promise<TestAnswer> => {
    const answered = await channel.open();
    if (typeof answered === "string") return { kind: "failed", error: stateError(answered, deps.word) } as TestAnswer;
    const opened = ownGreeting(answered);
    remembers(opened);
    const machineError = machineErrorOf(opened);
    return {
      kind: "connected",
      controller: null,
      controllerInfo: opened.controllerInfo,
      protocol: opened.protocol,
      version: opened.version,
      connectorName: opened.connectorName,
      ...(opened.machines ? { machines: opened.machines } : {}),
      status: opened.status,
      ...(machineError ? { machineError } : {}),
      role: opened.role,
      clientName: opened.clientName,
      ownerLabel: opened.ownerLabel,
      canonical: opened.formats?.canonical ?? null,
      configFormats: opened.formats?.config ?? null,
      // The connector's word, as on the LAN: a loop's press through the cloud is refused there
      // with "Use the local network", as Frame's is (`specs/0140` adrs P2).
      frameLoop: opened.frame ? opened.frame.looped : null,
      framePowerCap: opened.frame ? opened.frame.power_cap_permille : null,
    } as TestAnswer;
  };

  /** Whether `GetMachineConfig` was asked on this connection and its answer is awaited. */
  let askedConfig = false;
  /** Asks the connector for its machine config (any paired client may): a client that never reads
   * it would send its own copy's text to a connector that translates with its own setup. Only a
   * connector that announced canonical versions knows the message (`specs/bkdk` S1b-C3). */
  const askConfig = () => {
    const announced = (canonicalVersions?.length ?? 0) > 0 || (controller?.dialect_keys ?? null) !== null;
    if (!announced || channel.state() !== "ready") return;
    askedConfig = true;
    channel.send(named({ type: "GetMachineConfig" }));
  };

  const watch = () => {
    if (watching) return;
    watching = channel.subscribe((event) => {
      if ("state" in event) {
        if (event.state === "ready") askConfig();
        if (event.state !== "ready" && event.state !== "connecting") {
          cloudEvents.emit("connector-event", { profileId, kind: "lost" });
          // While watched, a lost channel opens again by itself; its first Status replaces the
          // job block (criteria 82, 117). A channel that did not verify waits on its own (D10).
          if (retry === null) {
            retry = timers.set(() => {
              retry = null;
              if (watching !== null) void channel.open();
            }, CLOUD_RETRY_MS);
          }
        }
        return;
      }
      const message = event.message;
      if (message.type === "Machines") {
        const machines = (message.machines ?? []) as MachineSummary[];
        cloudEvents.emit("connector-event", { profileId, kind: "machines", machines });
        const machine = own();
        if (machine && !machines.some((m) => m.id === machine)) {
          last = null;
          cloudEvents.emit("connector-event", { profileId, kind: "failed", error: { kind: "machineRemoved" } });
        }
        return;
      }
      if (!isMine(message)) return;
      remember(message);
      if (message.type === "Status") cloudEvents.emit("connector-event", { profileId, kind: "status", status: message });
      if (message.type === "JobList") cloudEvents.emit("connector-event", { profileId, kind: "jobList", list: message });
      if (message.type === "MachineConfig") {
        askedConfig = false;
        cloudEvents.emit("connector-event", { profileId, kind: "machineConfig", config: message });
      }
      // A connector that predates the config answers the question with `UnknownType`.
      if (message.type === "Error" && message.code === "UnknownType" && askedConfig) {
        askedConfig = false;
        cloudEvents.emit("connector-event", { profileId, kind: "machineConfigUnsupported" });
      }
    });
    askConfig();
  };

  const command = async (name: string, again = true): Promise<CommandAnswer> => {
    if (!CLOUD_JOB_COMMANDS.has(name)) return { kind: "failed", error: lanOnly() };
    const closed = await notReady(name === "stop" || name === "pause" ? STOP_REACH_MS : undefined);
    if (closed !== null) return { kind: "failed", error: closed };
    // Stop, Pause and status work on an old connector; a start does not (criterion 83).
    const old = name === "start" || name === "resume" || name === "resume_without_addons" ? outdated() : null;
    if (old !== null) return { kind: "failed", error: old };
    const built = cloudCommand(name, last);
    if (built === null) return { kind: "wrongState" };
    const before = last?.state.name ?? null;
    const answer = next<CommandAnswer | "keyringBehind">((message) => {
      if (message.type === "Error") {
        const code = message.code;
        // The channel hands the entries over at this error; the start goes once more (75).
        if (code === "KeyringBehind") return "keyringBehind";
        if (code === "WrongState") return { kind: "wrongState" };
        if (code === "UnknownJob") return { kind: "unknownJob" };
        if (code === "HomeRequired") return { kind: "homeRequired" };
        return { kind: "failed", error: { kind: "other", message: String(message.message ?? code) } };
      }
      if (message.type === "Status" && (message as unknown as StatusMessage).state.name !== before) return { kind: "done" };
      return null;
    });
    channel.send(named(built.message), built.priority);
    const answered = await answer;
    if (answered === "keyringBehind") {
      if (!again) return { kind: "failed", error: { kind: "other", message: String(deps.word("keyring-behind")) } };
      await new Promise<void>((resolve) => timers.set(resolve, KEYRING_RETRY_MS));
      return command(name, false);
    }
    return answered ?? { kind: "failed", error: stateError(channel.state() === "ready" ? "lost" : channel.state(), deps.word) };
  };

  const sendPage = async (args: Record<string, unknown>, bytes: Uint8Array | undefined): Promise<PageSendAnswer> => {
    const closed = await notReady();
    if (closed !== null) return { kind: "failed", error: closed };
    const old = outdated();
    if (old !== null) return { kind: "failed", error: old };
    const jobId = deps.newJobId();
    const text = new TextDecoder().decode(bytes ?? new Uint8Array());
    const texts = deps.jobMessages(
      jobId,
      String(args.name ?? "job"),
      text,
      String(args.dialect ?? "gcode"),
      typeof args.mode === "string" ? args.mode : "",
      typeof args.stepUm === "number" ? args.stepUm : null,
      args.tools ?? null,
    );
    if (texts.length === 0) return { kind: "failed", error: { kind: "other", message: "Connector error" } };
    const resolution = next<Resolution>((message) => {
      if (message.job_id !== jobId) return null;
      if (message.type === "JobAccepted") return { kind: "accepted" };
      if (message.type === "JobRejected") return { kind: "rejected", reason: String(message.reason), ...detailText(message.detail) };
      return null;
    }, CLOUD_ANSWER_MS * 6);
    cloudEvents.emit("connector-event", { profileId, kind: "sendStarted", jobId, lines: 0, bytes: text.length });
    for (const part of texts) channel.send(named(JSON.parse(part) as ConnectorMessage));
    const resolved = await resolution;
    if (resolved === null) return { kind: "unresolved", error: stateError(channel.state() === "ready" ? "lost" : channel.state(), deps.word) };
    let start: StartAnswer | undefined;
    if (args.start === true && resolved.kind === "accepted") {
      const started = next<StartAnswer>((message) => {
        if (message.type === "Error") return { kind: "notStarted", reason: String(message.code) };
        if (message.type === "Status" && (message as unknown as StatusMessage).state.name !== "Ready") return { kind: "started" };
        return null;
      });
      channel.send(named({ type: "Start", job_id: jobId }));
      start = (await started) ?? { kind: "noAnswer" };
    }
    return { kind: "resolved", jobId, resolution: resolved, start };
  };

  /** Send job... through the cloud: the picked file's text as one job (the host's
   * `connector_send_job` answers, `0064` §8). */
  const sendFile = async (): Promise<SendAnswer> => {
    if (!deps.pickFile) return { kind: "failed", error: lanOnly() };
    const picked = await deps.pickFile();
    if (picked === null) return { kind: "cancelled" };
    if (picked === "unreadable") return { kind: "unreadable", name: "" };
    const { name, text } = picked;
    cloudEvents.emit("connector-event", { profileId, kind: "sending", name });
    const closed = await notReady();
    if (closed !== null) return { kind: "failed", error: closed };
    const old = outdated();
    if (old !== null) return { kind: "failed", error: old };
    const jobId = deps.newJobId();
    let dialect: string = controller?.dialect ?? "gcode";
    let mode = controller?.mode ?? "";
    // A file that begins with the E1 line is a canonical job, any other file is sent as it is; a
    // canonical file the connector cannot read is refused here and never sent as G-code.
    const check = deps.fileCheck(text, canonicalVersions);
    if (check.kind === "refused") return { kind: "rejected", name, reason: "NotCanonical", text: check.text };
    if (check.kind === "canonical") {
      dialect = "rs274ngc";
      mode = "";
    }
    const texts = deps.jobMessages(jobId, name, text, dialect, mode, null);
    if (texts.length === 0) return { kind: "unreadable", name };
    const resolution = next<Resolution>((message) => {
      if (message.job_id !== jobId) return null;
      if (message.type === "JobAccepted") return { kind: "accepted" };
      if (message.type === "JobRejected") return { kind: "rejected", reason: String(message.reason), ...detailText(message.detail) };
      return null;
    }, CLOUD_ANSWER_MS * 6);
    for (const part of texts) channel.send(named(JSON.parse(part) as ConnectorMessage));
    const resolved = await resolution;
    if (resolved === null) return { kind: "failed", error: stateError(channel.state() === "ready" ? "lost" : channel.state(), deps.word) };
    if (resolved.kind === "rejected") return { kind: "rejected", name, reason: resolved.reason, ...(resolved.text === undefined ? {} : { text: resolved.text }) };
    return { kind: "ready", name, lines: fileLines(text), bytes: new TextEncoder().encode(text).length };
  };

  const listCommand = async (args: Record<string, unknown>): Promise<{ kind: string; error?: LinkError; cause?: string }> => {
    const call = args.call as { kind: string; jobId: string; from?: number; to?: number; on?: boolean } | undefined;
    const message = call ? cloudListMessage(call) : null;
    if (message === null) return { kind: "failed", error: lanOnly() };
    const closed = await notReady();
    if (closed !== null) return { kind: "failed", error: closed };
    const answer = next<{ kind: string; cause?: string }>((reply) => {
      if (reply.type === "JobList") return { kind: "done" };
      if (reply.type === "Error") return reply.code === "OwnerRequired" ? { kind: "ownerRequired" } : { kind: "refused", cause: String(reply.message ?? "") };
      return null;
    });
    channel.send(named(message));
    return (await answer) ?? { kind: "failed", error: stateError("lost", deps.word) };
  };

  return {
    kind: "cloud",
    invoke: async <T,>(name: string, args?: Record<string, unknown>, bytes?: Uint8Array): Promise<T> => {
      const a = args ?? {};
      switch (name) {
        case "connector_pairing": {
          const record = channel.record();
          return (record
            ? { kind: "paired", connectorName: record.name, fingerprint: record.fingerprint }
            : { kind: "none" }) as T;
        }
        case "connector_test":
          return (await test()) as T;
        case "connector_watch":
          watch();
          return undefined as T;
        case "connector_unwatch":
          watching?.();
          watching = null;
          if (retry !== null) timers.clear(retry);
          retry = null;
          return undefined as T;
        case "connector_command":
          return (await command(String(a.command ?? ""))) as T;
        case "connector_list_command":
          return (await listCommand(a)) as T;
        case "connector_send_page_job":
          return (await sendPage(a, bytes)) as T;
        case "connector_send_job":
          return (await sendFile()) as T;
        default:
          throw new Error(deps.word("use-the-lan"));
      }
    },
    listen: (event, handler) => Promise.resolve(cloudEvents.listen(event, handler)),
  };
}

/** The path rule (criterion 92, adrs.md §d.2.12): the browser always goes through the cloud; the
 * desktop uses the local network when it holds a LAN pairing of the same connector (the pinned key
 * hash equals the record's `lan_spki_sha256`) and the LAN test answered within 2 s. */
export function choosePath(input: { browser: boolean; enrolled: boolean; lanSameConnector: boolean; lanAnswered: boolean }): TransportKind {
  if (!input.enrolled) return "host";
  if (input.browser) return "cloud";
  return input.lanSameConnector && input.lanAnswered ? "host" : "cloud";
}

/** How long the desktop's LAN test may take before the cloud is used (criterion 92). */
export const LAN_TEST_MS = 2_000;

/** Whether a LAN pairing's key fingerprint (`0064`'s form: the first 16 bytes of the pinned SPKI
 * hash as grouped hex) begins the record's `lan_spki_sha256` (64 hex). Only the path is chosen by
 * it: the LAN path still checks its full pin, the cloud path the Noise handshake (Proposal). */
export function sameConnector(lanFingerprint: string | null, recordSpki: string | null): boolean {
  if (lanFingerprint === null || recordSpki === null) return false;
  const a = lanFingerprint.replace(/[^0-9a-fA-F]/g, "").toLowerCase();
  const b = recordSpki.replace(/[^0-9a-fA-F]/g, "").toLowerCase();
  return a.length === 32 && b.length === 64 && b.startsWith(a);
}

/** The session the trust block shows for a cloud greeting. */
export function cloudSession(greeting: CloudGreeting): Session {
  return { role: greeting.role, clientName: greeting.clientName, ownerLabel: greeting.ownerLabel };
}
