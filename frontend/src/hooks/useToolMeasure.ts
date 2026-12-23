// What the Tool step does when a row is pressed (`specs/x0k2-continue-job` slice 3, ux-notes 11,
// adrs X7): New tool, the You rows and Measure, with the machine's existing commands only: the
// session's legs to the described position, one probe leg and, for a plate, the work Z at the
// contact. Every rule of what is done and when is `lib/continueTool.ts` and the session's legs; this
// file only sends them and tells the flow what the connector answered. The rows are app state.
import { useEffect, useRef } from "react";

import type { MachineControlsModel } from "@/hooks/useMachineControls";
import { continueFlow } from "@/lib/continueFlow";
import {
  type MeasureLegs,
  begin,
  confirmed,
  failed,
  interrupted,
  measureOf,
  measuring,
  scenarioFor,
  scenarioOf,
  touched,
} from "@/lib/continueTool";
import { type ListEntry } from "@/lib/jobList";
import { eventOf } from "@/lib/probeView";
import { draftOfStored } from "@/lib/toolChangeSetup";
import { invoke } from "@/platform/host";

const KEEP_MS = 100;

type LegAnswer = { kind: string; at?: number[]; text?: string; cause?: string; code?: string; message?: string };

/** The scenario of the machine's stored description, `undefined` where none is stored (then the measurement is A). */
export function describedScenario(changeView: (id: string) => string, profileId: string) {
  try {
    const facts = JSON.parse(changeView(profileId)) as { stored?: Record<string, unknown> | null };
    return draftOfStored(facts.stored ?? null).scenario;
  } catch {
    return undefined;
  }
}

export interface ToolMeasure {
  /** New tool, or Measure of a sensor job without a stored length: the measurement starts at its first row. */
  start: (row: ListEntry) => void;
  /** The press of the current row: Confirm of a You row, or Measure. */
  press: (row: string) => void;
}

export function useToolMeasure(
  model: MachineControlsModel,
  profileId: string,
  address: string,
  changeView: (id: string) => string,
  measureLegs: (id: string, request: string, head: string) => string,
  mill: boolean,
): ToolMeasure {
  const status = model.entry.status;
  const state = useRef(status?.state.name);
  const head = useRef(status?.machine_position ?? null);
  const jog = useRef(model.jog);
  useEffect(() => {
    state.current = status?.state.name;
    head.current = status?.machine_position ?? null;
    jog.current = model.jog;
  });
  const lost = model.entry.lost;
  // Stop, an alarm or a lost connection discards the measurement: it starts again at its first row
  // and never falls back to "Same tool" (criterion 19).
  const was = useRef({ name: status?.state.name, lost });
  useEffect(() => {
    const before = was.current;
    was.current = { name: status?.state.name, lost };
    const flow = continueFlow.get();
    if (flow === null || !mill) return;
    const broke = (status?.state.name === "Alarm" && before.name !== "Alarm") || (lost && !before.lost);
    if (broke) continueFlow.setTool(interrupted(flow.tool));
  }, [status?.state.name, lost, mill]);

  /** Runs the legs as one held path: `"arrived"`, `"stopped"` (a Stop or an alarm ended it short) or the
   * words of the refusal (ux-notes 11, as the Jog tab words them). */
  const path = async (legs: MeasureLegs["legs"]): Promise<string> => {
    const answer = await invoke<{ kind: string }>("connector_path_hold", { profileId, address, legs }).catch(() => ({ kind: "failed" }));
    if (answer.kind !== "done") {
      return answer.kind === "outsideTravel" ? "Outside the travel" : answer.kind === "wrongState" ? "The machine is busy" : answer.kind === "homeRequired" ? "Home first" : "The connector did not take it";
    }
    let sawJogging = false;
    for (;;) {
      const alive = await jog.current.keep();
      if (state.current === "Jogging") sawJogging = true;
      if (!alive || (sawJogging && state.current !== "Jogging")) break;
      await new Promise((resolve) => window.setTimeout(resolve, KEEP_MS));
    }
    jog.current.release();
    // A Stop ends the path short: the head must stand where the last leg sent it; an unknown place is no arrival.
    const last = legs[legs.length - 1];
    const at = head.current;
    if (at === null) return "No position from the machine";
    const there = last.x === undefined || last.y === undefined || (Math.abs(at[0] - last.x) < 0.5 && Math.abs(at[1] - last.y) < 0.5);
    return there ? "arrived" : "stopped";
  };

  const measure = async () => {
    const flow = continueFlow.get();
    if (flow === null) return;
    const wanted = flow.tool.scenario === "plate" ? "plate" : "sensor";
    const here = head.current === null ? {} : { at: head.current };
    const plan = measureOf(measureLegs(profileId, JSON.stringify({ scenario: wanted }), JSON.stringify({ ...here, homed: model.entry.status?.homed === true })));
    if ("error" in plan) {
      continueFlow.setTool(failed(flow.tool, plan.error));
      return;
    }
    continueFlow.setTool(measuring(flow.tool));
    if (plan.legs.length > 0) {
      const went = await path(plan.legs);
      if (went === "stopped") {
        continueFlow.setTool(interrupted(continueFlow.get()?.tool ?? flow.tool));
        return;
      }
      if (went !== "arrived") {
        continueFlow.setTool(failed(continueFlow.get()?.tool ?? flow.tool, went));
        return;
      }
    }
    const answer = await invoke<LegAnswer>("connector_probe", {
      profileId,
      address,
      axis: "Z",
      direction: "minus",
      maxTravel: plan.maxTravel,
      feed: plan.feed,
    }).catch((): LegAnswer => ({ kind: "error", code: "Link", message: "Connector error" }));
    const event = eventOf(answer);
    const now = continueFlow.get()?.tool ?? flow.tool;
    if (event.kind === "contact") {
      if (plan.thickness === null) {
        continueFlow.setTool(touched(now, 2));
        return;
      }
      // A plate: the work Z at the contact is the plate's thickness, in the active system (X7).
      type Written = { kind: string; outcome?: { result: string } };
      const written = await invoke<Written>("connector_points", {
        profileId,
        address,
        request: { kind: "set", key: plan.system, how: { do: "active_values", z: plan.thickness } },
      }).catch((): Written => ({ kind: "failed" }));
      const wrote = written.kind === "written" && written.outcome?.result === "written";
      const after = continueFlow.get()?.tool ?? now;
      continueFlow.setTool(wrote ? touched(after, 3) : failed(after, "Work Z not set"));
      return;
    }
    // A probe that did not touch is the row's failure with Retry; Stop, an alarm or a loss starts again.
    continueFlow.setTool(event.cause === "no_contact" ? failed(now, "Probe did not touch") : interrupted(now));
  };

  return {
    start: (row) => {
      continueFlow.setTool(begin(scenarioFor(row, scenarioOf(describedScenario(changeView, profileId)))));
    },
    press: (id) => {
      const flow = continueFlow.get();
      if (flow === null || !flow.tool.pressed || flow.tool.measuring) return;
      if (id === "measure") void measure();
      else continueFlow.setTool(confirmed(flow.tool, id));
    },
  };
}
