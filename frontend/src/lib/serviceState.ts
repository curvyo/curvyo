// What the page knows of a connector's maintenance tasks (`specs/zxzg-machine-maintenance`): the
// wire shapes of both forms in one, the words of the counter and history lines per unit, the pill,
// the badge and the tab name, the five states of the Maintenance section and the count of due
// tasks over machines. The connector
// decides `due`; nothing here recomputes it. No React and no `@/` import, so the tests load it
// without a bundler.

/** One task as the connector's `ServiceTasks` of slice 1 carries it (Job hours only). */
export interface ServiceTask {
  task_id: string;
  name: string;
  /** The interval in tenths of an hour. */
  interval_tenths: number;
  /** The counter in seconds. */
  counted_s: number;
  /** When the count began (RFC 3339). */
  since: string;
  last_done?: { at: string; counted: number };
  due: boolean;
}

/** A unit's wire word: "job-hours", "spindle-hours", "days", "cut-metres", or a newer connector's
 * word the app does not know. */
export type ServiceUnit = string;

/** One Mark done: the counter then and the interval then, in the task's unit step. */
export interface DoneEntry {
  at: string;
  counted: number;
  interval: number;
}

/** One task as the page holds it: the units form of `ServiceTasks` (MM11). */
export interface UnitTask {
  task_id: string;
  name: string;
  unit: ServiceUnit;
  /** The interval in the unit's step: tenths of an hour, days, metres. */
  interval: number;
  /** The counter in the unit's step: seconds, whole days, millimetres. */
  counted: number;
  since: string;
  /** The last ten Mark done, newest first. */
  history: DoneEntry[];
  due: boolean;
  /** The last job on the connector could not be measured in this unit (Cut metres). */
  unmeasured?: boolean;
}

/** A `ServiceTasks` message in either form. */
export interface ServiceTasksMessage {
  units?: boolean;
  tasks?: ServiceTask[];
  unit_tasks?: UnitTask[];
}

/** A task of slice 1 in the units form: Job hours, its last done as the one entry. */
export function fromLegacy(task: ServiceTask): UnitTask {
  return {
    task_id: task.task_id,
    name: task.name,
    unit: "job-hours",
    interval: task.interval_tenths,
    counted: task.counted_s,
    since: task.since,
    history: task.last_done ? [{ at: task.last_done.at, counted: task.last_done.counted, interval: task.interval_tenths }] : [],
    due: task.due,
  };
}

/** A task in either form (a last-known cache of slice 1 holds the old one) in the units form. */
export function unitTaskOf(task: UnitTask | ServiceTask): UnitTask {
  if ("interval_tenths" in task) return fromLegacy(task);
  return { ...task, history: task.history ?? [] };
}

/** The tasks of a `ServiceTasks` message and whether the connector speaks units: without
 * `units` it predates slice 2 and takes Job hours only. */
export function tasksOf(message: ServiceTasksMessage): { tasks: UnitTask[]; units: boolean } {
  if (message.units === true) return { tasks: (message.unit_tasks ?? []).map(unitTaskOf), units: true };
  return { tasks: (message.tasks ?? []).map(fromLegacy), units: false };
}

/** What the link store holds per profile. */
export interface ServiceSlot {
  /** The last tasks heard; `null` before the first answer. */
  tasks: UnitTask[] | null;
  /** The connector answered the ask with "unknown type": it predates maintenance. */
  unsupported: boolean;
  /** The connection that brought them is alive. */
  live: boolean;
  /** The connector answered in the units form (slice 2); absent or false: Job hours only. */
  units?: boolean;
}

export const NO_SERVICE: ServiceSlot = { tasks: null, unsupported: false, live: false };

/** The counter in tenths of an hour, rounded half up (3 minutes read 0.1 h). */
export function counterTenths(seconds: number): number {
  return Math.floor((seconds + 180) / 360);
}

