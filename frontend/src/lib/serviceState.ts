// What the page knows of a connector's maintenance tasks (`specs/zxzg-machine-maintenance`): the
// wire shape, the words of the counter line, the pill, the badge and the tab name, the five
// states of the Maintenance section and the count of due tasks over machines. The connector
// decides `due`; nothing here recomputes it. No React and no `@/` import, so the tests load it
// without a bundler.

/** One task as the connector's `ServiceTasks` carries it. */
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

/** What the link store holds per profile. */
export interface ServiceSlot {
  /** The last tasks heard; `null` before the first answer. */
  tasks: ServiceTask[] | null;
  /** The connector answered the ask with "unknown type": it predates maintenance. */
  unsupported: boolean;
  /** The connection that brought them is alive. */
  live: boolean;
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

/** "3.2 of 10 h". */
export function counterText(task: ServiceTask, locale?: string): string {
  return `${hours(counterTenths(task.counted_s), locale)} of ${intervalHours(task.interval_tenths, locale)} h`;
}

/** The day the count began, short, in the app's locale ("9 Dec"). */
export function sinceText(iso: string, locale?: string): string {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return "";
  return at.toLocaleDateString(locale, { day: "numeric", month: "short" });
}

/** "3.2 of 10 h · since 9 Dec". */
export function counterLine(task: ServiceTask, locale?: string): string {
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

export function dueOf(tasks: readonly ServiceTask[] | null): number {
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
  | { kind: "live"; owner: boolean; tasks: ServiceTask[] }
  | { kind: "offline"; tasks: ServiceTask[]; lastSeen: string }
  | { kind: "unreachable" };

/** The last known tasks of a connector, kept on this device. */
export interface Seen {
  at: string;
  tasks: ServiceTask[];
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
  if (slot.tasks !== null && slot.live) return { kind: "live", owner: role !== "Member", tasks: slot.tasks };
  if (seen !== null) return { kind: "offline", tasks: seen.tasks, lastSeen: seen.at };
  return { kind: "unreachable" };
}

/** The tasks a machine counts in the badge and its pill: live ones, else the last known. */
export function dueTasksOf(view: ServiceView): ServiceTask[] {
  return view.kind === "live" || view.kind === "offline" ? view.tasks : [];
}

/** One machine as the badge sees it. */
export interface DueMachine {
  id: string;
  /** The connector's fingerprint; `null` when it is not known. */
  fingerprint: string | null;
  tasks: readonly ServiceTask[] | null;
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
