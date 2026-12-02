import { LoaderCircle, Mountain, Pause, Play, Rotate3d } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { usePlayBar } from "@/hooks/usePlayBar";
import { usePublishPlayBarClearance } from "@/hooks/usePlayBarClearance";
import { useSliderPointer } from "@/hooks/useSliderPointer";
import { useSliderWheel } from "@/hooks/useSliderWheel";
import type { WasmSession } from "@/lib/editorSession";
import { barPlace, readoutParts, sliderMinWidth } from "@/lib/outputText";
import { SLIDER_INSET_PX, SLIDER_THUMB_PX, SliderMarks } from "@/components/ui/slider";

const THUMB = SLIDER_THUMB_PX;
/** The narrowest bar with the plotter's tool line (`0159` 20.3: as embroidery E14). */
const TOOL_LINE_BAR_MIN = 440;

/** The narrowest CNC bar: two lines, Material and the 3D slot (`0161` UX 24.1, N46). */
const CNC_BAR_MIN = 520;
/** How long a map builds before Material shows the busy look (`0161` UX 24.1). */
const BUSY_AFTER_MS = 150;

/** The embroidery Speed segments (`0160` E13: 1× is the machine's speed). */
const SPEEDS = [1, 4, 16];
/** The embroidery bar's minimum width, which holds the Speed segments (`0160` E14). */
const SPEED_BAR_MIN = 440;
const INSET = SLIDER_INSET_PX;
const TARGET_HEIGHT = 24;

/** Where the page frame is in the canvas, px. */
export interface BarFrame {
  left: number;
  bottom: number;
  width: number;
}

/** The slider's width, tracked: the pointer rules work in the slider's own pixels. */
function useWidth(ref: React.RefObject<HTMLElement | null>): number {
  const [width, setWidth] = useState(200);
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return undefined;
    const read = () => setWidth(element.getBoundingClientRect().width);
    read();
    const observer = new ResizeObserver(read);
    observer.observe(element);
    return () => observer.disconnect();
  }, [ref]);
  return width;
}

/**
 * The play bar of the Toolpath view (`specs/0029-laser-job-preview-and-output` criterion 37; UX
 * notes 5): Play and Pause as one symbol button, the one slider of the job's time (the look and
 * pointer rules of the Ratio sliders, `useSliderPointer`), and the time-only readout on one line. Shown only while the
 * page's Toolpath view is pressed; the controls are disabled, not hidden, while nothing runs.
 */
