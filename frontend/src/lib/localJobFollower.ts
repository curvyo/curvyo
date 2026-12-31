// Follows the jobs on the connector of this computer from when a page first sees one until it is
// over, whatever tab is in front (`specs/0169` criterion 4, `specs/0177` criterion 43): the close
// check asks about them, and Stop is done only when the connector says each has stopped. No React
// and no `@/` import, so the tests load it without a bundler.
import { type RunningJob, runningJobs } from "./connectorJobs.ts";
import { isThisComputer, jobRuns } from "./connectorLaunch.ts";
import type { createLinkStore } from "./connectorLink.ts";

type Store = Pick<ReturnType<typeof createLinkStore>, "get" | "acquire" | "read" | "localJob" | "localMachines">;

export interface FollowerDeps {
  store: Store;
  /** Whether this computer's connector still runs. */
  runsHere: () => Promise<boolean>;
  /** Sends Stop; `false` when it did not reach the connector. */
  sendStop: (job: RunningJob) => Promise<boolean>;
  pause: (ms: number) => Promise<void>;
}

/** How long one look at the end of the jobs waits for the next. */
const LOOK_MS = 100;
/** The pause before a Stop that did not reach the connector is sent again. */
const AGAIN_MS = 500;

export function createJobFollower({ store, runsHere, sendStop, pause }: FollowerDeps) {
  let jobs: RunningJob[] = [];
  const held = new Map<string, () => void>();

  const standing = (profileId: string) => {
    const { live, lost } = store.get(profileId);
    return live && !lost;
  };

  const take = (next: RunningJob[]) => {
    jobs = next;
    const wanted = new Map(next.map((job) => [job.profileId, job.address]));
    for (const [id, address] of wanted) {
      if (!held.has(id)) held.set(id, store.acquire(id, address, false));
    }
    for (const [id, release] of held) {
      if (wanted.has(id)) continue;
      held.delete(id);
      release();
    }
  };

  /** Reads the link entries again; what a lost connection said last stays until it is back. */
  const update = () => {
    const list = store.localMachines(isThisComputer);
    const followed = store.localJob(isThisComputer, jobRuns);
    if (list === null) {
      const heard = followed === null ? [...held.keys()].some(standing) : standing(followed.profileId);
      if (!heard) return;
    }
    take(runningJobs(list, followed));
  };

  return {
    update,
    jobs: (): readonly RunningJob[] => jobs,
    /** What no event tells: that the connector ended, and the state of a machine whose profile has
     * no watcher. */
    async look(): Promise<void> {
      if (held.size === 0) return;
      if (![...held.keys()].some(standing) && !(await runsHere())) take([]);
      const unwatched = jobs.find((job) => store.get(job.profileId).machineError !== null);
      if (unwatched) await store.read(unwatched.profileId, unwatched.address);
    },
    /** Stops every followed job; whether the connector said within `withinMs` that all have. */
    async stop(withinMs: number): Promise<boolean> {
      let left = withinMs;
      const running = (job: RunningJob) => jobs.some((now) => now.machineId === job.machineId);
      const send = async (job: RunningJob) => {
        while (left > 0 && !(await sendStop(job)) && running(job)) await pause(AGAIN_MS);
      };
      for (const job of jobs) void send(job);
      while (jobs.length > 0 && left > 0) {
        await pause(LOOK_MS);
        left -= LOOK_MS;
      }
      left = 0;
      return jobs.length === 0;
    },
  };
}
