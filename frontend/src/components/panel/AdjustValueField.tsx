import { useRef, useState } from "react";

import { ValueField } from "@/components/panel/ValueField";
import { type AdjustTrack, adjustBar, adjustStepped, adjustText, adjustValueAt, adjustZero } from "@/lib/adjustTrack";
import { HELP_SETTINGS_FIELD } from "@/lib/sliderNames";

/** The keys of a step run: one write at their key-up (a wheel burst is a run, `useSliderWheel`). */
const RUN_KEYS = new Set(["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageUp", "PageDown", "Home", "End"]);

interface AdjustValueFieldProps {
  /** The visible label inside the field ("Radius", "Strength"). */
  label: string;
  /** The accessible name ("Sharpen Radius, mm"). */
  name: string;
  value: number;
  track: AdjustTrack;
  /** The fixed unit ("mm", "%"); empty for none. */
  unit: string;
  width: number;
  /** The refusal of a typed value out of range. */
  range: string;
  /** Reads a typed text: the number, or `null` for one the field refuses itself (Strength takes
   * whole percent only); a plain number with "." or "," by default. */
  parse?: (text: string) => number | null;
  /** Each value a gesture shows before its write (Strength's derived line follows it). */
  onShow?: (value: number) => void;
  /** Escape during a gesture: the shown value is dropped. */
  onDrop?: () => void;
  /** The one write of a gesture or a typed value; the refusal text, empty when taken. */
  onCommit: (value: number) => string;
  onReturnFocus: () => void;
}

/**
 * One number of the Adjustments group as the panel's Value field (`specs/cb8k-image-sharpen`
 * criterion 29, `docs/ui-elements.md` §10): label inside left, unit inside right, the bar in its
 * range. A drag or a press shows the value and writes it once at its end; a run of arrow keys or a
 * wheel burst (its key-up comes 350 ms after the last notch) writes once at the key-up, so every
 * gesture is one undo step. Typing writes at Enter; the session answers with its message.
 */
export function AdjustValueField(props: AdjustValueFieldProps) {
  const { label, name, value, track, unit, width, range, parse = typedNumber, onShow, onDrop, onCommit, onReturnFocus } = props;
  const [draft, setDraft] = useState<number | null>(null);
  const draftRef = useRef<number | null>(null);
  const pressing = useRef(false);
  // The value when the gesture began: `onShow` may move `value` itself during the gesture (Strength
  // holds each shown value), so the end compares with this, not with the current `value`.
  const start = useRef<number | null>(null);
  const shown = draft ?? value;
  const zero = adjustZero(track);
  const bar = adjustBar(track, shown);
  const show = (next: number | null) => {
    if (start.current === null) start.current = value;
    draftRef.current = next;
    setDraft(next);
    if (next !== null) onShow?.(next);
  };
  // The end of a gesture: its one write, when it changed the value.
  const release = () => {
    const next = draftRef.current;
    const from = start.current ?? value;
    pressing.current = false;
    start.current = null;
    draftRef.current = null;
    setDraft(null);
    if (next === null) return;
    if (next !== from) onCommit(next);
    else onDrop?.();
  };
  const drop = () => {
    pressing.current = false;
    start.current = null;
    draftRef.current = null;
    setDraft(null);
    onDrop?.();
  };
  return (
    <div
      data-adjust-value=""
      style={{ width }}
      onPointerDownCapture={(event) => {
        if (event.button === 0) pressing.current = true;
      }}
      onKeyDownCapture={(event) => {
        pressing.current = false;
        // Page Up and Down are the large step, as Shift+Up and Down (`0135` criterion 26).
        if ((event.key === "PageUp" || event.key === "PageDown") && (event.target as HTMLElement).getAttribute("role") === "spinbutton") {
          event.preventDefault();
          show(adjustStepped(track, draftRef.current ?? value, event.key === "PageUp" ? 1 : -1, "coarse"));
        }
      }}
      onKeyUp={(event) => {
        if (RUN_KEYS.has(event.key)) release();
      }}
      onBlur={() => {
        if (!pressing.current) release();
      }}
    >
      <ValueField
        label={label}
        smallLabel
        name={name}
        text={adjustText(track, shown)}
        bar={zero === null ? bar : Math.max(zero, bar)}
        barFrom={zero === null ? 0 : Math.min(zero, bar)}
        zero={zero}
        mixed={false}
        resettable={false}
        noResetSlot
        width={width}
        help={HELP_SETTINGS_FIELD}
        unit={unit}
        valueNow={shown}
        valueMin={track.min}
        valueMax={track.max}
        unitWords={unitWords(unit)}
        defaultText=""
        messages={{ range }}
        onPreview={(p, grid) => {
          const next = adjustValueAt(track, p, grid);
          show(next);
          // Home and End are a step of their own; a press or a drag ends at its release.
          if (!pressing.current) release();
        }}
        onSettle={release}
        onStep={(steps, grid) => show(adjustStepped(track, draftRef.current ?? value, steps, grid))}
        onReset={() => undefined}
        onSubmit={(typed) => {
          if (typed.trim() === "") return "unchanged";
          const number = parse(typed);
          if (number === null) return "invalid:range";
          if (Number(number.toFixed(track.decimals)) === Number(value.toFixed(track.decimals))) return "unchanged";
          return onCommit(number) === "" ? "committed" : "invalid:range";
        }}
        onCancel={drop}
        onReturnFocus={() => {
          if (pressing.current) release();
          onReturnFocus();
        }}
      />
    </div>
  );
}

/** A typed number with "." or ",", else `null`. */
function typedNumber(text: string): number | null {
  const trimmed = text.trim().replace(",", ".");
  const number = trimmed === "" ? Number.NaN : Number(trimmed);
  return Number.isFinite(number) ? number : null;
}

/** The unit spelled out for `aria-valuetext`. */
function unitWords(unit: string): string {
  if (unit === "%") return "percent";
  if (unit === "mm") return "millimetres";
  if (unit === "px") return "pixels";
  if (unit === "°") return "degrees";
  return "";
}
