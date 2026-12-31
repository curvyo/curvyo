// The looped frame of the Frame row (`specs/0140` slice 3a, criteria 1, 3, 4, 8; adrs P2; UX notes
// LP1 to LP7): the Loop toggle's mode, the keep-alive every 250 ms while this app's loop runs, a
// replacement whenever the page's frame text changes, and the release that finishes the lap.
// Nothing restarts by itself: a loop starts only from a Frame press.
import { useEffect, useRef, useState } from "react";

import { type FramePage } from "@/hooks/useFramePage";
import { type MachineControlsModel } from "@/hooks/useMachineControls";
import { LOOP_KEEP_MS, type LoopPhase, loopCause, loopOutside, replacementOf, takesFramePower } from "@/lib/frameControls";

/** What the Frame row and the state line need of the loop. */
export interface FrameLoop {
  /** Loop is pressed and the connector takes it: the next Frame press loops. */
  on: boolean;
  /** Why Loop is greyed, `null` when it is not (LP3). */
  cause: string | null;
  phase: LoopPhase;
  /** The newest plan does not fit: the loop traces the last good outline (LP5). */
  outside: boolean;
  /** A press on Loop: toggles the page's mode; releasing it while looping finishes the lap. */
  toggle: () => void;
  /** A Frame press with Loop on. */
  start: () => void;
  /** A Frame press with Loop off on a page whose frame lights the laser (`specs/0140` 3b): the
   * frame runs once on the held connection, kept alive until it ends. */
  once: () => void;
  /** The frame power this app's frames go out at, per mille: 0 unless the connector takes it. */
  power: number;
}

export function useFrameLoop(model: MachineControlsModel, frame: FramePage): FrameLoop {
  const status = model.entry.status;
  const framing = status?.state.name === "Framing";
  const cause = loopCause(model.entry);
  const powered = takesFramePower(model.entry);
  const power = powered ? frame.power() : 0;
  const on = frame.loop && cause === null;
  const [phase, setPhase] = useState<LoopPhase>("off");
  const sent = useRef<Uint8Array | null>(null);
  const seenFraming = useRef(false);
  const api = model.frameLoop;
  const latest = useRef(api);
  useEffect(() => {
    latest.current = api;
  });

  // The loop of this app ends with the frame: Stop, Pause, an alarm, the lease or a lost link.
  const waits = status?.state.name === "AwaitingLocalStart";
  useEffect(() => {
    if (phase === "off") {
      seenFraming.current = false;
      return;
    }
    if (framing) seenFraming.current = true;
    // No status: the profile holds another machine now, or the pairing is gone; the frame of the
    // machine before must not run on unseen (`specs/0177` criterion 20).
    const over = model.entry.lost || status === null || (!framing && !waits && (seenFraming.current || phase === "lastLap"));
    // A powered frame that runs once ends as its state leaves Framing; it is closed then.
    if (!over) return;
    setPhase("off");
    sent.current = null;
    // Closes the loop's connection here; the connector has already stopped or finished it.
    latest.current.close();
  }, [phase, framing, waits, status === null, model.entry.lost]);

  // The keep-alive (adrs P2): the webview's own calls, so a frozen page stops the loop; the
  // last lap after a release is kept alive too, until the state leaves Framing.
  const kept = phase !== "off";
  useEffect(() => {
    if (!kept) return;
    const timer = setInterval(() => {
      void latest.current.keep().then((alive) => {
        if (!alive) setPhase("off");
      });
    }, LOOP_KEEP_MS);
    return () => clearInterval(timer);
  }, [kept]);

  // A changed page while looping: the new frame replaces the old at the lap end (criterion 4).
  const { bytes, revision, shape } = frame;
  useEffect(() => {
    if (phase !== "looping" || !framing) return;
    const next = replacementOf(sent.current, bytes(powered));
    if (next === null) return;
    sent.current = next;
    void latest.current.replace(next);
  }, [phase, framing, bytes, revision, shape, powered]);

  // The footer leaves (another page, the tab closes): the connection closes, which is the
  // frame stop with the laser off.
  useEffect(
    () => () => {
      if (sent.current !== null) latest.current.close();
    },
    [],
  );

  const run = (looped: boolean) => {
    const text = bytes(powered);
    if (text === undefined) return;
    void latest.current.start(() => text, looped).then((taken) => {
      if (!taken) return;
      sent.current = text;
      setPhase(looped ? "looping" : "once");
    });
  };
  const start = () => run(true);
  const once = () => run(false);

  const toggle = () => {
    if (cause !== null) return;
    const next = !frame.loop;
    frame.setLoop(next);
    // Released while this app loops: the lap that runs is the last (criterion 1, LP4).
    if (!next && phase === "looping") {
      setPhase("lastLap");
      latest.current.end();
    }
  };

  return { on, cause, phase, outside: loopOutside(status, phase, frame.view), toggle, start, once, power };
}
