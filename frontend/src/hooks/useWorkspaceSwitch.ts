// The workspace switch's effects (`lib/workspaceSwitch.ts`, `specs/yccg-cloud` c1 fix round 4): the
// hook feeds the machine its events (presses, New workspace, Save to cloud, the project's saves,
// edits and answers) and runs the effects it returns. Which workspace opens, and when, is the
// machine's alone.

import { useCallback, useEffect, useRef, useState } from "react";

import type { ProjectApi, SaveWatch } from "@/hooks/useProject";
import { type Effect, type Place, type SwitchEvent, type SwitchState, initialSwitch, pressWaiting, switchStep } from "@/lib/workspaceSwitch";

/** The open and the link of one switch, carried out by `useWorkspace`. */
export interface SwitchRunner {
  /** Lets the open workspace go (when one is), empties the project and opens `place`: the place
   * that opened (its document `null` when only the workspace did), or `null` and whether the
   * workspace that was open was let go. `superseded` tells whether a later press waits. */
  open: (place: Place, superseded: () => boolean) => Promise<{ opened: Place | null; released: boolean }>;
  /** The editor's session takes the link of `place.id`. */
  bind: (place: Place) => void;
}

export interface WorkspaceSwitchApi {
  /** A row press, or an open of a document of a stored workspace: whether it opened. `replaces`
   * when the open project gives way (a workspace is open, or a document opens). */
  press: (place: Place, replaces: boolean) => Promise<boolean>;
  /** New workspace: the question first, then `make`, then the made place opens. `"refused"` while
   * another switch runs. */
  make: (make: () => Promise<Place | null>) => Promise<boolean | "refused">;
  /** Save to cloud into `id`: `store` stores the document (its path, `null` when not stored),
   * then that place opens. `"refused"` while another switch runs. */
  cloudSave: (id: string, store: () => Promise<readonly string[] | null>) => Promise<boolean | "refused">;
  /** The workspace was closed or opened another way: nothing is bound by a switch now. */
  closed: () => void;
  /** Resolves once no switch runs (at once when none does). */
  ends: () => Promise<void>;
  /** A switch runs. */
  switching: boolean;
}

type Waiter = (outcome: boolean | "refused") => void;

