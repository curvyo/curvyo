import { useCallback, useEffect, useRef, useState } from "react";

import type { WasmSession } from "@/lib/editorSession";
import { SIMPLIFY_DEFAULT_MM, simplifyNoticeText } from "@/lib/nodeEditText";

/** The tolerance the next Simplify bar opens with: the last one used, kept for the session and
 * not stored (`0172` ux-notes 6.1). */
let rememberedToleranceMm = SIMPLIFY_DEFAULT_MM;

/** What the Simplify bar shows (`0172` criteria 34 to 46). */
export interface SimplifyView {
  open: boolean;
  working: boolean;
  toleranceMm: number;
  nodesBefore: number;
  nodesAfter: number;
  maxDeviationMm: number;
  unchanged: number;
}

const CLOSED: SimplifyView = {
  open: false,
  working: false,
  toleranceMm: SIMPLIFY_DEFAULT_MM,
  nodesBefore: 0,
  nodesAfter: 0,
  maxDeviationMm: 0,
  unchanged: 0,
};

export interface SimplifyApi {
  view: SimplifyView;
  /** Opens the bar over the selected paths; `false` when there is none. */
  open: () => boolean;
  /** The tolerance changed (millimetres): a new preview 50 ms after the last change. */
  setTolerance: (millimetres: number) => void;
  /** Apply: one step "Simplify"; the notice text for skipped or unchanged items, if any. */
  apply: () => string | null;
  cancel: () => void;
  /** Re-reads the session: the tool or selection moved on, Undo, a remote change. */
  refresh: () => void;
}

function same(a: SimplifyView, b: SimplifyView): boolean {
  return a.open === b.open && a.working === b.working && a.toleranceMm === b.toleranceMm && a.nodesBefore === b.nodesBefore && a.nodesAfter === b.nodesAfter && a.maxDeviationMm === b.maxDeviationMm && a.unchanged === b.unchanged;
}

/**
 * Simplify in the frontend: the bar's open state is the session's, the job is stepped once per
 * animation frame while it works (a budget of about 8 ms in Rust), a tolerance change starts it
 * over after 50 ms. Every decision is the session's.
 */
export function useSimplify(getSession: () => WasmSession | null, onChange: () => void): SimplifyApi {
  const [view, setView] = useState<SimplifyView>(CLOSED);
  const frame = useRef<number | null>(null);
  const debounce = useRef<number | null>(null);

  const read = useCallback((): SimplifyView => {
    const state = getSession()?.simplify_state();
    if (!state) return CLOSED;
    const next: SimplifyView = {
      open: state.open,
      working: state.working,
      toleranceMm: state.open ? state.tolerance_mm : SIMPLIFY_DEFAULT_MM,
      nodesBefore: state.nodes_before,
      nodesAfter: state.nodes_after,
      maxDeviationMm: state.max_deviation_mm,
      unchanged: state.unchanged,
    };
    state.free();
    return next;
  }, [getSession]);

  const stop = useCallback(() => {
    if (frame.current !== null) {
      cancelAnimationFrame(frame.current);
      frame.current = null;
    }
  }, []);

  const run = useCallback(() => {
    stop();
    const tick = () => {
      frame.current = null;
      const session = getSession();
      if (!session) return;
      const more = session.simplify_step();
      // Scheduled before onChange: its refresh must see the loop running.
      if (more) frame.current = requestAnimationFrame(tick);
      const next = read();
      setView((previous) => (same(previous, next) ? previous : next));
      onChange();
    };
    frame.current = requestAnimationFrame(tick);
  }, [getSession, onChange, read, stop]);

  useEffect(
    () => () => {
      stop();
      if (debounce.current !== null) window.clearTimeout(debounce.current);
    },
    [stop],
  );

  const open = useCallback((): boolean => {
    const session = getSession();
    if (!session) return false;
    const opened = session.simplify_open();
    if (opened && rememberedToleranceMm !== SIMPLIFY_DEFAULT_MM) session.simplify_set_tolerance(rememberedToleranceMm);
    setView(read());
    if (opened) run();
    onChange();
    return opened;
  }, [getSession, onChange, read, run]);

  const setTolerance = useCallback(
    (millimetres: number) => {
      if (debounce.current !== null) window.clearTimeout(debounce.current);
      rememberedToleranceMm = millimetres;
      // The field shows the typed value at once; the job restarts 50 ms after the last change.
      setView((previous) => ({ ...previous, toleranceMm: millimetres, working: true }));
      debounce.current = window.setTimeout(() => {
        debounce.current = null;
        getSession()?.simplify_set_tolerance(millimetres);
        setView(read());
        run();
      }, 50);
    },
    [getSession, read, run],
  );

  const apply = useCallback((): string | null => {
    const session = getSession();
    if (!session) return null;
    if (debounce.current !== null) {
      window.clearTimeout(debounce.current);
      debounce.current = null;
      session.simplify_set_tolerance(view.toleranceMm);
      while (session.simplify_step()) {
        // Apply waits for the job: a typed value and Enter in the same breath.
      }
    }
    const done = session.simplify_apply();
    const text = done.applied
      ? simplifyNoticeText({ unchanged: done.unchanged, locked: done.locked, hidden: done.hidden, notPaths: done.not_paths })
      : null;
    done.free();
    stop();
    setView(read());
    onChange();
    return text;
  }, [getSession, onChange, read, stop, view.toleranceMm]);

  const cancel = useCallback(() => {
    stop();
    if (debounce.current !== null) {
      window.clearTimeout(debounce.current);
      debounce.current = null;
    }
    getSession()?.simplify_cancel();
    setView(CLOSED);
    onChange();
  }, [getSession, onChange, stop]);

  const refresh = useCallback(() => {
    const session = getSession();
    if (!session) return;
    // The session closes itself (tool, selection, Undo); a rebuilt preview needs the loop again.
    const next = read();
    setView((previous) => (same(previous, next) ? previous : next));
    if (next.open && next.working && frame.current === null) run();
  }, [getSession, read, run]);

  return { view, open, setTolerance, apply, cancel, refresh };
}
