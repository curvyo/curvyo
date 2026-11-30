import { useEffect, useRef } from "react";
import type { RefObject } from "react";

import {
  WheelBurst,
  type LargeStep,
  type WheelKey,
  canMove,
  isInert,
  wheelDelta,
} from "@/lib/sliderWheel";

const attribute = (element: HTMLElement, name: string): number | null => {
  const text = element.getAttribute(name);
  const value = text === null || text === "" ? Number.NaN : Number(text);
  return Number.isFinite(value) ? value : null;
};

/** A keyboard event for `key`, as the slider's own key handler reads it. */
const keyEvent = (type: "keydown" | "keyup", key: WheelKey, repeat: boolean) =>
  new KeyboardEvent(type, { key: key.key, shiftKey: key.shiftKey, repeat, bubbles: true, cancelable: true });

/**
 * The mouse wheel on a slider (`specs/0168-slider-wheel/`): the one hook of every slider and value
 * field. A turn presses the slider's own arrow key (Shift: its large step, `large`), a burst of
 * turns is a held key, and the key comes up 350 ms after the last turn, so the preview, the
 * step and the single commit are the slider's keyboard rules, not a second copy. The listener is a
 * native, non-passive one (React's `onWheel` cannot `preventDefault`); the slider needs no focus.
 * A wheel over a slider is consumed also at its end; Ctrl or Cmd (browser zoom) and a disabled or
 * read-only slider pass the event on. Pass the ref of the element with the slider's key handler.
 */
export function useSliderWheel(ref: RefObject<HTMLElement | null>, large: LargeStep = "page"): void {
  const mode = useRef(large);
  const burst = useRef<WheelBurst | null>(null);
  useEffect(() => {
    mode.current = large;
  });
  // A slider that goes away in the middle of a burst commits it.
  useEffect(() => {
    const own = new WheelBurst({
      press: (key, repeat) => ref.current?.dispatchEvent(keyEvent("keydown", key, repeat)),
      // A slider that went away is released at the window, where a gesture listens for its key-up.
      release: (key) => (ref.current?.isConnected ? ref.current : window).dispatchEvent(keyEvent("keyup", key, false)),
    });
    burst.current = own;
    return () => own.end();
  }, [ref]);

  // After every render: a value field swaps its element while a value is typed.
  useEffect(() => {
    const element = ref.current;
    if (!element) {
      return undefined;
    }
    const onWheel = (event: WheelEvent) => {
      if (event.ctrlKey || event.metaKey) {
        return;
      }
      if (isInert({ disabled: element.getAttribute("aria-disabled"), readonly: element.getAttribute("aria-readonly") })) {
        return;
      }
      const delta = wheelDelta(event);
      if (delta === 0) {
        return;
      }
      event.preventDefault();
      event.stopPropagation();
      burst.current?.turn(delta, event.shiftKey, mode.current, (direction) =>
        canMove(
          {
            now: attribute(element, "aria-valuenow"),
            min: attribute(element, "aria-valuemin"),
            max: attribute(element, "aria-valuemax"),
          },
          direction,
        ),
      );
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    return () => element.removeEventListener("wheel", onWheel);
  });
}
