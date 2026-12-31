// The form of the "Connector program" group (`specs/0169-connector-launch`, UX notes sections 3 to
// 9): the settings the desktop app writes into `connector.toml`, their refusals, the Start and
// Stop button table, the one-port rule and the text the browser build lets the maker copy. The
// ranges and words are those of `curvyo-connector-core`'s `launch` module; the fixtures of
// `curvyo-connector-io/tests/fixtures/config/launch_0169/` hold both to it. No React and no `@/`
// import, so the tests load it without a bundler.

export type LogLevel = "error" | "warn" | "info" | "debug";

/** What the host stores and starts with (`LocalSettings` of the host). */
export interface HostSettings {
  /** The connector's name; `null` keeps the file's name (this computer's form never sets it). */
  name?: string | null;
  /** A Mill (`spindle = true`), not a laser. Always sent: a file's flag is not kept by the host. */
  spindle: boolean;
  port: string | null;
  /** A network machine (`grbl-tcp`); it wins over `port`. */
  network: { host: string; port: number } | null;
  /** Announce the connector on the local network. */
  advertise: boolean;
  baud: number;
  listenPort: number;
  reachable: boolean;
  requireHome: boolean;
  logLevel: LogLevel;
  homingTimeoutS: number;
}

/** No pick yet, the fake controller, a serial port or a network machine (`specs/0173`). */
export type Controller = "none" | "fake" | "serial" | "network";

/** The machine drives a beam or a spindle (`specs/crx6`): Laser writes no key, Mill `spindle = true`.
 * The ids are the kinds' own, not a branch of the shell on the process. */
export type MachineKind = "beam" | "mill";

/** What the maker calls each kind. */
export const KIND_NAMES: Readonly<Record<MachineKind, string>> = { beam: "Laser", mill: "Mill" };

/** The rows of the group as the maker sees them. */
export interface Form {
  /** The connector's name; only the form of a connector on another computer shows it. */
  name: string;
  machineKind: MachineKind;
  controller: Controller;
  port: string;
  /** The network machine's host, kept while another controller is chosen. */
  host: string;
  /** The network machine's port as typed; empty until the maker names it (NW3: no default). */
  networkPort: string;
  baud: number;
  listenPort: number;
  reachable: boolean;
  /** Announce on the local network; kept while Reachable is off and the switch is hidden. */
  advertise: boolean;
  requireHome: boolean;
  logLevel: LogLevel;
  homingTimeout: number;
}

export const DEFAULT_LISTEN_PORT = 7447;
export const DEFAULT_BAUD = 115_200;
export const DEFAULT_HOMING_TIMEOUT = 120;
export const FAKE_NAME = "Fake controller (no machine)";
export const NETWORK_NAME = "Network machine";
/** The row that lets the maker type a port detection does not find. */
export const OTHER_PORT_NAME = "Other port…";
/** The one command the browser build shows. */
export const COMMAND = "curvyo-connector-server";
export const APPLIES_AT_NEXT_START = "Applies at the next start";
export const NOT_FOUND = "Not found";
export const NO_PORTS = "No ports found";

export const DEFAULT_FORM: Form = {
  name: "",
  machineKind: "beam",
  controller: "none",
  port: "",
  host: "",
  networkPort: "",
  baud: DEFAULT_BAUD,
  listenPort: DEFAULT_LISTEN_PORT,
  reachable: false,
  advertise: true,
  requireHome: false,
  logLevel: "info",
  homingTimeout: DEFAULT_HOMING_TIMEOUT,
};

/** A setting the connector would refuse, in the order the rows are shown. */
export type Issue =
  | "name"
  | "listenPort"
  | "serialPort"
  | "networkHost"
  | "hostInvalid"
  | "noPort"
  | "networkPort"
  | "used"
  | "baud"
  | "homingTimeout";

