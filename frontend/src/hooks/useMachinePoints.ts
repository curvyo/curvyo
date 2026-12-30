// The Jog tab's points (`specs/3q0n-machine-setup-and-jog` slice 4c, UX 7): the host calls, what the
// session is told about them, and the one Go to that runs. Nothing is read but on the triggers of
// S4c-C2 (opening the tab, the end of a Set, a press of Read); nothing is polled.
import { useCallback, useEffect, useRef, useState } from "react";

import type { MachineControlsModel } from "@/hooks/useMachineControls";
import type { OwnChange, WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { CommandAnswer } from "@/lib/connectorText";
import { ARM_GUARD_MS } from "@/lib/deleteArm";
import { type GoAnswer, type PointsView, decodeGo, decodePoints, goFailure, writeFailure } from "@/lib/machinePointsView";
import { invoke } from "@/platform/host";

/** What the host answers (`connector_points`). */
export type PointsAnswer =
  | { kind: "read"; points: unknown; locks: unknown[] }
  | { kind: "written"; outcome: { result: string; text?: string }; points: unknown }
  | { kind: "notAvailable" | "refused" | "ownerRequired" | "failed"; message?: string; why?: string };

/** What a Set does: the session's `PointSet` shapes. */
export type SetHow =
  | { do: "here"; axes: { x: boolean; y: boolean; z: boolean } }
  | { do: "values"; x?: number; y?: number; z?: number }
  | { do: "active_values"; x?: number; y?: number; z?: number }
  | { do: "activate" }
  | { do: "clear" };

export interface GoTarget {
  /** The row or own point as the session names it. */
  ref: { row: string } | { own: number };
  /** The row's name, for the words. */
  name: string;
  /** Whether the target has a Z the second press can lower to. */
  hasZ: boolean;
}

export interface Going {
  name: string;
  /** The first leg only raises Z. */
  zUp: boolean;
  lowering: boolean;
}

export interface MachinePoints {
  view: PointsView | null;
  failure: string | null;
  going: Going | null;
  /** The target the head stands at after a Go to on a mill, offered Lower Z. */
  arrived: { name: string; ref: GoTarget["ref"]; since: number } | null;
  busy: boolean;
  read: () => Promise<void>;
  /** What the connector answered (a failed call is `{ kind: "failed" }`), `null` when nothing was sent. */
  set: (key: string, how: SetHow) => Promise<PointsAnswer | null>;
  go: (target: GoTarget, lower: boolean) => Promise<void>;
  /** Go to position: sends the legs of the typed fields as one held path. */
  goPosition: (legs: unknown[]) => Promise<void>;
  own: (change: OwnChange) => string | null;
  /** The eye of own point `index`: its cross on the laser page; session state, no step. */
  shown: (index: number, on: boolean) => void;
  /** The head's machine position from the last status, `null` before one. */
  head: [number, number, number] | null;
}

const KEEP_MS = 100;
/** The name Go to position runs under: the row's words are "Going to position" and "Go to position stopped". */
export const POSITION = "position";

export function useMachinePoints(
  profileId: string,
  address: string,
  model: MachineControlsModel,
  workbenches: WorkbenchesApi,
  enabled: boolean,
): MachinePoints {
  const machines = workbenches.machines;
  const status = model.entry.status;
  const [, bump] = useState(0);
  const [failure, setFailure] = useState<string | null>(null);
  const [going, setGoing] = useState<Going | null>(null);
  const [arrived, setArrived] = useState<MachinePoints["arrived"]>(null);
  const [busy, setBusy] = useState(false);
  const target = useRef<GoTarget | null>(null);
  const sawJogging = useRef(false);
  // The jog calls change identity with every render; the keep-alive must not restart with them.
  const jogRef = useRef(model.jog);
  useEffect(() => {
    jogRef.current = model.jog;
  });
  const homed = status?.homed === true;
  const link = JSON.stringify({ owner: true, state: status?.state.name ?? null });
  const view = decodePoints(machines.pointsView(profileId, link, homed));
  const head = status?.machine_position ?? null;

  const take = useCallback(
    (answer: PointsAnswer) => {
      machines.pointsTake(profileId, JSON.stringify(answer));
      bump((n) => n + 1);
    },
    [machines, profileId],
  );

  const read = useCallback(async () => {
    if (!enabled) return;
    setBusy(true);
    setArrived(null);
    const answer = await invoke<PointsAnswer>("connector_points", { profileId, address, request: { kind: "read" } }).catch(
      (): PointsAnswer => ({ kind: "failed", message: "" }),
    );
    setBusy(false);
    if (answer.kind === "read") {
      setFailure(null);
      take(answer);
    } else if (answer.kind !== "notAvailable") {
      setFailure(answer.kind === "refused" || answer.kind === "failed" ? (answer.message ?? "The points were not read.") : "Only an owner reads the points.");
    }
  }, [enabled, profileId, address, take]);

  // Opening the tab reads once (S4c-C2); never while a job runs, never again by itself.
  const opened = useRef(false);
  useEffect(() => {
    if (!enabled || opened.current) return undefined;
    const name = status?.state.name;
    if (name === undefined) return undefined;
    opened.current = true;
    if (name !== "Idle" && name !== "Ready" && name !== "Done" && name !== "Alarm") return undefined;
    const timer = window.setTimeout(() => void read(), 0);
    return () => window.clearTimeout(timer);
  }, [enabled, status?.state.name, read]);

  const set = useCallback(
    async (key: string, how: SetHow): Promise<PointsAnswer | null> => {
      if (!enabled) return null;
      setBusy(true);
      setArrived(null);
      const answer = await invoke<PointsAnswer>("connector_points", { profileId, address, request: { kind: "set", key, how } }).catch(
        (): PointsAnswer => ({ kind: "failed", message: "" }),
      );
      setBusy(false);
      if (answer.kind === "written") {
        setFailure(writeFailure(key, answer.outcome));
        take(answer);
      } else {
        setFailure(answer.kind === "ownerRequired" ? "Only an owner writes the points." : ((answer as { message?: string }).message ?? `${key} was not written.`));
      }
      return answer;
    },
    [enabled, profileId, address, take],
  );

  const finish = useCallback(
    (ended: Going | null) => {
      jogRef.current.release();
      setGoing(null);
      sawJogging.current = false;
      const t = target.current;
      if (ended !== null && !ended.lowering && t !== null && t.hasZ) setArrived({ name: t.name, ref: t.ref, since: performance.now() });
    },
    [],
  );

  /** Sends `legs` as one held path and follows it; `to` is the point a Lower Z may follow. */
  const start = useCallback(
    async (legs: unknown[], next: Going, to: GoTarget | null) => {
      target.current = to;
      sawJogging.current = false;
      setGoing(next);
      const done = await invoke<CommandAnswer>("connector_path_hold", { profileId, address, legs }).catch(
        (): CommandAnswer => ({ kind: "failed", error: { kind: "other", message: "Connector error" } }),
      );
      if (done.kind !== "done") {
        setGoing(null);
        const words = done.kind === "outsideTravel" ? "Outside the travel" : done.kind === "wrongState" ? "The machine is busy" : done.kind === "homeRequired" ? "Home first" : "The connector did not take it";
        setFailure(goFailure(next.name, words));
      }
    },
    [profileId, address],
  );

  const go = useCallback(
    async (to: GoTarget, lower: boolean) => {
      if (!enabled || going !== null) return;
      // Lower Z ignores presses for 400 ms after it appears: a double press never plunges (UX 7.9).
      if (lower && arrived !== null && performance.now() - arrived.since < ARM_GUARD_MS) return;
      setFailure(null);
      setArrived(null);
      const request = JSON.stringify({ ...to.ref, lower });
      const answer: GoAnswer = decodeGo(machines.pointsGo(profileId, request, JSON.stringify({ at: head, homed })));
      if (answer.legs === null) {
        setFailure(goFailure(to.name, answer.error ?? "Not available"));
        return;
      }
      await start(answer.legs, { name: to.name, zUp: answer.z_up, lowering: lower }, to);
    },
    [enabled, going, arrived, machines, profileId, head, homed, start],
  );

  /** Go to position (`specs/kf5v`): the legs the session computed from the typed fields. */
  const goPosition = useCallback(
    async (legs: unknown[]) => {
      if (!enabled || going !== null) return;
      setFailure(null);
      setArrived(null);
      await start(legs, { name: POSITION, zUp: false, lowering: false }, null);
    },
    [enabled, going, start],
  );

  // The path lives on keep-alives; it ends when the connector's state leaves Jogging.
  useEffect(() => {
    if (going === null) return undefined;
    const timer = window.setInterval(() => {
      void jogRef.current.keep().then((alive) => {
        if (!alive) finish(going);
      });
    }, KEEP_MS);
    return () => window.clearInterval(timer);
  }, [going, finish]);
  const state = status?.state.name;
  useEffect(() => {
    if (going === null) return;
    if (state === "Jogging") sawJogging.current = true;
    else if (sawJogging.current) finish(going);
  }, [state, going, finish]);

  // Lower Z lasts until any other motion, Stop, a state change or the next Read (UX 7.9).
  const standing = arrived !== null && state === "Idle" ? arrived : null;

  const own = useCallback(
    (change: OwnChange): string | null => {
      const answer = machines.pointsOwn(profileId, change);
      bump((n) => n + 1);
      return answer.error ?? null;
    },
    [machines, profileId],
  );

  const shown = useCallback(
    (index: number, on: boolean) => {
      machines.pointShown(profileId, index, on);
      bump((n) => n + 1);
    },
    [machines, profileId],
  );

  return { view, failure, going, arrived: standing, busy, read, set, go, goPosition, own, shown, head };
}
