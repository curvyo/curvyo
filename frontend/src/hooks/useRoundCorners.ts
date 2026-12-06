import { useCallback, useState } from "react";

import type { WasmSession } from "@/lib/editorSession";
import { CORNER_ROUND_DEFAULT_MM, type CornerRoundCounts, cornerRoundNoticeText } from "@/lib/nodeEditText";
import type { BarLength } from "@/lib/barLength";

/** What the Round corners bar shows (`0172` criteria 90 to 94). */
export interface RoundCornersView extends CornerRoundCounts {
  open: boolean;
  amountMm: number;
  chamfer: boolean;
}

const CLOSED: RoundCornersView = { open: false, amountMm: CORNER_ROUND_DEFAULT_MM, chamfer: false, rounded: 0, limited: 0, smallestLimitedMm: 0, tooShort: 0, notCorners: 0, shapesSkipped: 0 };

export interface RoundCornersApi {
  view: RoundCornersView;
  /** Opens the bar over the selected corner nodes; `false` when none is selected. */
  open: () => boolean;
  /** The radius (the distance with Chamfer) changed, millimetres: the preview follows at once. */
  setAmount: (millimetres: number) => void;
  setChamfer: (chamfer: boolean) => void;
  /** Apply: one step; the notice text for what was limited or skipped, if any. */
  apply: (length?: BarLength) => string | null;
  cancel: () => void;
  /** Re-reads the session: the tool or selection moved on, Undo, a remote change. */
  refresh: () => void;
}

function same(a: RoundCornersView, b: RoundCornersView): boolean {
  return (Object.keys(a) as (keyof RoundCornersView)[]).every((key) => a[key] === b[key]);
}

/**
 * Round corners in the frontend: the bar's open state, the remembered value and every count are
 * the session's; a value change plans again at once (200 corners take a few milliseconds).
 */
export function useRoundCorners(getSession: () => WasmSession | null, onChange: () => void): RoundCornersApi {
  const [view, setView] = useState<RoundCornersView>(CLOSED);

  const read = useCallback((): RoundCornersView => {
    const state = getSession()?.corner_round_state();
    if (!state) return CLOSED;
    const next: RoundCornersView = {
      open: state.open,
      amountMm: state.open ? state.amount_mm : CORNER_ROUND_DEFAULT_MM,
      chamfer: state.chamfer,
      rounded: state.rounded,
      limited: state.limited,
      smallestLimitedMm: state.smallest_limited_mm,
      tooShort: state.too_short,
      notCorners: state.not_corners,
      shapesSkipped: state.shapes_skipped,
    };
    state.free();
    return next;
  }, [getSession]);

  const open = useCallback((): boolean => {
    const session = getSession();
    if (!session) return false;
    const opened = session.corner_round_open();
    setView(read());
    onChange();
    return opened;
  }, [getSession, onChange, read]);

  const setAmount = useCallback(
    (millimetres: number) => {
      getSession()?.corner_round_set_amount(millimetres);
      setView(read());
      onChange();
    },
    [getSession, onChange, read],
  );

  const setChamfer = useCallback(
    (chamfer: boolean) => {
      getSession()?.corner_round_set_chamfer(chamfer);
      setView(read());
      onChange();
    },
    [getSession, onChange, read],
  );

  const apply = useCallback(
    (length?: BarLength): string | null => {
      const session = getSession();
      if (!session) return null;
      const chamfer = view.chamfer;
      const done = session.corner_round_apply();
      const text = done.applied
        ? cornerRoundNoticeText({ rounded: done.rounded, limited: done.limited, smallestLimitedMm: done.smallest_limited_mm, tooShort: done.too_short, notCorners: done.not_corners, shapesSkipped: done.shapes_skipped }, chamfer, length)
        : null;
      done.free();
      setView(read());
      onChange();
      return text;
    },
    [getSession, onChange, read, view.chamfer],
  );

  const cancel = useCallback(() => {
    getSession()?.corner_round_cancel();
    setView(CLOSED);
    onChange();
  }, [getSession, onChange]);

  const refresh = useCallback(() => {
    if (!getSession()) return;
    const next = read();
    setView((previous) => (same(previous, next) ? previous : next));
  }, [getSession, read]);

  return { view, open, setAmount, setChamfer, apply, cancel, refresh };
}
