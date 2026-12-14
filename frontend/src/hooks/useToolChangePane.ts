// The Tool change pane's state for the canvas area (`specs/3q0n` slice 9, `ux-notes.md` 13.1):
// open, its Full view and dragged split for the session, and the view the session builds for the
// change the connector's guide shows (the first change without one), read a few times a second.
import { useCallback, useEffect, useState, useSyncExternalStore } from "react";

import type { WasmSession } from "@/lib/editorSession";
import {
  type ToolChangeView,
  readToolChangeView,
  setToolChangeAvailable,
  subscribeToolChange,
  subscribeToolChangeLive,
  toolChangeLive,
  toolChangeOpen,
} from "@/lib/toolChangePane";

const POLL_MS = 400;

export function useToolChangePane(
  getSession: () => WasmSession | null,
  sync?: () => void,
): {
  open: boolean;
  full: boolean;
  toggleFull: () => void;
  split: number | undefined;
  setSplit: (split: number | undefined) => void;
  view: ToolChangeView | null;
  /** The change the Play bar stands at (S9-C17); `null` while a controller's job shows its own. */
  playing: number | null;
  /** "Raise safe Z" for the change shown (S9-C4). */
  raise: () => void;
} {
  const open = useSyncExternalStore(subscribeToolChange, toolChangeOpen, toolChangeOpen);
  const live = useSyncExternalStore(subscribeToolChangeLive, toolChangeLive, toolChangeLive);
  const [full, setFull] = useState(false);
  const [split, setSplit] = useState<number | undefined>(undefined);
  const [view, setView] = useState<ToolChangeView | null>(null);
  const [played, setPlayed] = useState<number | null>(null);
  // The plan lists the reference run first; the pane's change counts the job's runs. A change
  // that was cut off keeps its place after its guide is gone.
  const planned = live?.view?.change ?? live?.stopped?.change;
  const running = planned !== undefined;
  const playing = running ? null : played;
  const change = running ? Math.max(0, planned - 1) : (played ?? 0);
  const offsetX = live?.offset?.[0];
  const offsetY = live?.offset?.[1];
  const offsetZ = live?.offset?.[2];
  // The fixtures' check reads the work offset (`specs/3q0n` S15-C10): when it changes the views
  // that carry the check are read again.
  useEffect(() => {
    getSession()?.set_cnc_work_offset(offsetX, offsetY, offsetZ);
    sync?.();
  }, [getSession, sync, offsetX, offsetY, offsetZ]);
  useEffect(() => {
    let previous = "";
    const read = () => {
      const session = getSession();
      if (!session) return;
      setPlayed(session.cnc_play_change() ?? null);
      const text = session.cnc_tool_change_view_json(change, offsetX, offsetY, offsetZ);
      if (text === previous) return;
      previous = text;
      const next = readToolChangeView(text);
      setView(next);
      setToolChangeAvailable(next !== null);
    };
    read();
    const timer = setInterval(read, POLL_MS);
    return () => clearInterval(timer);
  }, [getSession, change, offsetX, offsetY, offsetZ]);
  const toggleFull = useCallback(() => setFull((on) => !on), []);
  const raise = useCallback(() => {
    const session = getSession();
    if (!session) return;
    session.cnc_raise_safe_z(change, offsetX, offsetY, offsetZ);
    setView(readToolChangeView(session.cnc_tool_change_view_json(change, offsetX, offsetY, offsetZ)));
  }, [getSession, change, offsetX, offsetY, offsetZ]);
  return { open, full, toggleFull, split, setSplit, view, playing, raise };
}
