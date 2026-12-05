import { useCallback, useState } from "react";

import type { WasmSession } from "@/lib/editorSession";
import { SMALL_PATHS_DEFAULT_MM, smallPathsNoticeText } from "@/lib/nodeEditText";

/** What the Remove small paths bar shows (`0172` criteria 47 to 55). */
export interface SmallPathsView {
  open: boolean;
  thresholdMm: number;
  removed: number;
  total: number;
  lockedOrHidden: number;
  groupsEmptied: number;
}

/** The threshold the next bar opens with: the last one used, kept for the session and not stored. */
let rememberedThresholdMm = SMALL_PATHS_DEFAULT_MM;

const CLOSED: SmallPathsView = { open: false, thresholdMm: SMALL_PATHS_DEFAULT_MM, removed: 0, total: 0, lockedOrHidden: 0, groupsEmptied: 0 };

export interface SmallPathsApi {
  view: SmallPathsView;
  /** Opens the bar over the selected objects; `false` with an empty selection. */
  open: () => boolean;
  /** The threshold changed (millimetres): the count and the preview follow at once. */
  setThreshold: (millimetres: number) => void;
  /** Apply: one step "Remove small paths"; the notice text for skipped items, if any. */
  apply: () => string | null;
  cancel: () => void;
  /** Re-reads the session: the tool or selection moved on, Undo, a remote change. */
  refresh: () => void;
}

function same(a: SmallPathsView, b: SmallPathsView): boolean {
  return a.open === b.open && a.thresholdMm === b.thresholdMm && a.removed === b.removed && a.total === b.total && a.lockedOrHidden === b.lockedOrHidden && a.groupsEmptied === b.groupsEmptied;
}

/**
 * Remove small paths in the frontend: the bar's open state and every number are the session's; a
 * threshold change measures again at once (the measuring is cheap, the diagonals are read once on
 * opening).
 */
export function useSmallPaths(getSession: () => WasmSession | null, onChange: () => void): SmallPathsApi {
  const [view, setView] = useState<SmallPathsView>(CLOSED);

  const read = useCallback((): SmallPathsView => {
    const state = getSession()?.small_paths_state();
    if (!state) return CLOSED;
    const next: SmallPathsView = {
      open: state.open,
      thresholdMm: state.open ? state.threshold_mm : SMALL_PATHS_DEFAULT_MM,
      removed: state.removed,
      total: state.total,
      lockedOrHidden: state.locked_or_hidden,
      groupsEmptied: state.groups_emptied,
    };
    state.free();
    return next;
  }, [getSession]);

  const open = useCallback((): boolean => {
    const session = getSession();
    if (!session) return false;
    const opened = session.small_paths_open();
    if (opened && rememberedThresholdMm !== SMALL_PATHS_DEFAULT_MM) session.small_paths_set_threshold(rememberedThresholdMm);
    setView(read());
    onChange();
    return opened;
  }, [getSession, onChange, read]);

  const setThreshold = useCallback(
    (millimetres: number) => {
      rememberedThresholdMm = millimetres;
      getSession()?.small_paths_set_threshold(millimetres);
      setView(read());
      onChange();
    },
    [getSession, onChange, read],
  );

  const apply = useCallback((): string | null => {
    const session = getSession();
    if (!session) return null;
    const done = session.small_paths_apply();
    const text = done.applied ? smallPathsNoticeText({ lockedOrHidden: done.locked_or_hidden, groupsEmptied: done.groups_emptied }) : null;
    done.free();
    setView(read());
    onChange();
    return text;
  }, [getSession, onChange, read]);

  const cancel = useCallback(() => {
    getSession()?.small_paths_cancel();
    setView(CLOSED);
    onChange();
  }, [getSession, onChange]);

  const refresh = useCallback(() => {
    if (!getSession()) return;
    const next = read();
    setView((previous) => (same(previous, next) ? previous : next));
  }, [getSession, read]);

  return { view, open, setThreshold, apply, cancel, refresh };
}