export function PlayBar({ getSession, frame }: { getSession: () => WasmSession | null; frame: BarFrame }) {
  const play = usePlayBar(getSession);
  const bar = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const trackWidth = useWidth(track);
  const [barHeight, setBarHeight] = useState(40);
  const [canvas, setCanvas] = useState({ width: 10000, height: 10000 });
  const [leftInset, setLeftInset] = useState(8);
  // The bar's own height (it wraps) and the canvas it sticks to.
  useLayoutEffect(() => {
    const element = bar.current;
    const parent = element?.parentElement;
    if (!element || !parent) return undefined;
    const read = () => {
      setBarHeight(element.getBoundingClientRect().height);
      setCanvas({ width: parent.clientWidth, height: parent.clientHeight });
      // The tool columns end at `--rail-right`; the bar keeps 12 px from them.
      const rail = parseFloat(getComputedStyle(parent).getPropertyValue("--rail-right"));
      setLeftInset(Number.isFinite(rail) ? rail + 12 : 8);
    };
    read();
    const observer = new ResizeObserver(read);
    observer.observe(element);
    observer.observe(parent);
    return () => observer.disconnect();
  }, []);
  const view = play.view;
  const place = barPlace(frame, canvas, barHeight, leftInset);
  usePublishPlayBarClearance(canvas.height - place.top);
  const fraction = view?.fraction ?? 1;
  const enabled = view?.enabled ?? false;
  const inner = Math.max(1, trackWidth - 2 * INSET);
  const thumbLeft = INSET + fraction * inner;
  const at = (x: number) => Math.min(1, Math.max(0, (x - INSET) / inner));
  useSliderWheel(track);
  const pointer = useSliderPointer({
    thumb: () => ({ at: { x: thumbLeft, y: TARGET_HEIGHT / 2 }, radius: THUMB / 2 }),
    onClick: (point) => play.seek(at(point.x)),
    onDrag: (point) => play.seek(at(point.x)),
    onDragEnd: () => {},
    onDoubleClick: () => {},
  });
  const readout = view?.readout ?? "";
  const material = view?.material ?? null;
  // A CNC bar always has its second line, so it never changes height (`0161` UX 24.1).
  const toolLine = view?.toolLine ?? (material ? "" : null);
  const busy = useBusy(material?.building ?? false);
  const playing = view?.playing ?? false;
  const Glyph = playing ? Pause : Play;
  const name = playing ? "Pause" : "Play";
  return (
    <div
      ref={bar}
      role="group"
      aria-label="Toolpath playback"
      data-play-bar
      className={`pointer-events-auto absolute z-10 flex items-center gap-x-2.5 rounded-[8px] bg-[var(--toolbar-bg)] px-2 ${toolLine === null ? "h-9" : "h-14 flex-col items-stretch justify-center"}`}
      style={{
        ...place,
        ...(view?.speed ? { width: Math.max(place.width, SPEED_BAR_MIN) } : {}),
        ...(toolLine !== null ? { width: Math.max(place.width, material ? CNC_BAR_MIN : TOOL_LINE_BAR_MIN) } : {}),
        boxShadow: "var(--panel-elevation-shadow)",
      }}
    >
      <div className={toolLine === null ? "contents" : "flex h-9 items-center gap-x-2.5"}>
      <Tooltip side="top" content={name}>
        <button
          type="button"
          aria-label={name}
          disabled={!enabled}
          onClick={play.toggle}
          className="inline-flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] disabled:opacity-40 disabled:hover:bg-transparent"
        >
          <Glyph size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
        </button>
      </Tooltip>
      <div
        ref={track}
        role="slider"
        tabIndex={enabled ? 0 : -1}
        aria-label="Run position"
        aria-disabled={!enabled}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(fraction * 100)}
        aria-valuetext={readout}
        className={`group relative flex-1 rounded-[5px] outline-none ${enabled ? "cursor-pointer" : "opacity-40"}`}
        style={{ height: TARGET_HEIGHT, minWidth: sliderMinWidth(place.width), touchAction: "manipulation" }}
        onPointerDown={enabled ? pointer.onPointerDown : undefined}
        onPointerMove={enabled ? pointer.onPointerMove : undefined}
        onPointerUp={enabled ? pointer.onPointerUp : undefined}
        onPointerCancel={enabled ? pointer.onPointerCancel : undefined}
        onKeyDown={(event) => {
          if (enabled && play.key(event.key)) event.preventDefault();
        }}
      >
        <SliderMarks thumbLeft={thumbLeft} />
      </div>
      <span
        data-play-readout
        className="flex shrink-0 items-center gap-1 whitespace-nowrap text-xs tabular-nums text-[var(--toolbar-icon)]"
      >
        {view?.colour ? (
          // The thread of the colour block at the head (embroidery, `0160` E11).
          <span aria-hidden className="size-2.5 shrink-0 rounded-sm" style={{ background: view.colour }} />
        ) : null}
        {readoutParts(readout).map((part, index) => (
          <span key={index} className={part.muted ? "text-[var(--panel-muted-fg)]" : undefined}>
            {part.text}
          </span>
        ))}
      </span>
      {material ? (
        <span className="flex shrink-0 items-center gap-1">
          <MaterialToggle pressed={material.on} busy={busy} onPress={play.toggleMaterial} />
          {/* The 3D toggle in the slot C9 kept for it, there only while Material is on (`0161` UX 25.1). */}
          {material.on ? (
            <ThreeDToggle pressed={material.threeD} onPress={play.toggle3d} />
          ) : (
            <span aria-hidden data-slot-3d className="size-7 shrink-0" />
          )}
        </span>
      ) : null}
      {view?.speed ? (
        // The bar's own segments (the Choice-strip rule for bars, UX unify 7), session state.
        <div role="radiogroup" aria-label="Speed" className="flex shrink-0 gap-px">
          {SPEEDS.map((speed) => (
            <button
              key={speed}
              type="button"
              role="radio"
              aria-checked={view.speed === speed}
              tabIndex={view.speed === speed ? 0 : -1}
              onClick={() => play.setSpeed(speed)}
              onKeyDown={(event) => {
                const at = SPEEDS.indexOf(view.speed ?? 16);
                const next = event.key === "ArrowRight" ? at + 1 : event.key === "ArrowLeft" ? at - 1 : null;
                if (next === null) return;
                event.preventDefault();
                play.setSpeed(SPEEDS[Math.max(0, Math.min(SPEEDS.length - 1, next))]);
              }}
              className="h-7 w-8 rounded text-xs tabular-nums text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] aria-checked:bg-[var(--value-fill)]"
            >
              {speed}×
            </button>
          ))}
        </div>
      ) : null}
      </div>
      {toolLine !== null ? (
        // `0159` 20.3: the tool line under Play and the slider, there even when empty so the bar
        // keeps its height during a run; a long text truncates, whole in the tooltip. A CNC bar
        // puts "Removed: 12.4 cm³" at its right while Material is on (`0161` UX 24.1).
        <div className="flex h-4 items-center gap-2.5">
          <p role="status" aria-live="polite" title={toolLine} className="min-w-0 flex-1 truncate text-xs text-[var(--toolbar-icon)]">
            {toolLine}
          </p>
          {material?.on && material.removed ? <RemovedText text={material.removed} /> : null}
        </div>
      ) : null}
    </div>
  );
}

