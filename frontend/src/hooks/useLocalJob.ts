// The jobs on the connector of this computer (`specs/0169` criterion 4, `specs/0177` criterion
// 43): told to the host, so the window close waits for the page, and stopped by the close check.
// Nothing here stops the connector program itself.
import { useEffect, useMemo, useRef } from "react";

import { linkStore } from "@/hooks/useLinkEntry";
import { localStatus } from "@/hooks/useLocalStatus";
import type { RunningJob } from "@/lib/connectorJobs";
import { runsHere } from "@/lib/connectorListRows";
import { createJobFollower } from "@/lib/localJobFollower";
import { invoke, isTauri } from "@/platform/host";

/** How long "Stop job" waits for the connector to report the job stopped. */
const CONFIRM_MS = 5000;
/** How often the follower looks at what no event tells. */
const LOOK_MS = 2000;

export interface LocalJobApi {
  /** A followed local job, or `null`. */
  current: () => RunningJob | null;
  /** The names of the machines that run a job, empty when the connector has only one. */
  names: () => string[];
  /** Sends Stop to each and resolves with whether the connector reported all stopped in time. */
  stop: () => Promise<boolean>;
}

const follower = createJobFollower({
  store: linkStore,
  runsHere: async () => {
    const view = await localStatus.read();
    return view === null || runsHere(view);
  },
  sendStop: ({ profileId, address, machineId }) =>
    invoke<{ kind: string }>("connector_command", { profileId, address, command: "stop", ...(machineId === null ? {} : { machineId }) }).then(
      (answer) => answer.kind !== "failed",
      () => false,
    ),
  pause: (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
});

export function useLocalJob(): LocalJobApi {
  const reported = useRef(false);
  useEffect(() => {
    if (!isTauri) return undefined;
    const report = () => {
      follower.update();
      const some = follower.jobs().length > 0;
      if (some === reported.current) return;
      reported.current = some;
      void invoke("set_job_running", { running: some }).catch(() => undefined);
    };
    report();
    const unsubscribe = linkStore.subscribe(report);
    const timer = window.setInterval(() => void follower.look().then(report), LOOK_MS);
    return () => {
      unsubscribe();
      window.clearInterval(timer);
    };
  }, []);
  return useMemo(
    () => ({
      current: () => follower.jobs()[0] ?? null,
      names: () => follower.jobs().flatMap((job) => (job.name === null ? [] : [job.name])),
      stop: () => follower.stop(CONFIRM_MS),
    }),
    [],
  );
}