export function useWorkspaceSwitch(project: ProjectApi, runner: SwitchRunner): WorkspaceSwitchApi {
  const projectRef = useRef(project);
  const runnerRef = useRef(runner);
  useEffect(() => {
    projectRef.current = project;
    runnerRef.current = runner;
  });
  const stateRef = useRef<SwitchState>(initialSwitch());
  const [switching, setSwitching] = useState(false);
  const ticketRef = useRef(0);
  const waiters = useRef(new Map<number, Waiter>());
  const makers = useRef(new Map<number, () => Promise<Place | null>>());
  const storers = useRef(new Map<number, () => Promise<readonly string[] | null>>());
  /** Events sent while effects run wait their turn, so each one sees the state before it. */
  const queue = useRef<SwitchEvent[]>([]);
  const draining = useRef(false);
  const endWaiters = useRef<(() => void)[]>([]);

  const dispatchRef = useRef<(event: SwitchEvent) => void>(() => undefined);

  const run = useCallback((effect: Effect) => {
    const dispatch = dispatchRef.current;
    const p = projectRef.current;
    switch (effect.kind) {
      case "ask":
        void (async () => {
          // The question shows once the gate is free (an open or import that runs ends first).
          for (;;) {
            const shown = p.replaceThen(
              "open-workspace",
              () => dispatch({ kind: "answer", how: projectRef.current.isClean() ? "save" : "discard" }),
              () => dispatch({ kind: "answer", how: "cancel" }),
            );
            if (shown) {
              return;
            }
            (await p.holdForSwitch())();
          }
        })();
        return;
      case "save":
        void p.saveNow().then(() => {
          const s = stateRef.current;
          // A save the gate refused never started: the switch must not wait for it.
          if (!s.saving && s.step.kind === "opening" && !s.step.started) {
            dispatch({ kind: "save-done", ok: false });
          }
        });
        return;
      case "make": {
        const make = makers.current.get(effect.ticket);
        makers.current.delete(effect.ticket);
        void (make ? make() : Promise.resolve(null))
          .catch(() => null)
          .then((place) => dispatch(place ? { kind: "made", id: place.id, path: place.path ?? [] } : { kind: "make-failed" }));
        return;
      }
      case "store": {
        const store = storers.current.get(effect.ticket);
        storers.current.delete(effect.ticket);
        void (store ? store() : Promise.resolve(null))
          .catch(() => null)
          .then((path) => dispatch(path ? { kind: "stored", path } : { kind: "store-failed" }));
        return;
      }
      case "open":
        void runnerRef.current
          .open(effect.place, () => pressWaiting(stateRef.current))
          .catch(() => ({ opened: null, released: false }))
          .then(({ opened, released }) => dispatch(opened ? { kind: "opened", place: opened } : { kind: "open-failed", released }));
        return;
      case "bind":
        runnerRef.current.bind(effect.place);
        return;
      case "settled":
      case "refused": {
        const waiter = waiters.current.get(effect.ticket);
        waiters.current.delete(effect.ticket);
        makers.current.delete(effect.ticket);
        storers.current.delete(effect.ticket);
        waiter?.(effect.kind === "refused" ? "refused" : effect.ok);
        return;
      }
    }
  }, []);

  const dispatch = useCallback(
    (event: SwitchEvent) => {
      queue.current.push(event);
      if (draining.current) {
        return;
      }
      draining.current = true;
      try {
        for (let next = queue.current.shift(); next; next = queue.current.shift()) {
          const step = switchStep(stateRef.current, next);
          stateRef.current = step.state;
          for (const effect of step.effects) {
            run(effect);
          }
        }
      } finally {
        draining.current = false;
      }
      setSwitching(stateRef.current.step.kind !== "idle");
      if (stateRef.current.step.kind === "idle") {
        for (const resolve of endWaiters.current.splice(0)) {
          resolve();
        }
      }
    },
    [run],
  );
  useEffect(() => {
    dispatchRef.current = dispatch;
  });

  // The project's saves and edits.
  useEffect(
    () =>
      projectRef.current.watchSaves((event: SaveWatch) =>
        dispatchRef.current(event === "started" ? { kind: "save-started" } : { kind: "save-done", ok: event === "saved" }),
      ),
    [],
  );
  useEffect(() => {
    if (project.dirty) {
      dispatchRef.current({ kind: "dirtied" });
    }
  }, [project.dirty]);
  // The File tab drops its question without an answer when the maker leaves the tab: the switch
  // ends as after Cancel, so a later press is not queued behind it for good.
  const questionShown = project.check !== null;
  useEffect(() => {
    if (!questionShown && stateRef.current.step.kind === "asking") {
      dispatchRef.current({ kind: "answer", how: "cancel" });
    }
  }, [questionShown]);

  const wait = useCallback((ticket: number, send: SwitchEvent) => {
    const outcome = new Promise<boolean | "refused">((resolve) => waiters.current.set(ticket, resolve));
    dispatchRef.current(send);
    return outcome;
  }, []);

  const press = useCallback(
    async (place: Place, replaces: boolean) => {
      ticketRef.current += 1;
      const ticket = ticketRef.current;
      // An edit of a cloud document in flight is waited for first (18.14).
      if (replaces) {
        await projectRef.current.settleUnsent();
      }
      const dirty = replaces && !projectRef.current.isClean();
      return (await wait(ticket, { kind: "press", place, ticket, dirty })) === true;
    },
    [wait],
  );

  const make = useCallback(
    async (making: () => Promise<Place | null>) => {
      ticketRef.current += 1;
      const ticket = ticketRef.current;
      makers.current.set(ticket, making);
      await projectRef.current.settleUnsent();
      return wait(ticket, { kind: "make", ticket, dirty: !projectRef.current.isClean() });
    },
    [wait],
  );

  const cloudSave = useCallback(
    (id: string, store: () => Promise<readonly string[] | null>) => {
      ticketRef.current += 1;
      const ticket = ticketRef.current;
      storers.current.set(ticket, store);
      return wait(ticket, { kind: "cloud-save", id, ticket });
    },
    [wait],
  );

  const closed = useCallback(() => dispatchRef.current({ kind: "closed" }), []);

  const ends = useCallback(
    () =>
      stateRef.current.step.kind === "idle"
        ? Promise.resolve()
        : new Promise<void>((resolve) => endWaiters.current.push(resolve)),
    [],
  );

  return { press, make, cloudSave, closed, ends, switching };
}
