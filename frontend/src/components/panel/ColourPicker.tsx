import { SliderTip } from "@/components/SliderTip";
import { HELP_COLOUR, colourSliderName } from "@/lib/sliderNames";
import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";

import { useSliderPointer } from "@/hooks/useSliderPointer";
import { useSliderWheel } from "@/hooks/useSliderWheel";
import type { HsvTriple } from "@/hooks/useStylePanel";
import { type PickerSeen, pickerStep } from "@/lib/pickerSync";

const DEFAULT_WIDTH = 244;
const DEFAULT_AREA_HEIGHT = 96;
const HUE_HEIGHT = 12;
/** The hue slider's pointer target is 24 px high around its 12 px ramp (WCAG 2.5.8,
 * `specs/0047-transform-polish/` criterion 28); the 6 px above and below overlap the gap to
 * its neighbours, which is 8 px, so no layout moves. */
const HUE_TARGET_HEIGHT = 24;
const HUE_TARGET_OVERHANG = (HUE_TARGET_HEIGHT - HUE_HEIGHT) / 2;
/** The thumbs' drawn sizes: a click within them is a click on the thumb. */
const AREA_THUMB = 14;
const HUE_THUMB = 16;

interface Hsv {
  /** Degrees, 0 to 360. */
  h: number;
  /** 0 to 1. */
  s: number;
  /** 0 to 1. */
  v: number;
}

interface ColourPickerProps {
  /** "Stroke", "Fill" or "Background": prefixes the accessible names. */
  name: string;
  /** Packed `0xRRGGBB` of the shared colour. */
  rgb: number;
  /** The edited objects differ in colour: no thumb. */
  mixed: boolean;
  /** The hue, saturation and value of a packed colour (Rust's rounding). */
  hsvOf: (rgb: number) => HsvTriple;
  /** The packed colour of a hue, saturation and value (Rust's rounding). */
  rgbOf: (hue: number, saturation: number, value: number) => number;
  /** A tick of a drag: shown on the canvas, nothing written. */
  onPreview: (hue: number, saturation: number, value: number) => void;
  /** The end of a click: commits what `onPreview` showed, once. */
  onSettle: () => void;
  /** A double-click, or Enter or F2 on a slider: the keyboard goes to the hex field of the
   * same colour block (`specs/0047-transform-polish/` criteria 23 and 25), the picker's one
   * value entry. `origin` is the slider a key was pressed on, `null` for a double-click. */
  onOpenEntry: (origin: HTMLElement | null) => void;
  /** The picker's width and area height in px: 244 and 96 in the panel, 236 and 80 inside a
   * gradient entry box (`specs/0124-gradient-fill` UX notes §7). */
  width?: number;
  areaHeight?: number;
}


const clamp = (value: number, low: number, high: number) =>
  Math.min(high, Math.max(low, value));

/** Paints `draw(x, y)` (a packed colour) for every device pixel of a canvas. */
function paint(
  canvas: HTMLCanvasElement,
  width: number,
  height: number,
  colourAt: (x: number, y: number) => [number, number, number],
) {
  const ratio = window.devicePixelRatio || 1;
  canvas.width = Math.round(width * ratio);
  canvas.height = Math.round(height * ratio);
  const context = canvas.getContext("2d");
  if (!context) {
    return;
  }
  const image = context.createImageData(canvas.width, canvas.height);
  for (let py = 0; py < canvas.height; py += 1) {
    for (let px = 0; px < canvas.width; px += 1) {
      const [r, g, b] = colourAt(
        px / Math.max(1, canvas.width - 1),
        py / Math.max(1, canvas.height - 1),
      );
      const at = (py * canvas.width + px) * 4;
      image.data[at] = r;
      image.data[at + 1] = g;
      image.data[at + 2] = b;
      image.data[at + 3] = 255;
    }
  }
  context.putImageData(image, 0, 0);
}

const channels = (rgb: number): [number, number, number] => [
  (rgb >> 16) & 0xff,
  (rgb >> 8) & 0xff,
  rgb & 0xff,
];

/** A thumb: a 2 px ring inside a 1 px casing, so it reads on every colour. */
function Thumb({
  size,
  left,
  top,
}: {
  size: number;
  left: number;
  top: number;
}) {
  return (
    <span
      aria-hidden
      className="pointer-events-none absolute rounded-full border-2 border-[var(--picker-thumb-ring)]"
      style={{
        width: size,
        height: size,
        left: left - size / 2,
        top: top - size / 2,
        boxShadow:
          "0 0 0 1px var(--picker-thumb-casing), inset 0 0 0 1px var(--picker-thumb-casing)",
      }}
    />
  );
}