const CAUSES: Record<Issue, string> = {
  name: "Name is invalid",
  listenPort: "Listen port is invalid",
  serialPort: "No controller",
  networkHost: "No host",
  hostInvalid: "Host is invalid",
  noPort: "No port",
  networkPort: "Port is invalid",
  used: "Used by another machine",
  baud: "Baud rate is invalid",
  homingTimeout: "Homing timeout is invalid",
};
const RANGES: Record<Issue, string> = {
  name: "1 to 64 characters",
  listenPort: "1 to 65535",
  serialPort: "Choose a controller",
  networkHost: "Enter a host name or IP address",
  hostInvalid: "Enter a host name or IP address",
  noPort: "Enter a port",
  networkPort: "1 to 65535",
  used: "Used by another machine",
  baud: "1 to 4,000,000",
  homingTimeout: "10 to 3600 seconds",
};

/** Why Start is greyed: the tooltip's second line. */
export function startCause(issue: Issue): string {
  return CAUSES[issue];
}

/** What the refused field says in place. */
export function rangeText(issue: Issue): string {
  return RANGES[issue];
}

function inRange(value: number, low: number, high: number): boolean {
  return Number.isInteger(value) && value >= low && value <= high;
}

/** A host name or address the connector takes (core's `check_host`): 1 to 253 bytes, no space or
 * control character, no zone id, a colon only in a bare IPv6 address. */
export function hostValid(host: string): boolean {
  if (host === "" || new TextEncoder().encode(host).length > 253) return false;
  if (/[\s%]/.test(host) || Array.from(host).some(isControl)) return false;
  if (!host.includes(":")) return true;
  return /^[0-9a-fA-F:.]+$/.test(host) && host.split(":").length > 2;
}

/** A connector name the connector takes (core's `check_text`): 1 to 64 characters, no control character. */
export function nameValid(name: string): boolean {
  const chars = Array.from(name);
  return chars.length >= 1 && chars.length <= 64 && !chars.some(isControl);
}

/** A typed port, 1 to 65535; `null` when it is none. */
export function parsePort(text: string): number | null {
  const plain = text.trim();
  if (!/^\d{1,5}$/.test(plain)) return null;
  const port = Number(plain);
  return inRange(port, 1, 65_535) ? port : null;
}

/** The first setting the connector would refuse; `null` when all are fine. With no controller
 * picked yet Start has none to start with. `remote`: the form of a connector on another computer,
 * which has a Name and no Listen port. */
export function issueOf(form: Form, remote = false): Issue | null {
  if (remote && !nameValid(form.name)) return "name";
  if (!remote && !inRange(form.listenPort, 1, 65_535)) return "listenPort";
  if (form.controller === "none" || (form.controller === "serial" && form.port === "")) return "serialPort";
  if (form.controller === "network") {
    if (form.host === "") return "networkHost";
    if (!hostValid(form.host)) return "hostInvalid";
    if (form.networkPort.trim() === "") return "noPort";
    if (parsePort(form.networkPort) === null) return "networkPort";
    if (!inRange(form.homingTimeout, 10, 3600)) return "homingTimeout";
  }
  if (form.controller === "serial") {
    if (!inRange(form.baud, 1, 4_000_000)) return "baud";
    if (!inRange(form.homingTimeout, 10, 3600)) return "homingTimeout";
  }
  return null;
}

/** What a typed Host becomes: a pasted `host:port`, `name:23` or `[v6]:23` splits into the
 * address and its port (NW4); a bare IPv6 address stays whole; a zone id is refused. */
export function splitHostPaste(text: string): { host: string; port?: string } | { error: string } {
  const t = text.trim();
  if (t.includes("%")) return { error: "Zone ids are not supported" };
  const bracket = /^\[([^\]]+)\]:(\d+)$/.exec(t);
  if (bracket) return { host: bracket[1], port: bracket[2] };
  const bare = /^\[([^\]]+)\]$/.exec(t);
  if (bare) return { host: bare[1] };
  const plain = /^([^:\s]+):(\d+)$/.exec(t);
  if (plain) return { host: plain[1], port: plain[2] };
  return { host: t };
}

/** `host:port` as a pick row's detail; an IPv6 address is bracketed. */
function networkDetail(form: Form): string {
  if (form.host === "" || form.networkPort.trim() === "") return "";
  return `${form.host.includes(":") ? `[${form.host}]` : form.host}:${form.networkPort.trim()}`;
}

/** A typed whole number ("115,200" and "115 200" read as 115200); `null` when it is not one. */
export function parseCount(text: string): number | null {
  const plain = text.replace(/[\s,]/g, "");
  return /^\d{1,9}$/.test(plain) ? Number(plain) : null;
}