/** Whether `building` has lasted `BUSY_AFTER_MS`: a short build shows no busy look. */
function useBusy(building: boolean): boolean {
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!building) {
      setBusy(false);
      return undefined;
    }
    const timer = window.setTimeout(() => setBusy(true), BUSY_AFTER_MS);
    return () => window.clearTimeout(timer);
  }, [building]);
  return busy;
}

/**
 * The Material toggle of a CNC play bar (`specs/0161` criterion 106, UX 24.1): a 28 px symbol
 * button, `Mountain`, pressed in the Link-corners look; `LoaderCircle` while a map takes long.
 */
function MaterialToggle({ pressed, busy, onPress }: { pressed: boolean; busy: boolean; onPress: () => void }) {
  const Glyph = busy ? LoaderCircle : Mountain;
  return (
    <Tooltip side="top" content="Material">
      <button
        type="button"
        aria-label="Material"
        aria-pressed={pressed}
        aria-busy={busy}
        onClick={onPress}
        className="inline-flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] aria-pressed:bg-[var(--toolbar-icon-active-bg)] aria-pressed:text-[var(--toolbar-icon-active-fg)]"
      >
        <Glyph size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden className={busy ? "animate-spin" : undefined} />
      </button>
    </Tooltip>
  );
}

/**
 * The 3D toggle of a CNC play bar (`specs/0161` criterion 116, UX 25.1): a 28 px symbol button,
 * `Rotate3d`, pressed in the Link-corners look, as Material.
 */
function ThreeDToggle({ pressed, onPress }: { pressed: boolean; onPress: () => void }) {
  return (
    <Tooltip side="top" content="3D">
      <button
        type="button"
        aria-label="3D"
        aria-pressed={pressed}
        onClick={onPress}
        className="inline-flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] aria-pressed:bg-[var(--toolbar-icon-active-bg)] aria-pressed:text-[var(--toolbar-icon-active-fg)]"
      >
        <Rotate3d size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
      </button>
    </Tooltip>
  );
}

/** "Removed: 12.4 cm³", 12 px tabular, the unit muted. */
function RemovedText({ text }: { text: string }) {
  const unit = " cm³";
  const number = text.endsWith(unit) ? text.slice(0, -unit.length) : text;
  return (
    <span data-removed className="shrink-0 whitespace-nowrap text-xs tabular-nums text-[var(--toolbar-icon)]">
      {number}
      {text.endsWith(unit) ? <span className="text-[var(--panel-muted-fg)]">{unit}</span> : null}
    </span>
  );
}
