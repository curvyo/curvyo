import { useCallback, useEffect, useRef, useState } from "react";

import type { WasmSession } from "@/lib/editorSession";
import { SMART_DEFAULT_ANGLE, SMART_DEFAULT_PERCENT, smartNoticeText } from "@/lib/nodeEditText";

/** What the Smart simplify bar shows (`0172` criteria 61 to 79). */
export interface SmartView {
  open: boolean;
  working: boolean;
  amountPercent: number;
  keepCorners: boolean;
  cornerDegrees: number;
  nodesBefore: number;
  nodesAfter: number;
  maxDeviationMm: number;
  reachableNodes: number;
  floorNodes: number;
  cornersRemoved: number;
  onlyCorners: boolean;
  singlePath: boolean;
  tooFew: boolean;
  unchanged: number;
}

const CLOSED: SmartView = {
  open: false,
  working: false,
  amountPercent: SMART_DEFAULT_PERCENT,
  keepCorners: true,
  cornerDegrees: SMART_DEFAULT_ANGLE,
  nodesBefore: 0,
  nodesAfter: 0,
  maxDeviationMm: 0,
  reachableNodes: 0,
  floorNodes: 0,
  cornersRemoved: 0,
  onlyCorners: false,
  singlePath: false,
  tooFew: false,
  unchanged: 0,
};

export interface SmartSimplifyApi {
  view: SmartView;
  /** Opens the bar over the selected paths; `false` when there is none. */
  open: () => boolean;
  /** The amount changed (percent): the preview replays the order at once. */
  setAmount: (percent: number) => void;
  /** The node count to leave changed (one path). */
  setNodes: (nodes: number) => void;
  /** Keep corners or the angle changed: the order is built again 50 ms after the last change. */
  setCorners: (keep: boolean, degrees: number) => void;
  /** Apply: one step "Smart simplify"; the notice text for skipped items or removed corners, if any. */
  apply: () => string | null;
  cancel: () => void;
  /** Re-reads the session: the tool or selection moved on, Undo, a remote change. */
  refresh: () => void;
}

function same(a: SmartView, b: SmartView): boolean {
  return (Object.keys(a) as (keyof SmartView)[]).every((key) => a[key] === b[key]);
}

/**
 * Smart simplify in the frontend: the bar's open state and every number are the session's; the
 * order is built once per animation frame while it works (a budget of about 8 ms in Rust), the
 * slider replays it at once, a corner change builds it again after 50 ms.
 */
export function useSmartSimplify(getSession: () => WasmSession | null, onChange: () => void): SmartSimplifyApi {
  const [view, setView] = useState<SmartView>(CLOSED);
  const frame = useRef<number | null>(null);
  const debounce = useRef<number | null>(null);

  const read = useCallback((): SmartView => {
    const state = getSession()?.smart_state();
    if (!state) return CLOSED;
    const next: SmartView = {
      open: state.open,
      working: state.working,
      amountPercent: state.open ? state.amount_percent : SMART_DEFAULT_PERCENT,
      keepCorners: state.open ? state.keep_corners : true,
      cornerDegrees: state.open ? state.corner_degrees : SMART_DEFAULT_ANGLE,
      nodesBefore: state.nodes_before,
      nodesAfter: state.nodes_after,
      maxDeviationMm: state.max_deviation_mm,
      reachableNodes: state.reachable_nodes,
      floorNodes: state.floor_nodes,
      cornersRemoved: state.corners_removed,
      onlyCorners: state.only_corners,
      singlePath: state.single_path,
      tooFew: state.too_few,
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
      const more = session.smart_step();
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
    const opened = session.smart_open();
    setView(read());
    if (opened) run();
    onChange();
    return opened;
  }, [getSession, onChange, read, run]);

  const setAmount = useCallback(
    (percent: number) => {
      getSession()?.smart_set_amount(percent);
      setView(read());
      onChange();
    },
    [getSession, onChange, read],
  );

  const setNodes = useCallback(
    (nodes: number) => {
      getSession()?.smart_set_nodes(Math.max(0, Math.round(nodes)));
      setView(read());
      onChange();
    },
    [getSession, onChange, read],
  );

  const setCorners = useCallback(
    (keep: boolean, degrees: number) => {
      if (debounce.current !== null) window.clearTimeout(debounce.current);
      // The field shows the typed value at once; the order is built again 50 ms after the last change.
      setView((previous) => ({ ...previous, keepCorners: keep, cornerDegrees: degrees, working: true }));
      debounce.current = window.setTimeout(() => {
        debounce.current = null;
        getSession()?.smart_set_corners(keep, degrees);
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
      session.smart_set_corners(view.keepCorners, view.cornerDegrees);
    }
    // Apply waits for the order: a typed value and Enter in the same breath.
    while (session.smart_step()) {
      // no frame between: the bar is closing
    }
    const done = session.smart_apply();
    const text = done.applied
      ? smartNoticeText({ unchanged: done.unchanged, locked: done.locked, hidden: done.hidden, notPaths: done.not_paths, cornersRemoved: done.corners_removed })
      : null;
    done.free();
    stop();
    setView(read());
    onChange();
    return text;
  }, [getSession, onChange, read, stop, view.keepCorners, view.cornerDegrees]);

  const cancel = useCallback(() => {
    stop();
    if (debounce.current !== null) {
      window.clearTimeout(debounce.current);
      debounce.current = null;
    }
    getSession()?.smart_cancel();
    setView(CLOSED);
    onChange();
  }, [getSession, onChange, stop]);

  const refresh = useCallback(() => {
    const session = getSession();
    if (!session) return;
    const next = read();
    setView((previous) => (same(previous, next) ? previous : next));
    if (next.open && next.working && frame.current === null && debounce.current === null) run();
  }, [getSession, read, run]);

  return { view, open, setAmount, setNodes, setCorners, apply, cancel, refresh };
}
