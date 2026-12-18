// The Set up tab's Calibrate step (`specs/3q0n-machine-setup-and-jog` slice 11, UX 15): the host
// calls, the keep-alive of the mill's air move, and what the session is told. Every rule is the
// session's; this file does what its actions say, in order, and tells it what happened. Nothing
// moves or is written without a press, and nothing is polled but the clock of the ten minutes.
import { useCallback, useEffect, useRef, useState } from "react";

import type { MachineControlsModel } from "@/hooks/useMachineControls";
import { useLinkEntry } from "@/hooks/useLinkEntry";
import type { SettingsIo } from "@/hooks/useMachineSettingsIo";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { type CalibrateAction, type CalibrateView, decodeCalibrate, decodeCalibrateActions } from "@/lib/calibrateView";
import type { PageSendAnswer } from "@/lib/connectorLink";
import type { CommandAnswer } from "@/lib/connectorText";
import { controllerWord } from "@/lib/connectorText";
import { linkJson } from "@/lib/machineSettingsView";
import { decodeLegs } from "@/lib/machineTestRunView";
import { invoke, isTauri } from "@/platform/host";

const KEEP_MS = 100;
/** The clock of the proposal's ten minutes is told to the session this often. */
const CLOCK_MS = 30_000;
/** The most the app waits for the head to stand after a cancel. */
const STAND_MS = 3000;

export interface Calibrate {
  view: CalibrateView | null;
  /** Sends one event of the step. */
  send: (event: Record<string, unknown>) => void;
  /** The footer Stop: ends a Mark. */
  stop: () => void;
  /** The head moves for the step. */
  moving: boolean;
}

