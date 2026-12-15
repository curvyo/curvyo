// The Set up tab's Power step (`specs/3q0n-machine-setup-and-jog` slice 12, UX 16): the host call of
// a fire press and what the session is told. Every rule is the session's; this file does what its
// actions say and tells it what happened. The laser is the connector's to keep off: a press sends
// one `FireTest`, and the connector ends it on its own, with the app gone as well.
import { useCallback, useEffect, useRef, useState } from "react";

import type { MachineControlsModel } from "@/hooks/useMachineControls";
import { useLinkEntry } from "@/hooks/useLinkEntry";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { controllerWord } from "@/lib/connectorText";
import { linkJson } from "@/lib/machineSettingsView";
import { decodePower, decodePowerActions, type FireAnswer, type PowerAction, type PowerView } from "@/lib/powerView";
import { invoke, isTauri } from "@/platform/host";

export interface Power {
  view: PowerView | null;
  /** Sends one event of the step. */
  send: (event: Record<string, unknown>) => void;
  /** The view as the session holds it now, after an event just sent (the drawn `view` is older). */
  fresh: () => PowerView | null;
  /** The footer Stop: ends a step that fires. */
  stop: () => void;
  /** Place a ramp: the Test grid tool takes over the canvas; the refusal, empty when armed. */
  placeRamp: () => string;
}

export function usePower(profileId: string, address: string, model: MachineControlsModel, workbenches: WorkbenchesApi): Power {
  const machines = workbenches.machines;
  const entry = useLinkEntry(profileId, address, isTauri && address !== "", false);
  const status = entry.status;
  const [, bump] = useState(0);
  const word = controllerWord(status);
  const ctx = JSON.stringify({
    ...(JSON.parse(linkJson(entry, isTauri)) as Record<string, unknown>),
    door: word !== null && /^Door/.test(word),
    // The connector refuses on a status older than 2 s, the door pin and laser mode at the wire,
    // and its words reach the failure line: the app sees none of those, only that none arrived.
    no_status: status === null || status === undefined,
  });
  const ctxRef = useRef(ctx);
  const modelRef = useRef(model);
  const machinesRef = useRef(machines);
  useEffect(() => {
    ctxRef.current = ctx;
    modelRef.current = model;
    machinesRef.current = machines;
  });
  const view = decodePower(machines.powerView(profileId, ctx));
  const run = useRef<(actions: PowerAction[]) => Promise<void>>(async () => undefined);

  const tell = useCallback(
    async (event: Record<string, unknown>) => {
      const answer = machinesRef.current.powerEvent(profileId, JSON.stringify(event), ctxRef.current);
      bump((n) => n + 1);
      await run.current(decodePowerActions(answer));
    },
    [profileId],
  );

  run.current = async (actions: PowerAction[]) => {
    for (const action of actions) {
      if (action.do === "stop") {
        modelRef.current.command("stop");
      } else {
        const answer = await invoke<FireAnswer>("connector_fire_test", {
          profileId,
          address,
          s: action.s,
          dwellMs: action.dwell_ms,
        }).catch((): FireAnswer => ({ kind: "error", message: "Connector error" }));
        await tell({ event: "ended", answer });
      }
    }
  };

  // A status that shows Idle confirms the laser off after a step (UX 16.6): only a change is told.
  // Every new status is told, so the first Idle after an end confirms, whatever came first.
  useEffect(() => {
    if (status?.state.name === "Idle") void tell({ event: "status", idle: true });
  }, [status, tell]);

  // Closing the pane or another profile is leaving the step: the checklist clears, a step that fires stops.
  useEffect(
    () => () => {
      const left = machinesRef.current.powerEvent(profileId, JSON.stringify({ event: "back" }), ctxRef.current);
      void run.current(decodePowerActions(left));
    },
    [profileId],
  );

  return {
    view,
    send: (event) => void tell(event),
    fresh: () => decodePower(machinesRef.current.powerView(profileId, ctxRef.current)),
    stop: () => modelRef.current.command("stop"),
    placeRamp: () => machinesRef.current.placeRamp(profileId),
  };
}
