// The Jog tab's Probe section (`specs/3q0n-machine-setup-and-jog` slice 16, UX 18): the host calls of
// a leg and of the retracts between legs, and what the session is told. Every rule is the session's
// (`machine_probe_*`): this file does what a step says (one `Probe`, one path) and tells the session
// what the controller answered. Nothing continues after a failure, and nothing is written but the
// maker's own Apply press, as one `SetPoint` through the points path.
import { useCallback, useEffect, useRef, useState } from "react";

import type { MachineControlsModel } from "@/hooks/useMachineControls";
import type { MachinePoints } from "@/hooks/useMachinePoints";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { jogCause } from "@/lib/machineControls";
import {
  DEFAULT_OPTIONS,
  type ProbeDefaults,
  type ProbeOptions,
  type ProbeProposal,
  type ProbeStep,
  type ProbeView,
  checklist,
  checklistConfirmed,
  decodeDefaults,
  decodeProposal,
  decodeStep,
  decodeView,
  eventOf,
  number,
  pressCause,
  requestJson,
} from "@/lib/probeView";
import { invoke, isTauri } from "@/platform/host";

const KEEP_MS = 100;
const STAND_MS = 3000;

type CommandAnswer = { kind: string };
type LegAnswer = { kind: string; at?: number[]; text?: string; cause?: string; code?: string; message?: string };

export interface Probe {
  defaults: ProbeDefaults;
  options: ProbeOptions;
  setOptions: (next: ProbeOptions) => void;
  /** The checklist boxes, ticked. */
  checks: boolean[];
  /** No work offset is known while the page has fixtures: the checklist's "Fixtures not checked"
   * row is needed before the press (S16-C10). */
  fixturesUnchecked: boolean;
  setCheck: (index: number, on: boolean) => void;
  view: ProbeView | null;
  /** The refusal of a press that started nothing (a keep-out, a number). */
  refusal: string | null;
  /** The legs as they read before any press: the session's plan for the options. */
  plan: ProbeView["legs"];
  cause: string | null;
  running: boolean;
  press: () => void;
  stop: () => void;
  proposal: (axis: string) => ProbeProposal;
  apply: (axis: string) => void;
  /** Home, offered with a lost position. */
  home: () => void;
}

const KEY = (profileId: string) => `curvyo.probe.${profileId}`;

function remembered(profileId: string): ProbeOptions {
  try {
    const text = window.localStorage.getItem(KEY(profileId));
    return text === null ? DEFAULT_OPTIONS : { ...DEFAULT_OPTIONS, ...(JSON.parse(text) as Partial<ProbeOptions>) };
  } catch {
    return DEFAULT_OPTIONS;
  }
}