/**
 * The inline colour picker (`specs/0017-style-panel-rework` criteria 17 to 21):
 * a saturation and value area and a hue slider, always visible under the Color
 * row, no popup. It keeps its own hue, saturation and value and re-derives them
 * from the stored colour only when the colour changed from outside it, so the
 * hue does not jump while a drag passes through a grey (criterion 20). The
 * rounding to 8-bit RGB, and the hue of a colour, are Rust's (`colour_hsv`);
 * a drag previews per frame and commits once on release
 * (`usePreviewGesture`). The alpha is not in the picker: the Opacity row owns it.
 */
export function ColourPicker({
  name,
  rgb,
  mixed,
  hsvOf,
  rgbOf,
  onPreview,
  onSettle,
  onOpenEntry,
  width = DEFAULT_WIDTH,
  areaHeight = DEFAULT_AREA_HEIGHT,
}: ColourPickerProps) {
  const [hsv, setHsv] = useState<Hsv>({ h: 0, s: 1, v: 1 });
  // The colour the picker last read from outside (and the converter that read it), and the one
  // it last sent.
  const [seen, setSeen] = useState<PickerSeen>({ rgb: null, source: null });
  const [own, setOwn] = useState<number | null>(null);
  const areaCanvas = useRef<HTMLCanvasElement>(null);
  const areaSlider = useRef<HTMLDivElement>(null);
  const hueSlider = useRef<HTMLDivElement>(null);
  // No PageUp or PageDown here: Shift is the keys' coarse step.
  useSliderWheel(areaSlider, "shift");
  useSliderWheel(hueSlider, "shift");
  const hueCanvas = useRef<HTMLCanvasElement>(null);

  const read = pickerStep(seen, rgb, own, hsvOf, mixed);
  if (read !== "keep") {
    setSeen({ rgb, source: hsvOf });
    if (read === "derive") {
      const [hue, saturation, value] = hsvOf(rgb);
      setHsv((previous) => ({
        h: hue < 0 ? previous.h : hue,
        s: saturation,
        v: value,
      }));
    }
  }

  useEffect(() => {
    const canvas = areaCanvas.current;
    if (canvas) {
      const [hr, hg, hb] = channels(rgbOf(hsv.h, 1, 1));
      paint(canvas, width, areaHeight, (x, y) => {
        const light = 1 - y;
        return [
          Math.round((255 + (hr - 255) * x) * light),
          Math.round((255 + (hg - 255) * x) * light),
          Math.round((255 + (hb - 255) * x) * light),
        ];
      });
    }
  }, [hsv.h, rgbOf, width, areaHeight]);
  useEffect(() => {
    const canvas = hueCanvas.current;
    if (canvas) {
      paint(canvas, width, HUE_HEIGHT, (x) => channels(rgbOf(360 * x, 1, 1)));
    }
  }, [rgbOf, width]);

  const apply = (next: Hsv) => {
    const clamped = {
      h: clamp(next.h, 0, 360),
      s: clamp(next.s, 0, 1),
      v: clamp(next.v, 0, 1),
    };
    setOwn(rgbOf(clamped.h, clamped.s, clamped.v));
    setHsv(clamped);
    onPreview(clamped.h, clamped.s, clamped.v);
  };

  // A click acts at the release, a drag after the slop; a drag is committed by the window
  // listener its first tick installs (`usePreviewGesture`), a click by `onSettle`.
  const areaAt = (at: { x: number; y: number }): Hsv => ({
    h: hsv.h,
    s: at.x / width,
    v: 1 - at.y / areaHeight,
  });
  const hueAt = (at: { x: number }): Hsv => ({
    ...hsv,
    h: (360 * at.x) / width,
  });
  const areaPointer = useSliderPointer({
    thumb: () =>
      mixed
        ? null
        : {
            at: { x: hsv.s * width, y: (1 - hsv.v) * areaHeight },
            radius: AREA_THUMB / 2,
          },
    onClick: (at) => {
      apply(areaAt(at));
      onSettle();
    },
    onDrag: (at) => apply(areaAt(at)),
    onDragEnd: () => undefined,
    onDoubleClick: () => onOpenEntry(null),
  });
  const huePointer = useSliderPointer({
    thumb: () =>
      mixed
        ? null
        : {
            at: { x: (hsv.h / 360) * width, y: HUE_TARGET_HEIGHT / 2 },
            radius: HUE_THUMB / 2,
          },
    onClick: (at) => {
      apply(hueAt(at));
      onSettle();
    },
    onDrag: (at) => apply(hueAt(at)),
    onDragEnd: () => undefined,
    onDoubleClick: () => onOpenEntry(null),
  });

  /** Enter or F2 opens the entry as a double-click does (criterion 25). */
  const opensEntry = (event: KeyboardEvent) => {
    if (event.key === "Enter" || event.key === "F2") {
      event.preventDefault();
      onOpenEntry(event.currentTarget as HTMLElement);
      return true;
    }
    return false;
  };

  const step = (event: KeyboardEvent) => (event.shiftKey ? 0.1 : 0.01);

  const areaKeys = (event: KeyboardEvent<HTMLDivElement>) => {
    if (opensEntry(event)) {
      return;
    }
    const by = step(event);
    const moves: Record<string, Partial<Hsv>> = {
      ArrowLeft: { s: hsv.s - by },
      ArrowRight: { s: hsv.s + by },
      ArrowUp: { v: hsv.v + by },
      ArrowDown: { v: hsv.v - by },
    };
    const change = moves[event.key];
    if (change) {
      event.preventDefault();
      apply({ ...hsv, ...change });
    }
  };
  const hueKeys = (event: KeyboardEvent<HTMLDivElement>) => {
    if (opensEntry(event)) {
      return;
    }
    const by = 360 * step(event);
    const delta =
      event.key === "ArrowLeft" || event.key === "ArrowDown"
        ? -by
        : event.key === "ArrowRight" || event.key === "ArrowUp"
          ? by
          : 0;
    if (delta !== 0) {
      event.preventDefault();
      apply({ ...hsv, h: hsv.h + delta });
    }
  };

  const slider =
    "relative cursor-crosshair outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-offset-1 focus-visible:ring-offset-[var(--toolbar-bg)] rounded-[5px]";
  const percentOf = (value: number) => Math.round(value * 100);

  return (
    <div className="flex flex-col gap-2" style={{ width }}>
      <SliderTip
        side="left"
        name={colourSliderName(name, "saturationValue")}
        valueText={
          mixed ? "Mixed" : `saturation ${percentOf(hsv.s)} %, value ${percentOf(hsv.v)} %`
        }
        help={HELP_COLOUR}
      >
        <div
          ref={areaSlider}
          role="slider"
          tabIndex={0}
          aria-keyshortcuts="Enter F2"
          aria-label={colourSliderName(name, "saturationValue")}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={mixed ? undefined : percentOf(hsv.v)}
          aria-valuetext={
            mixed
              ? "Mixed"
              : `Saturation ${percentOf(hsv.s)} %, value ${percentOf(hsv.v)} %`
          }
          className={slider}
          style={{ width, height: areaHeight, touchAction: "none" }}
          onKeyDown={areaKeys}
          {...areaPointer}
        >
          <canvas
            ref={areaCanvas}
            aria-hidden
            className="block rounded-[5px]"
            style={{ width, height: areaHeight }}
          />
          {!mixed && (
            <Thumb
              size={AREA_THUMB}
              left={hsv.s * width}
              top={(1 - hsv.v) * areaHeight}
            />
          )}
        </div>
      </SliderTip>
      <SliderTip
        side="left"
        name={colourSliderName(name, "hue")}
        valueText={mixed ? "Mixed" : `${Math.round(hsv.h)}°`}
        help={HELP_COLOUR}
      >
        <div
          ref={hueSlider}
          role="slider"
          tabIndex={0}
          aria-keyshortcuts="Enter F2"
          aria-label={colourSliderName(name, "hue")}
          aria-valuemin={0}
          aria-valuemax={360}
          aria-valuenow={mixed ? undefined : Math.round(hsv.h)}
          aria-valuetext={mixed ? "Mixed" : `Hue ${Math.round(hsv.h)} degrees`}
          className={`${slider} flex items-center`}
          style={{
            width,
            height: HUE_TARGET_HEIGHT,
            margin: `-${HUE_TARGET_OVERHANG}px 0`,
            touchAction: "none",
          }}
          onKeyDown={hueKeys}
          {...huePointer}
        >
          <canvas
            ref={hueCanvas}
            aria-hidden
            className="block rounded-[6px]"
            style={{ width, height: HUE_HEIGHT }}
          />
          {!mixed && (
            <Thumb
              size={HUE_THUMB}
              left={(hsv.h / 360) * width}
              top={HUE_TARGET_HEIGHT / 2}
            />
          )}
        </div>
      </SliderTip>
    </div>
  );
}
