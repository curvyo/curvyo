// The Jog tab's Go to position row (`specs/kf5v`): the typed texts kept for the session, the
// session's view of them for the last status, and the press that sends the legs as one held
// path (the hold command of Go to point). Nothing here decides a rule.
import { useEffect, useRef, useState } from "react";

import type { MachinePoints } from "@/hooks/useMachinePoints";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { StatusMessage } from "@/lib/connectorText";
import { NONE_REFUSED, type GoRefused, type GoTyped, type GoView, type PositionLeg, decodeGoView, goingLine, keepTyped, keptTyped, refusedCause, withRefused } from "@/lib/goToPosition";

export interface GoToPosition {
  view: GoView;
  typed: GoTyped;
  /** A field's committed text; the refusal of the session ("Not a number") or `null` when it took it. */
  commit: (axis: number, text: string) => string | null;
  /** The field's refused text is gone (accepted, restored or Escape). */
  clearRefused: (axis: number) => void;
  /** Why the button is greyed while a field holds refused text ("Not a number"), `null` otherwise. */
  refusedCause: string | null;
  /** The press (or Enter in a field): sends the legs the session gave, nothing otherwise. */
  press: () => void;
  /** The footer's segment while a Go to position runs, `null` otherwise. */
  line: string | null;
}

export function useGoToPosition(
  profileId: string,
  workbenches: WorkbenchesApi,
  points: MachinePoints,
  status: StatusMessage | null,
  speed: string,
): GoToPosition {
  const machines = workbenches.machines;
  const [typed, setTyped] = useState<GoTyped>(() => keptTyped(profileId));
  const link = JSON.stringify({ owner: true, state: status?.state.name ?? null });
  const statusText = JSON.stringify(status);
  const ask = (texts: GoTyped) => decodeGoView(machines.goto(profileId, link, JSON.stringify(texts), statusText, speed));
  const view = ask(typed);
  // The fields that hold refused text: the typed texts do not have it, so a press must not send
  // the old value beside it.
  const [refused, setRefused] = useState<GoRefused>(NONE_REFUSED);
  // The legs of the run, frozen at the press: the view follows the head, the run does not.
  const [run, setRun] = useState<{ legs: PositionLeg[]; phases: GoView["phases"] } | null>(null);
  // Handlers read the newest render's values; a commit updates them at once, so Enter after a
  // commit presses with the committed text.
  const latest = useRef({ typed, ask, points, refused });
  useEffect(() => {
    latest.current = { typed, ask, points, refused };
  });
  const moving = points.going?.name === "position";

  const setFieldRefused = (axis: number, on: boolean) => {
    if (latest.current.refused[axis] === on) return;
    const next = withRefused(latest.current.refused, axis, on);
    latest.current = { ...latest.current, refused: next };
    setRefused(next);
  };

  const commit = (axis: number, text: string): string | null => {
    const next = [...latest.current.typed] as GoTyped;
    next[axis] = text.trim();
    const error = latest.current.ask(next).errors[axis];
    if (error !== null) {
      setFieldRefused(axis, true);
      return error;
    }
    setFieldRefused(axis, false);
    latest.current = { ...latest.current, typed: next };
    keepTyped(profileId, next);
    setTyped(next);
    return null;
  };

  const press = () => {
    const now = latest.current;
    if (now.points.going !== null || now.refused.some(Boolean)) return;
    const answer = now.ask(now.typed);
    if (answer.legs === null || answer.cause !== null) return;
    setRun({ legs: answer.legs, phases: answer.phases });
    void now.points.goPosition(answer.legs);
  };

  const line = !moving ? null : run === null ? "Going to position" : goingLine(run.phases, run.legs, status?.machine_position ?? null);
  return { view, typed, commit, clearRefused: (axis) => setFieldRefused(axis, false), refusedCause: refusedCause(refused), press, line };
}