export function useCalibrate(
  profileId: string,
  address: string,
  model: MachineControlsModel,
  io: SettingsIo,
  workbenches: WorkbenchesApi,
): Calibrate {
  const machines = workbenches.machines;
  const entry = useLinkEntry(profileId, address, isTauri && address !== "", false);
  const status = entry.status;
  const [, bump] = useState(0);
  const word = controllerWord(status);
  const base = {
    ...(JSON.parse(linkJson(entry, isTauri)) as Record<string, unknown>),
    homed: status?.homed === true,
    hold: word !== null && /^(Hold|Door)/.test(word),
  };
  // The head's place goes with an event or a view, never into the sync's trigger.
  const ctx = JSON.stringify(base);
  const full = JSON.stringify({ ...base, at: status?.machine_position ?? null });
  const ctxRef = useRef(full);
  const stateRef = useRef(status?.state.name);
  const jogRef = useRef(model.jog);
  const machinesRef = useRef(machines);
  useEffect(() => {
    ctxRef.current = full;
    stateRef.current = status?.state.name;
    jogRef.current = model.jog;
    machinesRef.current = machines;
  });
  const view = decodeCalibrate(machines.calibrateView(profileId, full));
  const timer = useRef<number | null>(null);
  const pathLive = useRef(false);
  const sawJogging = useRef(false);
  // The laser's Mark is an ordinary job: it ends when the connector has been busy and is idle again.
  const jobLive = useRef(false);
  const sawBusy = useRef(false);
  const [moving, setMoving] = useState(false);
  const run = useRef<(actions: CalibrateAction[]) => Promise<void>>(async () => undefined);

  const tell = useCallback(
    async (event: Record<string, unknown>) => {
      const answer = machinesRef.current.calibrateEvent(profileId, JSON.stringify(event), ctxRef.current);
      bump((n) => n + 1);
      await run.current(decodeCalibrateActions(answer));
    },
    [profileId],
  );

  const stopKeeping = useCallback(() => {
    if (timer.current !== null) window.clearInterval(timer.current);
    timer.current = null;
    pathLive.current = false;
    setMoving(false);
  }, []);

  const standing = useCallback(
    () =>
      new Promise<void>((resolve) => {
        const began = performance.now();
        const look = () => {
          if (stateRef.current !== "Jogging" || performance.now() - began > STAND_MS) resolve();
          else window.setTimeout(look, 50);
        };
        look();
      }),
    [],
  );

  // One press, one leg: the path the session names, kept alive until the connector's state leaves Jogging.
  const startLeg = useCallback(async () => {
    const legs = decodeLegs(machines.calibrateLegs(profileId, ctxRef.current));
    if ("error" in legs) {
      await tell({ event: "path_stopped", text: legs.error });
      return;
    }
    const done = await invoke<CommandAnswer>("connector_path_hold", { profileId, address, legs: legs.legs }).catch(
      (): CommandAnswer => ({ kind: "failed", error: { kind: "other", message: "Connector error" } }),
    );
    if (done.kind !== "done") {
      const why = done.kind === "outsideTravel" ? "Outside the travel" : done.kind === "homeRequired" ? "Home first" : "The machine is busy";
      await tell({ event: "path_stopped", text: why });
      return;
    }
    pathLive.current = true;
    sawJogging.current = false;
    setMoving(true);
    timer.current = window.setInterval(() => {
      void jogRef.current.keep().then((alive) => {
        if (!alive && pathLive.current) {
          stopKeeping();
          jogRef.current.release();
          void tell({ event: "path_ended" });
        }
      });
    }, KEEP_MS);
  }, [machines, profileId, address, tell, stopKeeping]);

  // The laser's two ticks: the job text the session built goes out as a job and starts at once.
  const startJob = useCallback(
    async (action: { name: string; text: string; dialect: string; mode: string }) => {
      const answer = await invoke<PageSendAnswer>(
        "connector_send_page_job",
        { profileId, address, name: action.name, start: true, dialect: action.dialect, mode: action.mode, stepUm: null, changePlan: null, jobMap: null },
        new TextEncoder().encode(action.text),
      ).catch((): PageSendAnswer => ({ kind: "failed", error: { kind: "other", message: "Connector error" } }));
      const took = answer.kind === "resolved" && answer.resolution.kind === "accepted" && answer.start?.kind === "started";
      if (!took) {
        await tell({ event: "path_stopped", text: answer.kind === "resolved" && answer.resolution.kind === "rejected" ? "The connector refused the job" : "The job was not started" });
        return;
      }
      jobLive.current = true;
      sawBusy.current = false;
      setMoving(true);
    },
    [profileId, address, tell],
  );

  run.current = async (actions: CalibrateAction[]) => {
    for (const action of actions) {
      if (action.do === "move") {
        await startLeg();
      } else if (action.do === "job") {
        await startJob(action);
      } else if (action.do === "cancel") {
        jobLive.current = false;
        stopKeeping();
        jogRef.current.release();
        await standing();
      } else {
        // The one write of the step: slice 1's WriteSettings for that key, tagged calibration.
        io.send((s) => s.machine_settings_busy(profileId, "writing"));
        const answer = await invoke<Record<string, unknown>>("connector_write_settings", {
          profileId,
          address,
          rows: action.rows,
          reason: action.reason,
        }).catch((): Record<string, unknown> => ({ kind: "failed" }));
        io.send((s) => s.machine_settings_busy(profileId, ""));
        await tell({ event: "written", answer });
        return;
      }
    }
  };

  // The path ends when the connector's state leaves Jogging after it was seen.
  const state = status?.state.name;
  useEffect(() => {
    if (!pathLive.current) return;
    if (state === "Jogging") sawJogging.current = true;
    else if (sawJogging.current) {
      stopKeeping();
      jogRef.current.release();
      void tell({ event: "path_ended" });
    }
  }, [state, tell, stopKeeping]);

  useEffect(() => {
    if (!jobLive.current) return;
    if (state === "Receiving" || state === "Ready" || state === "Running" || state === "Paused") sawBusy.current = true;
    else if (sawBusy.current && (state === "Idle" || state === "Done" || state === "Alarm")) {
      jobLive.current = false;
      setMoving(false);
      void tell({ event: "path_ended" });
    }
  }, [state, tell]);

  // A change of state or link is told to the step; the clock follows every 30 s (the ten minutes).
  useEffect(() => {
    void run.current(decodeCalibrateActions(machines.calibrateSync(profileId, ctx)));
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the context text is the trigger
  }, [ctx, profileId]);
  useEffect(() => {
    const id = window.setInterval(() => {
      void run.current(decodeCalibrateActions(machinesRef.current.calibrateSync(profileId, ctxRef.current)));
      bump((n) => n + 1);
    }, CLOCK_MS);
    return () => window.clearInterval(id);
  }, [profileId]);

  // Closing the pane or another profile is leaving the step: the proposal goes, a Mark stops.
  useEffect(
    () => () => {
      const left = machinesRef.current.calibrateEvent(profileId, JSON.stringify({ event: "back" }), ctxRef.current);
      void run.current(decodeCalibrateActions(left));
      jogRef.current.release();
    },
    [profileId],
  );

  const stop = () => {
    void tell({ event: "stop" });
    const now = stateRef.current;
    if (now === "Jogging" || now === "Homing" || now === "Running" || now === "Paused") model.command("stop");
  };
  return { view, send: (event) => void tell(event), stop, moving };
}