/** Tenths of an hour as hours: one decimal ("3.2"). */
export function hours(tenths: number, locale?: string): string {
  return (tenths / 10).toLocaleString(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
}

/** An interval as typed: "10", "0.5", "100,000". */
export function intervalHours(tenths: number, locale?: string): string {
  return (tenths / 10).toLocaleString(locale, { minimumFractionDigits: 0, maximumFractionDigits: 1 });
}

/** Millimetres as metres rounded half up to 0.1 m: "12.4". */
export function metres(mm: number, locale?: string): string {
  return (Math.floor((mm + 50) / 100) / 10).toLocaleString(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
}

/** Whole days ("3", "3,650"). */
function wholeDays(days: number, locale?: string): string {
  return days.toLocaleString(locale, { maximumFractionDigits: 0 });
}

/** "<counter> of <interval> <unit>" for a counter and an interval in the unit's step; the words of
 * an unknown unit otherwise. */
function measureText(unit: ServiceUnit, counted: number, interval: number, locale?: string): string {
  if (unit === "job-hours" || unit === "spindle-hours") {
    return `${hours(counterTenths(counted), locale)} of ${intervalHours(interval, locale)} h`;
  }
  if (unit === "days") return `${wholeDays(counted, locale)} of ${wholeDays(interval, locale)} d`;
  if (unit === "cut-metres") return `${metres(counted, locale)} of ${wholeDays(interval, locale)} m`;
  return UPDATE_THE_APP;
}

/** The line of a task whose unit this app does not know (UX notes 13.5). */
export const UPDATE_THE_APP = "Update the app";

/** The line of a Cut metres task while the connector's last job could not be measured (UX notes
 * 15.4). */
export const NOT_MEASURED = "This job type is not measured";

/** The words of a unit's Interval field (UX notes 13.3): a saved Spindle hours task says "Spindle"
 * where the others say "Interval" (MU17). */
export function intervalFieldOf(unit: ServiceUnit): { label: string; prefix: string; suffix: string } {
  if (unit === "days") return { label: "Interval, days", prefix: "Interval", suffix: "d" };
  if (unit === "cut-metres") return { label: "Interval, metres", prefix: "Interval", suffix: "m" };
  if (unit === "spindle-hours") return { label: "Interval, spindle hours", prefix: "Spindle", suffix: "h" };
  return { label: "Interval, hours", prefix: "Interval", suffix: "h" };
}

/** The Unit strip's word of a unit (UX notes 13.2). */
export const UNIT_WORDS: Readonly<Record<string, string>> = {
  "job-hours": "Job hours",
  "spindle-hours": "Spindle hours",
  days: "Days",
  "cut-metres": "Cut metres",
};

/** Whether this app knows the task's unit. */
export function knownUnit(unit: ServiceUnit): boolean {
  return Object.hasOwn(UNIT_WORDS, unit);
}

/** The strip's rows: the units after the first two go to a second row, so Days stands alone
 * under "Job hours" and the family's own unit (UX notes 13.2, MU16). */
export function unitRowBreaks(units: readonly ServiceUnit[]): ServiceUnit[] {
  return units.length > 2 && units[1] !== undefined ? [units[1]] : [];
}

/** "3.2 of 10 h", "3 of 30 d". */
export function counterText(task: UnitTask, locale?: string): string {
  return measureText(task.unit, task.counted, task.interval, locale);
}

/** The interval as its field shows it: "10", "0.5", "100,000" hours; "30" days; "100" metres. */
export function intervalText(task: Pick<UnitTask, "unit" | "interval">, locale?: string): string {
  return task.unit === "days" || task.unit === "cut-metres" ? wholeDays(task.interval, locale) : intervalHours(task.interval, locale);
}

/** A prepared task's accessible name: the unit in words where the shown "h" does not tell it
 * ("Check collet and spindle, 100 spindle hours", UX notes 13.4). */
export function pickName(pick: Pick<UnitTask, "name" | "unit" | "interval">, locale?: string): string | undefined {
  return pick.unit === "spindle-hours" ? `${pick.name}, ${intervalText(pick, locale)} spindle hours` : undefined;
}

/** A history line: "9 Dec · 12.4 of 10 h"; the year only when it is not `thisYear`. */
export function historyLine(entry: DoneEntry, unit: ServiceUnit, thisYear: number, locale?: string): string {
  const at = new Date(entry.at);
  const valid = !Number.isNaN(at.getTime());
  const day = valid
    ? at.toLocaleDateString(locale, { day: "numeric", month: "short", ...(at.getFullYear() === thisYear ? {} : { year: "numeric" }) })
    : "";
  const measure = measureText(unit, entry.counted, entry.interval, locale);
  return day === "" ? measure : `${day} · ${measure}`;
}

/** The day the count began, short, in the app's locale ("9 Dec"). */
export function sinceText(iso: string, locale?: string): string {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return "";
  return at.toLocaleDateString(locale, { day: "numeric", month: "short" });
}

/** "3.2 of 10 h · since 9 Dec". */
export function counterLine(task: UnitTask, locale?: string): string {
  if (!knownUnit(task.unit)) return UPDATE_THE_APP;
  const since = sinceText(task.since, locale);
  return since === "" ? counterText(task, locale) : `${counterText(task, locale)} · since ${since}`;
}

/** "Last seen 9 Dec, 14:05". */
export function lastSeenText(iso: string, locale?: string): string {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return "Last seen";
  const day = at.toLocaleDateString(locale, { day: "numeric", month: "short" });
  const time = at.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit", hour12: false });
  return `Last seen ${day}, ${time}`;
}

export function dueOf(tasks: readonly UnitTask[] | null): number {
  return tasks === null ? 0 : tasks.filter((t) => t.due).length;
}

/** The pill of a machine row: "Due" for one task, "2 due" for more. */
export function pillText(count: number): string {
  return count === 1 ? "Due" : `${count} due`;
}

/** The strip's badge: the count, "9+" above nine. */
export function badgeText(count: number): string {
  return count > 9 ? "9+" : String(count);
}

/** "1 maintenance task due", "2 maintenance tasks due". */
export function dueSentence(count: number): string {
  return `${count} maintenance ${count === 1 ? "task" : "tasks"} due`;
}

/** The Machines tab's accessible name: "Machines, 2 maintenance tasks due". */
export function tabName(label: string, count: number): string {
  return count > 0 ? `${label}, ${dueSentence(count)}` : label;
}

/** What the Maintenance section shows (UX notes section 5). */
export type ServiceView =
  | { kind: "browser" }
  | { kind: "unsupported" }
  | { kind: "live"; owner: boolean; tasks: UnitTask[]; units: boolean }
  | { kind: "offline"; tasks: UnitTask[]; lastSeen: string }
  | { kind: "unreachable" };

/** The last known tasks of a connector, kept on this device. */
export interface Seen {
  at: string;
  tasks: UnitTask[];
}

export function serviceViewOf(input: {
  desktop: boolean;
  slot: ServiceSlot;
  seen: Seen | null;
  role: "Owner" | "Member" | null;
}): ServiceView {
  const { desktop, slot, seen, role } = input;
  if (!desktop) return { kind: "browser" };
  if (slot.unsupported && slot.live) return { kind: "unsupported" };
  if (slot.tasks !== null && slot.live) return { kind: "live", owner: role !== "Member", tasks: slot.tasks, units: slot.units === true };
  if (seen !== null) return { kind: "offline", tasks: seen.tasks, lastSeen: seen.at };
  return { kind: "unreachable" };
}

/** The tasks a machine counts in the badge and its pill: live ones, else the last known. */
export function dueTasksOf(view: ServiceView): UnitTask[] {
  return view.kind === "live" || view.kind === "offline" ? view.tasks : [];
}

/** One machine as the badge sees it. */
export interface DueMachine {
  id: string;
  /** The connector's fingerprint; `null` when it is not known. */
  fingerprint: string | null;
  tasks: readonly UnitTask[] | null;
}

/** Due tasks over machines. Profiles that share one connector share its tasks and count once. */
export function dueTotal(machines: readonly DueMachine[]): number {
  const seen = new Set<string>();
  let total = 0;
  for (const machine of machines) {
    const key = machine.fingerprint ?? `profile:${machine.id}`;
    if (seen.has(key)) continue;
    seen.add(key);
    total += dueOf(machine.tasks);
  }
  return total;
}