export function useProbe(
  profileId: string,
  address: string,
  model: MachineControlsModel,
  points: MachinePoints,
  workbenches: WorkbenchesApi,
): Probe | null {
  const machines = workbenches.machines;
  const status = model.entry.status;
  const defaults = decodeDefaults(machines.probeDefaults(profileId));
  const [options, setOptionsState] = useState<ProbeOptions>(() => remembered(profileId));
  const [checks, setChecks] = useState<boolean[]>([false, false, false]);
  const [view, setView] = useState<ProbeView | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [running, setRunning] = useState(false);
  const [, bump] = useState(0);
  const stateRef = useRef(status?.state.name);
  const headRef = useRef(points.head);
  const jogRef = useRef(model.jog);
  const machinesRef = useRef(machines);
  const stopped = useRef(false);
  useEffect(() => {
    machinesRef.current = machines;
    stateRef.current = status?.state.name;
    headRef.current = points.head;
    jogRef.current = model.jog;
  });

  const setOptions = (next: ProbeOptions) => {
    setOptionsState(next);
    try {
      window.localStorage.setItem(KEY(profileId), JSON.stringify(next));
    } catch {
      // the section works without it
    }
  };

  const request = useCallback(
    (o: ProbeOptions): string | null => {
      const head = headRef.current;
      if (defaults === null || head === null) return null;
      const offset = status?.work_offset ?? null;
      return requestJson(o, defaults, head, offset, status?.state.name ?? null);
    },
    [defaults, status?.work_offset, status?.state.name],
  );

  const standing = () =>
    new Promise<void>((resolve) => {
      const began = performance.now();
      const look = () => {
        if (stateRef.current !== "Jogging" || performance.now() - began > STAND_MS) resolve();
        else window.setTimeout(look, 50);
      };
      look();
    });

  // The retract: one path on the hold connection, kept alive until the connector leaves Jogging.
  const move = useCallback(
    async (to: [number, number, number]): Promise<Record<string, unknown>> => {
      const feed = defaults?.feed ?? 100;
      const legs = [{ x: to[0], y: to[1], z: to[2], feed: Math.max(feed * 5, 300) }];
      const done = await invoke<CommandAnswer>("connector_path_hold", { profileId, address, legs }).catch(
        (): CommandAnswer => ({ kind: "failed" }),
      );
      if (done.kind !== "done") return { kind: "ended", cause: "alarm", text: "The machine did not move" };
      let sawJogging = false;
      for (;;) {
        const alive = await jogRef.current.keep();
        if (stateRef.current === "Jogging") sawJogging = true;
        if (!alive || (sawJogging && stateRef.current !== "Jogging")) break;
        await new Promise((r) => window.setTimeout(r, KEEP_MS));
      }
      jogRef.current.release();
      await standing();
      const at = headRef.current ?? to;
      if (stopped.current) return { kind: "ended", cause: "stopped" };
      return { kind: "moved", at };
    },
    [defaults?.feed, profileId, address],
  );

  const take = useCallback(
    async (step: ProbeStep): Promise<void> => {
      let next = step;
      for (let guard = 0; guard < 40; guard += 1) {
        if (next.view !== undefined) setView(decodeView(JSON.stringify(next.view)));
        if (next.refusal !== undefined) {
          setRefusal(next.refusal);
          setRunning(false);
          return;
        }
        if (next.failure !== undefined || (!next.send && !next.move)) {
          setRunning(false);
          return;
        }
        setRunning(true);
        let event: Record<string, unknown>;
        if (next.send !== undefined) {
          const answer = await invoke<LegAnswer>("connector_probe", {
            profileId,
            address,
            axis: next.send.axis,
            direction: next.send.direction,
            maxTravel: next.send.max_travel,
            feed: next.send.feed,
          }).catch((): LegAnswer => ({ kind: "error", code: "Link", message: "Connector error" }));
          event = eventOf(answer);
        } else {
          event = await move(next.move!.to);
        }
        next = decodeStep(machines.probeEvent(profileId, JSON.stringify(event)));
      }
    },
    [machines, profileId, address, move],
  );

  const press = () => {
    if (defaults === null) return;
    stopped.current = false;
    setRefusal(null);
    const finished = view !== null && (view.offer !== null || view.failure !== null || view.lost !== null);
    void (async () => {
      if (view === null || finished) {
        const json = request(options);
        if (json === null) return;
        const started = JSON.parse(machines.probeStart(profileId, json)) as { started?: boolean; refusal?: string; error?: string };
        if (started.started === false || started.error !== undefined) {
          setRefusal(started.refusal ?? started.error ?? null);
          setView(null);
          return;
        }
        setView(decodeView(machines.probeView(profileId)));
      }
      await take(decodeStep(machines.probePress(profileId)));
    })();
  };

  const stop = () => {
    stopped.current = true;
    model.command("stop");
  };

  // The plan before any press: the legs of the chosen cycle, every one waiting.
  const planJson = defaults === null || points.head === null ? null : request(options);
  const planned =
    planJson === null ? null : (JSON.parse(machines.probePlan(planJson)) as { legs?: ProbeView["legs"]; fixtures_unchecked?: boolean });
  const plan = planned?.legs ?? [];
  const fixturesUnchecked = planned?.fixtures_unchecked === true;

  // The section is left (another profile, a closed tab): nothing was applied, nothing stays.
  // `machines` is a new object on every render and `probeEnd` draws the App again: a cleanup that
  // depended on it would run on every render and loop, so it reads the latest through a ref.
  useEffect(
    () => () => {
      machinesRef.current.probeEnd(profileId);
    },
    [profileId],
  );
  // A lost link ends a leg the same way a closed connection does at the connector.
  useEffect(() => {
    if (model.entry.lost === true && running) setRunning(false);
  }, [model.entry.lost, running]);

  // The state and the link's words the session guards a proposal with (S14-C4, S14-C5).
  const guards = () => ({
    state: status?.state.name ?? null,
    cause: model.entry.lost === true ? "Connection lost" : model.entry.link === "paired" ? null : "Not connected",
  });
  const active = points.view?.rows.find((r) => r.group === "zero" && r.active) ?? null;
  const proposal = (axis: string): ProbeProposal => {
    const head = points.head;
    if (view === null || view.offer === null || active === null || head === null) return {};
    const old = active.coords["XYZ".indexOf(axis)] ?? 0;
    return decodeProposal(
      machines.probeProposal(profileId, JSON.stringify({ axis, key: active.key, old, head, now_ms: Date.now(), ...guards() })),
    );
  };
  const apply = (axis: string) => {
    const head = points.head;
    if (view === null || view.offer === null || active === null || head === null) return;
    const old = active.coords["XYZ".indexOf(axis)] ?? 0;
    const out = decodeProposal(
      machines.probeProposal(profileId, JSON.stringify({ axis, key: active.key, old, head, apply: true, now_ms: Date.now(), ...guards() })),
    );
    if (out.expired === true) setView(decodeView(machines.probeView(profileId)));
    if (out.set_point === undefined) return;
    // The row is applied only when the connector's answer confirms the write; until then it waits
    // (busy), and a refusal or a lost answer leaves it there with the cause, to be pressed again.
    void points.set(out.set_point.key, out.set_point.how).then((answer) => {
      const told = machines.probeWritten(profileId, JSON.stringify({ axis, answer: answer ?? { kind: "failed" } }));
      const result = JSON.parse(told) as { applied?: boolean; failure?: string | null };
      setRefusal(result.applied === true ? null : (result.failure ?? null));
      bump((n) => n + 1);
    });
    bump((n) => n + 1);
  };

  if (defaults === null || !isTauri) return null;
  const tip = number(options.tip);
  const linkCause = model.entry.link === "paired" ? jogCause(model.entry, false) : "Not connected";
  const cause = pressCause({
    linkCause,
    state: status?.state.name ?? null,
    homeFirst: points.view?.home_first === true,
    needsTip: options.cycle !== "z",
    tipTyped: tip !== null && tip > 0,
    confirmed: checklistConfirmed(checklist(options, fixturesUnchecked), checks),
    running,
  });
  return {
    defaults,
    options,
    setOptions,
    checks,
    fixturesUnchecked,
    setCheck: (i, on) => setChecks((c) => c.map((v, j) => (j === i ? on : v))),
    view,
    refusal,
    plan,
    cause,
    running,
    press,
    stop,
    proposal,
    apply,
    home: () => model.command("home"),
  };
}
