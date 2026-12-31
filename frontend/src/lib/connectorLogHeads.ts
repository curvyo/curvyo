// The owner app's memory of a connector's log heads and its check (`specs/yccg-cloud` criterion 81,
// ux-notes 22.10, m3wr decision 6): an owner keeps the last heads of `admin.log` and `jobs.log` it
// read; when the connector's `Welcome` names heads that do not continue them, the Connectors body
// warns until OK stores the new heads. No React and no `@/` import, so the tests load it without
// a bundler.

/** A log's last line: its number and SHA-256 (`curvyo-connector-core::log_chain::LogHead`). */
export interface Head {
  n: number;
  hash: string;
}

/** `Welcome.log_heads` and the machines' `jobs_head`: a log not chained yet has none. */
export interface Heads {
  admin?: Head | null;
  /** Kept before a connector had several machines (`specs/0177` MM14): its only one's. */
  jobs?: Head | null;
  /** Each machine's `jobs.log` head by machine id. */
  machines?: Record<string, Head | null>;
}

/** What this device keeps per machine room: the heads and when it read them (seconds). */
export interface Seen {
  heads: Heads;
  at: number;
}

/** Which logs no longer continue what this device saw (the word of `log_changed`). */
export type Which = "admin" | "jobs" | "both";

export interface CheckDeps {
  /** `GetLogSince { log, n }` through the channel, of `machine` for its jobs: the raw lines,
   * `null` without an answer. */
  since: (log: "Admin" | "Jobs", n: number, machine?: string) => Promise<string[] | null>;
  /** `curvyo-connector-core::log_chain::continues` (the wasm pass-through). */
  continues: (seen: Head, lines: string[], now: Head) => boolean;
}

/** The most pages a check reads before it gives up without a verdict. */
const MAX_PAGES = 50;

const lineNumber = (line: string): number | null => {
  const found = / n=(\d+) prev=[0-9a-f]{64}$/.exec(line);
  return found ? Number(found[1]) : null;
};

/** One log: "ok" (continued or nothing to compare), "changed", or "unknown" (no answer). */
async function checkOne(log: "Admin" | "Jobs", seen: Head | null | undefined, now: Head | null | undefined, deps: CheckDeps, machine?: string): Promise<"ok" | "changed" | "unknown"> {
  if (!seen) return "ok";
  if (!now) return "changed";
  if (seen.n === now.n && seen.hash === now.hash) return "ok";
  if (now.n <= seen.n) return "changed";
  const lines: string[] = [];
  let cursor = seen.n;
  for (let page = 0; page < MAX_PAGES; page += 1) {
    const got = await (machine === undefined ? deps.since(log, cursor) : deps.since(log, cursor, machine));
    if (got === null) return "unknown";
    // A later page starts again at the cursor's line, which the last one already holds.
    lines.push(...(page === 0 ? got : got.slice(1)));
    const last = got.length === 0 ? null : lineNumber(got[got.length - 1]);
    if (last === null || last >= now.n || got.length <= 1) break;
    cursor = last;
  }
  return deps.continues(seen, lines, now) ? "ok" : "changed";
}

/** The jobs logs: one per machine, or the one of a connector before several. A machine that is no
 * longer listed was removed with its log, which is no change of a log; a head kept before several
 * belongs to the only machine, and to none when there are more. */
async function checkJobs(seen: Heads, now: Heads, deps: CheckDeps): Promise<"ok" | "changed" | "unknown"> {
  if (now.machines === undefined) return checkOne("Jobs", seen.jobs, now.jobs, deps);
  const ids = Object.keys(now.machines);
  const kept = seen.machines ?? (ids.length === 1 && seen.jobs ? { [ids[0]]: seen.jobs } : {});
  let verdict: "ok" | "unknown" = "ok";
  for (const id of ids) {
    const one = await checkOne("Jobs", kept[id], now.machines[id], deps, id);
    if (one === "changed") return one;
    if (one === "unknown") verdict = one;
  }
  return verdict;
}

/** Which logs of `now` do not continue `seen`; `null` when both do, `"unknown"` when the
 * connector did not answer (nothing is stored then). */
export async function logChanged(seen: Heads, now: Heads, deps: CheckDeps): Promise<Which | null | "unknown"> {
  const admin = await checkOne("Admin", seen.admin, now.admin, deps);
  const jobs = await checkJobs(seen, now, deps);
  if (admin === "unknown" || jobs === "unknown") return "unknown";
  if (admin === "changed" && jobs === "changed") return "both";
  if (admin === "changed") return "admin";
  if (jobs === "changed") return "jobs";
  return null;
}

/** Where this device keeps the heads it saw, per machine room. */
export interface HeadStore {
  get(room: string): Seen | null;
  set(room: string, seen: Seen): void;
}

/** The store over `storage` (the page's `localStorage`; Proposal: the heads are this device's
 * memory, not a secret, and a lost store only loses one comparison). */
export function headStore(storage: { getItem(key: string): string | null; setItem(key: string, value: string): void } | null): HeadStore {
  const KEY = "curvyo.connector-log-heads";
  const read = (): Record<string, Seen> => {
    try {
      return JSON.parse(storage?.getItem(KEY) ?? "{}") as Record<string, Seen>;
    } catch {
      return {};
    }
  };
  return {
    get: (room) => read()[room] ?? null,
    set: (room, seen) => {
      try {
        storage?.setItem(KEY, JSON.stringify({ ...read(), [room]: seen }));
      } catch {
        // Without a store the next opening compares nothing; the connector's log is unchanged.
      }
    },
  };
}

/** The warning an owner's row shows until OK, or `null`. */
export interface LogWarning {
  which: Which;
  /** When this device saw the old heads (seconds). */
  seenAt: number;
  /** The heads OK stores. */
  heads: Heads;
}

/** An owner's channel opened with `now`: compares with the store; the first sight and a log that
 * continues are stored at once, a changed one waits for OK. */
export async function onWelcomeHeads(room: string, now: Heads, at: number, store: HeadStore, deps: CheckDeps): Promise<LogWarning | null> {
  const seen = store.get(room);
  if (seen === null) {
    store.set(room, { heads: now, at });
    return null;
  }
  const which = await logChanged(seen.heads, now, deps);
  if (which === "unknown") return null;
  if (which === null) {
    store.set(room, { heads: now, at });
    return null;
  }
  return { which, seenAt: seen.at, heads: now };
}
