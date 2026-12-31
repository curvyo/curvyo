// What the link store knows of one profile (`specs/0177` plan D3): what concerns its connector,
// apart from what concerns the one machine it holds there, which a new pick starts over. No React
// and no `@/` import, so the tests load it without a bundler.
import type { ControllerInfo, LinkError, MachineSummary, Session, StatusMessage } from "./connectorText.ts";
import type { JobListMessage } from "./jobList.ts";
import { type AddonsSlot, NO_ADDONS } from "./addonsView.ts";
import { NO_SERVICE, type ServiceSlot } from "./serviceState.ts";

/** The one press of a profile's connector controls that waits for its answer; the others of the
 * Machine block and the Machine controls footer are greyed meanwhile (`specs/0118` M11). */
export type Busy =
  | "test"
  | "pair"
  | "send"
  | "start"
  | "resume"
  | "resume_without_addons"
  | "pause"
  | "stop"
  | "unlock"
  | "home"
  | "frame";

/** What the page knows of the pairing of a profile; `unknown` until it was read. */
export type Link = "unknown" | "paired" | "not_paired" | "no_longer_paired" | "key_changed";

/** A job this app sent in this run; the connector's `Status` carries no name (protocol 0). */
export interface HeldJob {
  name: string;
  lines: number;
  bytes: number;
  /** The connector's id for it, known for a page send at once and for a manual send once the
   * `Ready` status was seen. */
  jobId: string | null;
}

/** What the page knows of the connector of a profile. */
export interface ConnectionEntry {
  link: Link;
  paired: { connectorName: string; fingerprint: string; thisComputer?: boolean } | null;
  noStore: boolean;
  /** The last test reached a connector in maintenance mode, which takes no pairing. */
  maintenance: boolean;
  /** What that connector showed: its key, how long its setup window stays open, its ports. */
  maintenanceInfo: { fingerprint: string; closesInS: number; ports: string[] } | null;
  keyChanged: { stored: string; presented: string } | null;
  /** A status read runs. */
  reading: boolean;
  /** Why the last status read failed; `null` after a read that connected. */
  readError: LinkError | null;
  /** The connector's machines as last heard; `null` before (`specs/0177` criterion 19). */
  machines: MachineSummary[] | null;
  /** What the last pairing said of the connector's key and machines, for the session's
   * `paired_again`. */
  pairedAgain: { newKey: boolean; machines: string[] } | null;
  /** This app's role and name and the owner label, from the last connection test or status read
   * (`specs/0128` A26); not stored. */
  session: Session | null;
  /** The connector answers right now, so what `machines` says is current: set by a connected test
   * or a pushed list, cleared by a drop or a failed one. No state is drawn without it. */
  live: boolean;
}

/** What the page knows of the profile's machine there; a new pick starts all of it over. */
export interface MachineEntry {
  status: StatusMessage | null;
  /** The connector's job list (`specs/0132`): its last push, `null` before the first. */
  jobList: JobListMessage | null;
  /** The connector's maintenance tasks (`specs/zxzg-machine-maintenance`). */
  service: ServiceSlot;
  /** The add-ons the connector drives by hooks (`specs/qg91-machine-heads` criterion 43). */
  addons: AddonsSlot;
  /** The machine config the connector holds, as the message it sent, `"unsupported"` for a
   * connector that predates it, `null` before the first answer (`specs/bkdk` S1b-C3). */
  machineConfig: unknown;
  /** The machine's tool table the connector holds, as the message it sent, `"unsupported"` for a
   * connector that predates it, `null` before the first answer (`specs/cac8` slice 4, C21). */
  toolTable: unknown;
  /** What the connector's controller reported at its last identify (`specs/0127` G19). */
  controller: ControllerInfo | null;
  /** The canonical versions the connector reads (`formats.canonical` in `Machines`, `specs/bkdk`
   * S1b-C36), `null` while unknown or when it names none. */
  canonical: number[] | null;
  /** The machine config versions the connector reads (`formats.config` in `Machines`, `specs/bkdk`
   * S2-C13); `null` while unknown or for format 1 only. */
  configFormats: number[] | null;
  /** Whether the machine loops a frame with its controller (`frame.looped` in `Machines`, ADR
   * zc4t); `null` while unknown and from an older connector. Loop greys unless true (`specs/0140` LP3). */
  frameLoop: boolean | null;
  /** The machine's frame power cap in per mille (`frame` in `Machines`, `specs/0140` criterion 2):
   * above 0 where a powered frame may go out; `null` from an older connector. */
  framePowerCap: number | null;
  /** The connection dropped while a job was in flight; the last values stay. */
  lost: boolean;
  held: HeldJob | null;
  /** The id of the job the last send from a page left at the connector. */
  pageJobId: string | null;
  /** The name of the job being sent, from a page or from the manual "Send job". */
  sendingName: string | null;
  /** A page's send is running: from the press to the connector's answer. */
  pageSend: { token: number; name: string } | null;
  /** How the last page send failed, until the next send or a state change. */
  sendFailure: { text: string; atState: string | null } | null;
  /** A page send that asked for a start runs, from the press to the host's answer (`0134`). */
  startStep: boolean;
  /** Why the page's job was accepted but not started; shown only while that job is `Ready`
   * (`0134` SS6, architect S3). */
  notStarted: { jobId: string; text: string } | null;
  /** The page's job whose start the connector took, while the status still reads it `Ready`: its
   * Ready line is not said in between (`0134` UX P8). */
  startedJob: string | null;
  /** A hand switch of an output was sent while this job is held (cleared when the hold ends): a
   * failure after the next Resume is the restore's (`specs/bkdk` S2b-C12). */
  handSwitched: boolean;
  /** The press that waits for its answer, in either place. */
  busy: Busy | null;
  /** `noMachinePicked` or `machineRemoved` while the connector answers without the profile's
   * machine (`specs/0177` criteria 21, 41). */
  machineError: LinkError | null;
  /** A member's waiting request that someone else discarded: its job's name, until the next
   * state change, send or test (`specs/0128` UX notes V16). */
  discarded: string | null;
  /** The state now showing began with this app's own Stop: a restart that ended before its line
   * then shows no "Not started" line here (`specs/0118` W74). */
  stoppedHere: boolean;
}

/** What the page shows of one profile's connector. */
export type LinkEntry = ConnectionEntry & MachineEntry;

const EMPTY_CONNECTION: ConnectionEntry = {
  link: "unknown",
  paired: null,
  noStore: false,
  maintenance: false,
  maintenanceInfo: null,
  keyChanged: null,
  reading: false,
  readError: null,
  machines: null,
  pairedAgain: null,
  session: null,
  live: false,
};

export const EMPTY_MACHINE: MachineEntry = {
  status: null,
  jobList: null,
  service: NO_SERVICE,
  addons: NO_ADDONS,
  machineConfig: null,
  toolTable: null,
  controller: null,
  canonical: null,
  configFormats: null,
  frameLoop: null,
  framePowerCap: null,
  lost: false,
  held: null,
  pageJobId: null,
  sendingName: null,
  pageSend: null,
  sendFailure: null,
  startStep: false,
  notStarted: null,
  startedJob: null,
  handSwitched: false,
  busy: null,
  machineError: null,
  discarded: null,
  stoppedHere: false,
};

export const EMPTY_ENTRY: LinkEntry = { ...EMPTY_CONNECTION, ...EMPTY_MACHINE };
