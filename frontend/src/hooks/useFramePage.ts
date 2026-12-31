import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { WasmSession } from "@/lib/editorSession";
import { type FocusPulse, type FocusTarget, pulseOf, targetOf } from "@/lib/focusPoint";
import { placedOf, screenOf } from "@/lib/continueMarkers";
import { type FrameShape, type PageFrame } from "@/lib/frameControls";

/** What the Frame row needs of the active laser page (`specs/0118` 2b): its Frame button's view,
 * the frame text, the pick and the head ring. */
export interface FramePage {
  view: PageFrame;
  /** Head position runs relative: the ring shows the offset from where the frame began. */
  relative: boolean;
  shape: FrameShape;
  setShape: (shape: FrameShape) => void;
  /** The Loop toggle of this page (`specs/0140` LP3): session state, never saved, default off. */
  loop: boolean;
  setLoop: (on: boolean) => void;
  /** Counts the session's syncs: a running loop plans its frame again when it moves. */
  revision: number;
  /** The frame text of the page now, in the shape picked; `undefined` while it cannot be framed.
   * With `powered` (the connector takes frame power) at the record's Frame power (`specs/0140` 3b). */
  bytes: (powered?: boolean) => Uint8Array | undefined;
  /** The Frame power of the page's machine record in per mille, 0 while Laser mode is off (LP9). */
  power: () => number;
  /** The head ring at the controller's position (work coordinates, or the offset when relative). */
  head: (x: number, y: number) => void;
  clearHead: () => void;
  /** Tells the session whether this page's frame runs: only then Alt+Arrow nudges (`specs/0140` P6). */
  setRunning: (running: boolean) => void;
  /** Set origin here (`specs/0118` 29): stores the work position `(x, y)` mm as the page's user
   * origin, one step; whether it changed. */
  setOrigin: (x: number, y: number) => boolean;
  /** The page, so the Focus point mode ends with a page change (`specs/0118` W56). */
  pageId: string;
  /** Where a press at the document point `(x, y)` mm sends the head, or the page's cause (2d). */
  target: (x: number, y: number) => FocusTarget | null;
  /** The pulse the page's profile copy asks for, `null` while Focus pulse or Laser mode is off. */
  pulse: () => FocusPulse | null;
  /** The target ring at the connector's clamped target (job file mm, W59), and its end. */
  ring: (x: number, y: number) => void;
  clearRing: () => void;
  /** The Continue job's entry ring at a work position, in the accent while `hot` (adrs X18), and its end. */
  entry: (x: number, y: number, hot: boolean) => void;
  clearEntry: () => void;
  /** Where the page places each work position of the flattened `workXy`, document mm; `null` where it cannot. */
  place: (workXy: number[]) => (readonly [number, number] | null)[];
  /** The entry ring's centre in screen CSS px, `null` while none shows. */
  ringScreen: () => readonly [number, number] | null;
  /** The Continue job's reference markers at work XY pairs (one or two), the `next` one in the accent
   * (`-1` for none), and their end (`specs/x0k2-continue-job` ux-notes 6). */
  markers: (workXy: number[], next: number) => void;
  clearMarkers: () => void;
}

/** The shape pick of each laser page this run: session state, never saved (W30). */
const picks = new Map<string, FrameShape>();
/** The Loop toggle of each laser page this run, as the pick (`specs/0140` LP3). */
const loops = new Set<string>();

/** The Frame row's page API: the pick is per page and lost on reload, the rest asks the session. */
export function useFramePage(
  getSession: () => WasmSession | null,
  sync: () => void,
  pageId: string,
  view: PageFrame,
  relative: boolean,
  revision = 0,
): FramePage {
  const [, rerender] = useState(0);
  const shape = picks.get(pageId) ?? "rectangle";
  const loop = loops.has(pageId);
  const latest = useRef({ shape, relative });
  useEffect(() => {
    latest.current = { shape, relative };
  }, [shape, relative]);
  const setShape = useCallback(
    (next: FrameShape) => {
      picks.set(pageId, next);
      rerender((n) => n + 1);
    },
    [pageId],
  );
  const setLoop = useCallback(
    (on: boolean) => {
      if (on) loops.add(pageId);
      else loops.delete(pageId);
      rerender((n) => n + 1);
    },
    [pageId],
  );
  const bytes = useCallback(
    (powered = false) => getSession()?.frame_bytes(latest.current.shape, powered) ?? undefined,
    [getSession],
  );
  const power = useCallback(() => getSession()?.frame_power_permille() ?? 0, [getSession]);
  const head = useCallback(
    (x: number, y: number) => {
      if (getSession()?.set_frame_head(x, y, latest.current.relative)) sync();
    },
    [getSession, sync],
  );
  const clearHead = useCallback(() => {
    if (getSession()?.clear_frame_head()) sync();
  }, [getSession, sync]);
  const setRunning = useCallback((running: boolean) => getSession()?.set_frame_running(running), [getSession]);
  const setOrigin = useCallback(
    (x: number, y: number) => {
      const changed = getSession()?.set_user_origin(x, y) ?? false;
      if (changed) sync();
      return changed;
    },
    [getSession, sync],
  );
  const target = useCallback(
    (x: number, y: number) => {
      const session = getSession();
      return session === null ? null : targetOf(session.focus_target_json(x, y));
    },
    [getSession],
  );
  const pulse = useCallback(() => {
    const session = getSession();
    return session === null ? null : pulseOf(session.focus_pulse_json());
  }, [getSession]);
  const ring = useCallback(
    (x: number, y: number) => {
      if (getSession()?.set_focus_ring(x, y)) sync();
    },
    [getSession, sync],
  );
  const clearRing = useCallback(() => {
    if (getSession()?.clear_focus_ring()) sync();
  }, [getSession, sync]);
  const entry = useCallback(
    (x: number, y: number, hot: boolean) => {
      if (getSession()?.set_entry_ring(x, y, hot)) sync();
    },
    [getSession, sync],
  );
  const clearEntry = useCallback(() => {
    if (getSession()?.clear_entry_ring()) sync();
  }, [getSession, sync]);
  const place = useCallback(
    (workXy: number[]) => placedOf(getSession()?.place_job_points_json(new Float64Array(workXy)) ?? "[]"),
    [getSession],
  );
  const ringScreen = useCallback(() => screenOf(getSession()?.entry_ring_screen_json() ?? "null"), [getSession]);
  const markers = useCallback(
    (workXy: number[], next: number) => {
      if (getSession()?.set_job_reference_markers(new Float64Array(workXy), next)) sync();
    },
    [getSession, sync],
  );
  const clearMarkers = useCallback(() => {
    if (getSession()?.clear_job_reference_markers()) sync();
  }, [getSession, sync]);
  return useMemo(
    () => ({ view, relative, shape, setShape, loop, setLoop, revision, bytes, power, head, clearHead, setRunning, setOrigin, pageId, target, pulse, ring, clearRing, entry, clearEntry, place, ringScreen, markers, clearMarkers }),
    [view, relative, shape, setShape, loop, setLoop, revision, bytes, power, head, clearHead, setRunning, setOrigin, pageId, target, pulse, ring, clearRing, entry, clearEntry, place, ringScreen, markers, clearMarkers],
  );
}
