import { useEffect, useRef, useState } from "react";

import { type Speech, entryToSay } from "@/lib/continueDrag";
import { type Flow } from "@/lib/continueJob";
import { isMeasured, toolRows } from "@/lib/continueTool";
import { type MachineStep } from "@/lib/machineControls";

/**
 * The bar's one polite region (`specs/x0k2-continue-job` ux-notes 12): a confirm that was cleared, a refusal
 * that brings a step back, a failed probe, a finished measurement row, a Machine step that appears or comes
 * back after the opening ("Alarm", "Position unknown": said once, X53) and the entry after a step. A new
 * node each time, so the same words said twice are heard twice. The entry is said once per change by
 * Earlier or Later, and once at a drag's drop when it moved: not at every snap, and not when Escape or a
 * cancel put the entry back (X46). `markSaid` is the press of Earlier or Later.
 */
export function useContinueSpeech(flow: Flow, step: MachineStep | null, unreadable: boolean, entryText: string, dragging: boolean) {
  const [said, setSaid] = useState(false);
  const [spoken, setSpoken] = useState({ text: "", n: 0 });
  const say = (text: string) => setSpoken((before) => ({ text, n: before.n + 1 }));
  useEffect(() => {
    if (flow.workpiece.cleared !== null) say(flow.workpiece.cleared);
  }, [flow.workpiece.cleared]);
  useEffect(() => {
    if (flow.tool.failure !== null) say(flow.tool.failure);
  }, [flow.tool.failure]);
  useEffect(() => {
    if (!flow.tool.pressed || flow.tool.done === 0) return;
    say(isMeasured(flow.tool) ? "Tool measured" : `${toolRows(flow.tool.scenario)[flow.tool.done - 1]?.label ?? "Tool measurement"}, done`);
  }, [flow.tool.done]); // eslint-disable-line react-hooks/exhaustive-deps
  // A step that is there at the opening is not said (it is the bar's own words); one that appears later is.
  const sawStep = useRef<MachineStep | null>(step);
  useEffect(() => {
    const was = sawStep.current;
    if (unreadable) return;
    sawStep.current = step;
    if (was === null && step !== null) say(step);
  }, [step, unreadable]); // eslint-disable-line react-hooks/exhaustive-deps
  const speech = useRef<Speech>({ dragFrom: null, lastBack: flow.back, dragging: false, back: flow.back, said: false });
  useEffect(() => {
    const next = entryToSay({ ...speech.current, dragging, back: flow.back, said });
    speech.current = next;
    if (next.say) say(entryText);
  }, [flow.back, dragging]); // eslint-disable-line react-hooks/exhaustive-deps
  return { spoken, say, markSaid: () => setSaid(true) };
}