/** 115200 as "115,200". */
export function formatCount(value: number): string {
  return String(value).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

/** The form for the settings the host read from the file; a fake controller shows no baud rate. */
export function formOf(host: HostSettings): Form {
  return {
    name: host.name ?? "",
    machineKind: host.spindle ? "mill" : "beam",
    controller: host.network !== null ? "network" : host.port === null ? "fake" : "serial",
    port: host.port ?? "",
    host: host.network?.host ?? "",
    networkPort: host.network === null ? "" : String(host.network.port),
    baud: host.baud,
    listenPort: host.listenPort,
    reachable: host.reachable,
    advertise: host.advertise,
    requireHome: host.requireHome,
    logLevel: host.logLevel,
    homingTimeout: host.homingTimeoutS,
  };
}

/** What Start or an Apply sends; `null` while no controller is picked. The name goes only with
 * `withName` (another computer's connector); the host keeps this computer's own. */
export function hostOf(form: Form, withName = false): HostSettings | null {
  if (form.controller === "none") return null;
  return {
    name: withName ? form.name : null,
    spindle: form.machineKind === "mill",
    port: form.controller === "serial" ? form.port : null,
    network: form.controller === "network" ? { host: form.host, port: parsePort(form.networkPort) ?? 0 } : null,
    advertise: form.advertise,
    baud: form.baud,
    listenPort: form.listenPort,
    reachable: form.reachable,
    requireHome: form.requireHome,
    logLevel: form.logLevel,
    homingTimeoutS: form.homingTimeout,
  };
}

/** The values a fake controller does not use are not compared. */
function comparable(form: Form): string {
  const serial = form.controller === "serial";
  const network = form.controller === "network";
  return JSON.stringify([
    form.name,
    form.machineKind,
    form.controller,
    serial ? form.port : "",
    serial ? form.baud : 0,
    network ? form.host : "",
    network ? form.networkPort : "",
    form.listenPort,
    form.reachable,
    form.advertise,
    form.requireHome,
    form.logLevel,
    serial || network ? form.homingTimeout : 0,
  ]);
}

/** Whether two forms differ in a value the connector keeps. */
export function formsDiffer(a: Form, b: Form): boolean {
  return comparable(a) !== comparable(b);
}

/** The Advanced rows that differ from their defaults (the fold's dot, "Changed: ..."). */
export function advancedChanged(form: Form): string[] {
  const changed: string[] = [];
  if ((form.controller === "serial" || form.controller === "network") && form.homingTimeout !== DEFAULT_HOMING_TIMEOUT) changed.push("Homing timeout");
  if (form.logLevel !== "info") changed.push("Log level");
  return changed;
}

export const LOG_LEVELS: ReadonlyArray<{ id: LogLevel; name: string }> = [
  { id: "error", name: "Error" },
  { id: "warn", name: "Warn" },
  { id: "info", name: "Info" },
  { id: "debug", name: "Debug" },
];

// -- the Controller pick ------------------------------------------------------------------

export interface Row {
  id: string;
  name: string;
  detail: string;
  /** "Used by Router": another machine of the connector drives this port, so no pick takes it. */
  status?: string;
  disabled?: boolean;
}

/** Who says that a device is another machine's: "Used by Router", else "" (`specs/0177` criterion 15). */
export interface UsedBy {
  port: (path: string) => string;
  network: (host: string, port: string) => string;
}

export const NOBODY: UsedBy = { port: () => "", network: () => "" };

/** The rows of the Controller list: a chosen port that is not detected first with "Not found",
 * the detected ports, "Other port…", the network machine, the fake controller last (UX notes
 * sections 2.1, 7). */
export function portRows(detected: readonly string[], form: Form, usedBy: UsedBy = NOBODY): Row[] {
  const rows: Row[] = [];
  if (form.controller === "serial" && form.port !== "" && !detected.includes(form.port)) {
    rows.push({ id: `port:${form.port}`, name: form.port, detail: NOT_FOUND });
  }
  for (const path of detected) {
    const status = usedBy.port(path);
    rows.push({ id: `port:${path}`, name: path, detail: "", ...(status === "" ? {} : { status, disabled: true }) });
  }
  rows.push({ id: "other", name: OTHER_PORT_NAME, detail: "" });
  rows.push({ id: "network", name: NETWORK_NAME, detail: networkDetail(form) });
  rows.push({ id: "fake", name: FAKE_NAME, detail: "" });
  return rows;
}

/** The form after a pick: a port brings the baud rate and homing timeout back with their values.
 * "Other port…" alone changes nothing: the typed text does (`typePort`). */
export function pickPort(form: Form, id: string): Form {
  if (id === "other") return form;
  if (id === "fake") return { ...form, controller: "fake" };
  if (id === "network") return { ...form, controller: "network" };
  return { ...form, controller: "serial", port: id.replace(/^port:/, "") };
}

/** The form after a typed serial port; blank text changes nothing. The path is not checked: the
 * connector says when it cannot open it. */
export function typePort(form: Form, text: string): Form {
  const port = text.trim();
  return port === "" ? form : { ...form, controller: "serial", port };
}

/** The whole value of the pick, for its tooltip and accessible name. */
export function controllerFull(form: Form): string {
  return form.controller === "serial" ? form.port : controllerValue(form);
}

/** The value in the button's label; a long path is cut at its start. */
export function controllerValue(form: Form, max = 22): string {
  if (form.controller === "none") return "none";
  if (form.controller === "fake") return FAKE_NAME;
  if (form.controller === "network") return NETWORK_NAME;
  return form.port.length > max ? `…${form.port.slice(form.port.length - max + 1)}` : form.port;
}

/** The first form of a machine whose file does not exist: the stored port when it is detected
 * (criterion 28), else no pick. */
export function seedForm(
  storedPort: string,
  storedBaud: number,
  detected: readonly string[],
  machineKind: MachineKind = "beam",
): Form {
  const base = { ...DEFAULT_FORM, machineKind };
  if (storedPort !== "" && detected.includes(storedPort)) {
    return { ...base, controller: "serial", port: storedPort, baud: inRange(storedBaud, 1, 4_000_000) ? storedBaud : DEFAULT_BAUD };
  }
  return base;
}

/** The kind a fresh form takes from the machine's family: a CNC body is a Mill, any other a Laser. */
export function kindOfFamily(family: string): MachineKind {
  return family === "cnc" ? "mill" : "beam";
}

// -- the one port of the Listen port and a local address ----------------------------------

interface Parsed {
  host: string;
  port: number | null;
}

function parseAddress(address: string): Parsed | null {
  const text = address.trim();
  const v6 = /^\[(.+)\](?::(\d+))?$/.exec(text);
  if (v6) return { host: v6[1], port: v6[2] ? Number(v6[2]) : null };
  if (text === "::1") return { host: "::1", port: null };
  const plain = /^([^:\s]+)(?::(\d+))?$/.exec(text);
  return plain ? { host: plain[1], port: plain[2] ? Number(plain[2]) : null } : null;
}

/** An empty address or one that names this computer (`localhost`, `127.0.0.1`, `::1`). */
export function isThisComputer(address: string): boolean {
  if (address.trim() === "") return true;
  const parsed = parseAddress(address);
  return parsed !== null && ["localhost", "127.0.0.1", "::1"].includes(parsed.host.toLowerCase());
}

/** The port a local address names, `null` when it names none (or is not local). */
export function addressPort(address: string): number | null {
  const parsed = parseAddress(address);
  if (!isThisComputer(address) || parsed === null || parsed.port === null) return null;
  return inRange(parsed.port, 1, 65_535) ? parsed.port : null;
}

/** `address` with its port replaced; an empty address becomes `127.0.0.1:<port>`. */
export function addressWithPort(address: string, port: number): string {
  const parsed = parseAddress(address);
  if (address.trim() === "" || parsed === null) return `127.0.0.1:${port}`;
  return parsed.host.includes(":") ? `[${parsed.host}]:${port}` : `${parsed.host}:${port}`;
}

/** The address a row without one gets once Curvyo's own connector is seen running, `null` to
 * leave the row as it is (`specs/crx6`). */
export function addressToFill(
  status: { kind: StatusKind; port?: number | null } | null,
  address: string,
  listenPort: number,
): string | null {
  if (status?.kind !== "running" || address.trim() !== "") return null;
  return `127.0.0.1:${status.port ?? listenPort}`;
}

/** Which form the group takes (UX notes section 3): the Start form for the desktop app with an
 * empty or local Connector address, the copy form in the browser; for another computer's connector
 * the desktop app has the form of the Connector group (`specs/0177` criterion 60). */
export function programForm(desktop: boolean, address: string): "start" | "copy" | null {
  if (!desktop) return "copy";
  return isThisComputer(address) ? "start" : null;
}

/** The port the profiles of this computer's connector still name before a Start on `port`: the one
 * of `address`, else the one the file had; 0 when neither differs (`specs/0177` criterion 59). */
export function portBefore(address: string, filePort: number | null, port: number): number {
  const own = address.trim() !== "" && isThisComputer(address) ? (addressPort(address) ?? DEFAULT_LISTEN_PORT) : null;
  return [own, filePort].find((before) => before !== null && before !== port) ?? 0;
}

// -- Start and Stop ------------------------------------------------------------------------

/** The kinds of the host's `LocalStatus`. */
export type StatusKind =
  | "notSetUp"
  | "notRunning"
  | "starting"
  | "running"
  | "ownerNeeded"
  | "otherOnPort"
  | "notStarted"
  | "stoppedUnexpectedly";

export interface StartButton {
  label: "Start" | "Stop";
  /** The accessible name and the tooltip's first line. */
  name: string;
  enabled: boolean;
  busy: boolean;
  /** Stop of a running job: the armed action. */
  armed: boolean;
  /** The tooltip's second line and the description. */
  cause: string | null;
}

/** The slot of UX notes section 5. */
export function startButton(input: {
  status: StatusKind | null;
  working: "start" | "stop" | null;
  issue: Issue | null;
  jobRunning: boolean;
}): StartButton {
  const { status, working, issue, jobRunning } = input;
  const start = (enabled: boolean, busy: boolean, cause: string | null): StartButton => ({
    label: "Start",
    name: "Start connector program",
    enabled,
    busy,
    armed: false,
    cause,
  });
  const stop = (enabled: boolean, busy: boolean, cause: string | null, armed = false): StartButton => ({
    label: "Stop",
    name: armed ? "Stop connector program and the running job" : "Stop connector program",
    enabled,
    busy,
    armed,
    cause,
  });
  if (working === "start" || status === "starting") return start(false, true, null);
  if (working === "stop") return stop(false, true, null);
  if (status === "running") return stop(true, false, null, jobRunning);
  if (status === "ownerNeeded") return stop(false, false, "Started outside Curvyo");
  return start(issue === null, false, issue === null ? null : startCause(issue));
}

// -- the text of the browser build --------------------------------------------------------

/** The place of `connector.toml` for the guessed system, as the first comment of the text. */
export function tomlPlace(platform: "linux" | "windows" | "macos" | "browser", userAgent = ""): string {
  const os = platform !== "browser" ? platform : /Windows/i.test(userAgent) ? "windows" : /Mac/i.test(userAgent) ? "macos" : "linux";
  if (os === "windows") return "%APPDATA%\\curvyo-connector\\connector.toml";
  if (os === "macos") return "~/Library/Application Support/curvyo-connector/connector.toml";
  return "~/.local/share/curvyo-connector/connector.toml";
}

function isControl(char: string): boolean {
  const code = char.charCodeAt(0);
  return code < 32 || code === 127;
}

/** A TOML string the way the connector's writer spells it. */
export function tomlString(text: string): string {
  const chars = Array.from(text);
  const bad = chars.some(isControl);
  const needsEscape = text.includes('"') || text.includes("\\");
  if (!needsEscape && !bad) return `"${text}"`;
  if (!bad && !text.includes("'")) return `'${text}'`;
  if (!bad && text.includes('"') && !text.includes("\\")) return `"""${text}"""`;
  const escaped = chars
    .map((c) => {
      if (c === "\\") return "\\\\";
      if (c === '"') return '\\"';
      return isControl(c) ? `\\u${c.charCodeAt(0).toString(16).padStart(4, "0")}` : c;
    })
    .join("");
  return `"${escaped}"`;
}

/** The file name a profile's name makes: no control characters, 64 characters at most. */
export function fileNameFor(profileName: string): string {
  const name = Array.from(profileName).filter((c) => !isControl(c)).slice(0, 64).join("");
  return name.trim() === "" ? "curvyo-connector" : name;
}

/** Exactly what Start would write for these rows, without the place comment; `null` while a row
 * is refused or no controller is picked. */
export function tomlBody(form: Form, profileName: string): string | null {
  if (issueOf(form) !== null) return null;
  const host = form.reachable ? "0.0.0.0" : "127.0.0.1";
  const name = tomlString(fileNameFor(profileName));
  const lines = ["format = 12", `name = ${name}`, `listen = "${host}:${form.listenPort}"`];
  if (form.logLevel !== "info") lines.push(`log_level = "${form.logLevel}"`);
  if (!form.advertise) lines.push("advertise = false");
  // The one machine of the file is named after the connector; the connector gives it its id.
  lines.push("", "[[machines]]", `name = ${name}`);
  if (form.requireHome) lines.push("require_home = true");
  lines.push("", "[machines.controller]");
  if (form.controller === "fake") {
    lines.push('kind = "fake"', "lines_per_second = 20");
    if (form.machineKind === "mill") lines.push("spindle = true");
  } else if (form.controller === "network") {
    lines.push('kind = "grbl-tcp"', `host = ${tomlString(form.host)}`, `port = ${parsePort(form.networkPort)}`);
    if (form.machineKind === "mill") lines.push("spindle = true");
    if (form.homingTimeout !== DEFAULT_HOMING_TIMEOUT) lines.push(`homing_timeout_s = ${form.homingTimeout}`);
  } else {
    lines.push('kind = "grbl-serial"', `port = ${tomlString(form.port)}`, `baud = ${form.baud}`);
    if (form.machineKind === "mill") lines.push("spindle = true");
    if (form.homingTimeout !== DEFAULT_HOMING_TIMEOUT) lines.push(`homing_timeout_s = ${form.homingTimeout}`);
  }
  return `${lines.join("\n")}\n`;
}

/** The block the maker copies: the place of the file as a comment, then the body. */
export function tomlText(form: Form, profileName: string, place: string): string | null {
  const body = tomlBody(form, profileName);
  return body === null ? null : `# ${place}\n${body}`;
}

// -- what the host answers ------------------------------------------------------------------

/** `LocalView` of the host: the status, its words and how it is drawn. */
export interface LocalView {
  status: { kind: StatusKind; port?: number; lastLine?: string | null; exit?: string };
  text: string;
  look: "neutral" | "muted" | "failure";
  alreadyRunning: boolean;
  jobRunning: boolean;
  /** The rows that show "Applies at the next start" (`specs/0177` criterion 59). */
  nextStart: { listenPort: boolean; reachable: boolean; advertise: boolean };
  /** The ids of the machines on this computer's connector. */
  machines: string[];
  /** The connector's name and what its file says of each machine, for one that does not answer. */
  name: string;
  listed: { id: string; name: string; kind: string; spindle: boolean; fixed: boolean; waiting: number }[];
}

/** The job states in which closing the app asks first and Stop arms (UX notes sections 5 and 10):
 * Running, Paused, Homing, Framing and a jog or a go to point that moves. */
const JOB_STATES = ["Running", "Paused", "Homing", "Framing", "Jogging", "Focusing", "Pulsing"];

export function jobRuns(stateName: string): boolean {
  return JOB_STATES.includes(stateName);
}

/** The states in which the connector refuses a setup change: a job held (Receiving, Ready,
 * AwaitingLocalStart), running, or the machine moving (`specs/crx6` criterion 8). */
const SETUP_BLOCKED = ["Receiving", "Ready", "AwaitingLocalStart", ...JOB_STATES];

export function setupBlocked(stateName: string): boolean {
  return SETUP_BLOCKED.includes(stateName);
}

/** "Stopping" while the stop waits for the program to end. */
export const STOPPING = "Stopping";
/** What the Status row reads before the first answer. */
export const NOT_RUNNING = "Not running";
