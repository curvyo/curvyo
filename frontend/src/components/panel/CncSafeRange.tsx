import { useRef, useState } from "react";
import type { KeyboardEvent } from "react";

import { CncInfoButton } from "@/components/panel/CncInfo";
import { EntryField } from "@/components/panel/EntryField";
import { SLIDER_INSET_PX, SLIDER_THUMB_PX, SliderMarks } from "@/components/ui/slider";
import { useSliderPointer } from "@/hooks/useSliderPointer";
import { useSliderWheel } from "@/hooks/useSliderWheel";
import { safeAfterKey, safeAtPosition, safePosition } from "@/lib/safeRange";

/** The slider's width in px (`specs/hhhm-cnc-materials` `ux-notes.md` 7.2: 172 + 8 + the 64 px field
 * fill the 244 px column) and the inset that keeps the thumb inside it. */
const WIDTH = 172;
const INSET = SLIDER_INSET_PX;
const TARGET_HEIGHT = 24;
const STEP_KEYS = new Set(["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"]);
const MESSAGE = "Safe range is 0 to 100 %.";

/**
 * The page's Safe range slider (`specs/hhhm-cnc-materials` criterion 12, `ux-notes.md` 7.2): the
 * customer's explicit request, the panel's second slider, the Strength slider's look with steps of
 * 5 %. A drag or a key run is held and released as one step "Safe range"; the percent field keeps a
 * typed whole number as typed. "Careful" and "Bold" name the ends; the two result lines are the
 * slider's description.
 */
export function CncSafeRange({
  value,
  line,
  window,
  onSet,
  onReturnFocus,
}: {
  value: number;
  /** "Flat 3.175 mm: 313 m/min, 0.061 mm per tooth". */
  line: string;
  /** "Window 0.050 to 0.095 mm". */
  window: string | null;
  /** A click, a release or a typed value: the refusal text, empty when taken. */
  onSet: (percent: number) => string;
  onReturnFocus: () => void;
}) {
  const track = useRef<HTMLDivElement>(null);
  const keyRun = useRef(false);
  const [held, setHeld] = useState<number | null>(null);
  const shown = held ?? value;
  const width = WIDTH - 2 * INSET;
  const describedBy = "cnc-safe-range-lines";
  const cancel = () => {
    keyRun.current = false;
    setHeld(null);
  };
  const release = () => {
    if (held !== null && held !== value) onSet(held);
    setHeld(null);
  };
  useSliderWheel(track);
  const pointer = useSliderPointer({
    thumb: () => ({ at: { x: INSET + safePosition(shown, width), y: TARGET_HEIGHT / 2 }, radius: SLIDER_THUMB_PX / 2 }),
    onClick: (at) => onSet(safeAtPosition(at.x - INSET, width)),
    onDrag: (at) => setHeld(safeAtPosition(at.x - INSET, width)),
    onDragEnd: release,
    onPointerCancel: cancel,
    onEscape: cancel,
    onDoubleClick: () => undefined,
  });
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape" && keyRun.current) {
      event.preventDefault();
      event.stopPropagation();
      cancel();
      return;
    }
    const next = safeAfterKey(shown, event.key);
    if (next === null) return;
    event.preventDefault();
    keyRun.current = true;
    setHeld(next);
  };
  const endKeyRun = () => {
    if (keyRun.current) {
      keyRun.current = false;
      release();
    }
  };
  const submit = (text: string): string => {
    const parsed = Number(text.trim().replace(",", "."));
    if (text.trim() === "" || !Number.isFinite(parsed) || parsed < 0 || parsed > 100) return "invalid:range";
    const whole = Math.round(parsed);
    if (whole === value) return "unchanged";
    return onSet(whole) === "" ? "committed" : "invalid:range";
  };
  return (
    <div className="flex w-[244px] flex-col">
      <div className="flex h-7 items-center justify-between">
        <span className="text-xs font-semibold text-[var(--toolbar-icon)]">Safe range</span>
        <CncInfoButton entry="safe range" origin="page:safe range" />
      </div>
      <div className="flex h-7 items-center gap-2">
        <div
          ref={track}
          role="slider"
          tabIndex={0}
          aria-label="Safe range"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={shown}
          aria-valuetext={`${shown} %, ${line.replace(/^[^:]*: /, "").replace("per tooth", "per tooth")}`}
          aria-describedby={describedBy}
          className="group relative shrink-0 cursor-pointer rounded-[5px] outline-none"
          style={{ width: WIDTH, height: TARGET_HEIGHT, touchAction: "manipulation" }}
          onPointerDown={pointer.onPointerDown}
          onPointerMove={pointer.onPointerMove}
          onPointerUp={pointer.onPointerUp}
          onPointerCancel={pointer.onPointerCancel}
          onKeyDown={onKeyDown}
          onKeyUp={(event) => {
            if (STEP_KEYS.has(event.key)) endKeyRun();
          }}
          onBlur={endKeyRun}
        >
          <SliderMarks thumbLeft={INSET + safePosition(shown, width)} />
        </div>
        <EntryField
          label="Safe range, percent"
          prefix=""
          shown={String(shown)}
          mixed={false}
          suffix="%"
          width={64}
          commitOnBlur
          inputMode="decimal"
          messages={{ range: MESSAGE }}
          onSubmit={submit}
          onReturnFocus={onReturnFocus}
        />
      </div>
      <div aria-hidden className="relative h-4 text-xs text-[var(--panel-muted-fg)]" style={{ width: WIDTH }}>
        <span className="absolute left-0">Careful</span>
        <span className="absolute right-0">Bold</span>
      </div>
      <div id={describedBy} className="flex flex-col text-[11px] tabular-nums text-[var(--panel-muted-fg)]">
        <span className="truncate">{line}</span>
        {window ? <span className="truncate">{window}</span> : null}
      </div>
    </div>
  );
}
