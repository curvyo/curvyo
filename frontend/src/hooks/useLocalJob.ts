// The job on the connector of this computer, as far as the page follows it (`specs/0169`
// criterion 4): told to the host, so the window close waits for the page, and stopped by the
// close check's "Stop job". Nothing here stops the connector program itself.
import { useCallback, useEffect, useRef } from "react";

import { linkStore } from "@/hooks/useLinkEntry";
import { isThisComputer, jobRuns } from "@/lib/connectorLaunch";
import { invoke, isTauri } from "@/platform/host";

/** How long "Stop job" waits for the connector to report the job stopped. */
const CONFIRM_MS = 5000;

export interface LocalJobApi {
  /** The profile and address of the followed local connector that runs a job, or `null`. */
  current: () => { profileId: string; address: string } | null;
  /** Sends Stop and resolves with whether the connector reported the job stopped in time. */
  stop: () => Promise<boolean>;
}

export function useLocalJob(): LocalJobApi {
  const reported = useRef(false);
  const current = useCallback(() => linkStore.localJob(isThisComputer, jobRuns), []);
  useEffect(() => {
    if (!isTauri) return undefined;
    const report = () => {
      const running = current() !== null;
      if (running === reported.current) return;
      reported.current = running;
      void invoke("set_job_running", { running }).catch(() => undefined);
    };
    report();
    return linkStore.subscribe(report);
  }, [current]);
  const stop = useCallback(async () => {
    const job = current();
    if (job === null) return true;
    await invoke("connector_command", { ...job, command: "stop" }).catch(() => undefined);
    return new Promise<boolean>((resolve) => {
      let timer: ReturnType<typeof setTimeout> | undefined;
      const done = (stopped: boolean) => {
        unsubscribe();
        if (timer !== undefined) clearTimeout(timer);
        resolve(stopped);
      };
      const unsubscribe = linkStore.subscribe(() => {
        if (current() === null) done(true);
      });
      if (current() === null) done(true);
      else timer = setTimeout(() => done(false), CONFIRM_MS);
    });
  }, [current]);
  return { current, stop };
}
