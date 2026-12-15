// The Set up tab's Test runs step (`specs/3q0n-machine-setup-and-jog` slice 4b, UX notes 8): the host
// calls, the keep-alive of the pattern's path, and what the session is told. Every rule is the
// session's; this file does what its actions say, in order, and tells it what happened. Nothing is
// polled, and nothing moves or is written without a press; the one thing sent unasked is the read
// of the settings the session asks for after a lost link.
import { useCallback, useEffect, useRef, useState } from "react";

import type { MachineControlsModel } from "@/hooks/useMachineControls";
import type { SettingsIo } from "@/hooks/useMachineSettingsIo";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { CommandAnswer } from "@/lib/connectorText";
import { controllerWord } from "@/lib/connectorText";
import { decodePress, requestOf } from "@/lib/machineJogView";
import { linkJson } from "@/lib/machineSettingsView";
import {
  type RunAction,
  type TestRunView,
  decodeActions,
  decodeLegs,
  decodeTestRun,
} from "@/lib/machineTestRunView";
import { isTauri, invoke } from "@/platform/host";
import { useLinkEntry } from "@/hooks/useLinkEntry";

const KEEP_MS = 100;
/** The most the app waits for the head to stand after a cancel. */
const STAND_MS = 3000;
/** The direction check's distance in mm and its feed in mm/min (S4b-C11). */
const CHECK_MM = "5";
const CHECK_FEED = "1000";

export interface TestRun {
  view: TestRunView | null;
  /** Sends one event of the step. */
  send: (event: Record<string, unknown>) => void;
  /** Check X or Check Y: one jog of 5 mm. */
  check: (axis: "X" | "Y") => void;
  /** The footer Stop: ends the run, or stops a check jog. */
  stop: () => void;
  /** Anything of the step moves the head (a run, a check, a path). */
  moving: boolean;
}

export function useTestRun(
  profileId: string,
  address: string,
  model: MachineControlsModel,
  io: SettingsIo,
  workbenches: WorkbenchesApi,
): TestRun {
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
  // The head's place goes with an event or a leg request, never into the sync's trigger: it
  // changes with every status while the head moves.
  const ctx = JSON.stringify(base);
  const full = JSON.stringify({ ...base, at: status?.machine_position ?? null });
  const ctxRef = useRef(full);
  const machinesRef = useRef(machines);
  const stateRef = useRef(status?.state.name);
  const jogRef = useRef(model.jog);
  useEffect(() => {
    ctxRef.current = full;
    machinesRef.current = machines;
    stateRef.current = status?.state.name;
    jogRef.current = model.jog;
  });
  const view = decodeTestRun(machines.testRunView(profileId, ctx));
  const timer = useRef<number | null>(null);
  const pathLive = useRef(false);
  const sawJogging = useRef(false);
  const [moving, setMoving] = useState(false);
  const run = useRef<(actions: RunAction[]) => Promise<void>>(async () => undefined);

  const tell = useCallback(
    async (event: Record<string, unknown>) => {
      const answer = machinesRef.current.testRunEvent(profileId, JSON.stringify(event), ctxRef.current);
      bump((n) => n + 1);
      await run.current(decodeActions(answer));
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

  const startPath = useCallback(async () => {
    const legs = decodeLegs(machines.testRunLegs(profileId, ctxRef.current));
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

  run.current = async (actions: RunAction[]) => {
    for (let i = 0; i < actions.length; i += 1) {
      const action = actions[i];
      if (action.do === "move") {
        await startPath();
      } else if (action.do === "cancel") {
        stopKeeping();
        jogRef.current.release();
        await standing();
      } else if (action.do === "write") {
        markBusy(true);
        const answer = await invoke<Record<string, unknown>>("connector_write_settings", { profileId, address, rows: action.rows }).catch(
          (): Record<string, unknown> => ({ kind: "failed" }),
        );
        markBusy(false);
        // The rest of this list is the session's next step after this answer; it asks again.
        await tell({ event: "written", answer });
        return;
      } else if (action.do === "read") {
        // Back after a lost link: the settings are read again before a run is built (S4b-C10).
        await io.read();
      } else if (action.do === "end") {
        stopKeeping();
        bump((n) => n + 1);
      }
    }
  };
  const markBusy = (on: boolean) => {
    void io.send((s) => s.machine_settings_busy(profileId, on ? "writing" : ""));
  };

  // The path ends when the connector's state leaves Jogging after it was seen (UX 8.6).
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

  // A change of state or link is told to the run (Hold, Alarm, a lost connection, a new read).
  useEffect(() => {
    const answer = machines.testRunSync(profileId, ctx);
    void run.current(decodeActions(answer));
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the context text is the trigger
  }, [ctx, profileId]);

  // The pane losing the focus ends a run (S4b-C9); a press inside the pane keeps it.
  const active = view !== null && (view.phase === "writing" || view.phase === "moving" || view.phase === "answering");
  useEffect(() => {
    if (!active) return undefined;
    const inside = (target: EventTarget | null) => target instanceof Node && (document.getElementById("machine-pane")?.contains(target) ?? false);
    const out = (event: FocusEvent) => {
      if (event.relatedTarget !== null && !inside(event.relatedTarget)) void tell({ event: "focus_lost" });
    };
    const hidden = () => void tell({ event: "focus_lost" });
    document.addEventListener("focusout", out);
    window.addEventListener("blur", hidden);
    return () => {
      document.removeEventListener("focusout", out);
      window.removeEventListener("blur", hidden);
    };
  }, [active, tell]);
  // Leaving the step (another tab, closing the pane) is leaving the pane's focus.
  useEffect(
    () => () => {
      // The run follows the pane's focus: leaving ends it, and the restore goes out.
      const left = machinesRef.current.testRunEvent(profileId, JSON.stringify({ event: "focus_lost" }), ctxRef.current);
      void run.current(decodeActions(left));
      jogRef.current.release();
    },
    [profileId],
  );

  const check = (axis: "X" | "Y") => {
    const answer = decodePress(machines.jogRequest(profileId, axis, CHECK_MM, CHECK_FEED));
    const request = requestOf({ axis, direction: "Plus" }, answer, !model.jog.unsupported, "10");
    if (request !== null) model.jog.step(request);
  };
  const stop = () => {
    void tell({ event: "stop" });
    if (stateRef.current === "Jogging" || stateRef.current === "Homing") model.command("stop");
  };
  return { view, send: (event) => void tell(event), check, stop, moving };
}
