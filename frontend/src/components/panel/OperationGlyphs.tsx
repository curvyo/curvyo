import { CircleHelp } from "lucide-react";

import type { OperationKind } from "@/lib/operationsView";

/** The dot ramp of Image (`ux-notes.md` 2.1): 2 x 2 squares on a 4-unit pitch, four columns
 * falling in density, 4, 3, 2 and 1 dots. */
const IMAGE_DOTS: readonly (readonly [number, number])[] = [
  [1, 1], [1, 5], [1, 9], [1, 13],
  [5, 1], [5, 5], [5, 13],
  [9, 1], [9, 9],
  [13, 5],
];

/** Wavy's box (`0159` 20.1): two waves of 1.25 on the top and bottom edges, x 2.25 to 13.75. */
const WAVY_POINTS =
  "2.25,3.5 2.5,3.16 2.75,2.85 3,2.59 3.25,2.39 3.5,2.28 3.75,2.25 4,2.32 4.25,2.48 4.5,2.71 4.75,3 5,3.33 5.25,3.67 5.5,4 5.75,4.29 6,4.52 6.25,4.68 6.5,4.75 6.75,4.72 7,4.61 7.25,4.41 7.5,4.15 7.75,3.84 8,3.5 8.25,3.16 8.5,2.85 8.75,2.59 9,2.39 9.25,2.28 9.5,2.25 9.75,2.32 10,2.48 10.25,2.71 10.5,3 10.75,3.33 11,3.67 11.25,4 11.5,4.29 11.75,4.52 12,4.68 12.25,4.75 12.5,4.72 12.75,4.61 13,4.41 13.25,4.15 13.5,3.84 13.75,3.5 13.75,12.5 13.5,12.16 13.25,11.85 13,11.59 12.75,11.39 12.5,11.28 12.25,11.25 12,11.32 11.75,11.48 11.5,11.71 11.25,12 11,12.33 10.75,12.67 10.5,13 10.25,13.29 10,13.52 9.75,13.68 9.5,13.75 9.25,13.72 9,13.61 8.75,13.41 8.5,13.15 8.25,12.84 8,12.5 7.75,12.16 7.5,11.85 7.25,11.59 7,11.39 6.75,11.28 6.5,11.25 6.25,11.32 6,11.48 5.75,11.71 5.5,12 5.25,12.33 5,12.67 4.75,13 4.5,13.29 4.25,13.52 4,13.68 3.75,13.75 3.5,13.72 3.25,13.61 3,13.41 2.75,13.15 2.5,12.84 2.25,12.5";

/** A regular 32-gon of radius `r` centred on (8, 8), as `points` (Ripple, `0160` 19.1). */
function ring(r: number): string {
  return Array.from({ length: 32 }, (_, k) => {
    const a = (k * 2 * Math.PI) / 32;
    // oxlint-disable-next-line no-restricted-properties -- a glyph drawn at three decimals, nothing is stored
    return `${(8 + r * Math.cos(a)).toFixed(3)},${(8 + r * Math.sin(a)).toFixed(3)}`;
  }).join(" ");
}

/**
 * The kind glyphs of the Operations tab (`specs/0101-laser-operations` `ux-notes.md` section 3):
 * 16 px, `currentColor`, 1.5 px stroke. The shape carries the kind; only Cut, Cut-out, Perforate and Wavy are red
 * (`--cut`), by the look of the canvas (customer 2026-11-10).
 */
export function OperationGlyph({ kind, size = 16 }: { kind: OperationKind; size?: number }) {
  const common = {
    width: size,
    height: size,
    viewBox: "0 0 16 16",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.5,
    "aria-hidden": true,
    focusable: false,
    className: "shrink-0",
  } as const;
  // The hatch of Engrave: three 45 degree lines inside the square (ux-notes section 3).
  const hatch = (
    <>
      <line x1="2" y1="6" x2="10" y2="14" strokeWidth={1} />
      <line x1="2" y1="2" x2="14" y2="14" strokeWidth={1} />
      <line x1="6" y1="2" x2="14" y2="10" strokeWidth={1} />
    </>
  );
  switch (kind) {
    case "cut":
      return (
        <svg {...common} style={{ color: "var(--cut)" }}>
          <rect x="2.25" y="2.25" width="11.5" height="11.5" />
        </svg>
      );
    case "score":
      return (
        <svg {...common}>
          <line x1="2" y1="8" x2="14" y2="8" strokeDasharray="0.01 3" strokeLinecap="round" />
        </svg>
      );
    case "engrave":
      return <svg {...common}>{hatch}</svg>;
    case "engrave_outline":
      return (
        <svg {...common}>
          {hatch}
          <rect x="0.75" y="0.75" width="14.5" height="14.5" />
        </svg>
      );
    case "cut_out":
      return (
        <svg {...common} style={{ color: "var(--cut)" }}>
          <rect x="2.25" y="2.25" width="11.5" height="11.5" strokeDasharray="4 2" />
        </svg>
      );
    case "image":
      return (
        <svg {...common} fill="currentColor" stroke="none">
          {IMAGE_DOTS.map(([x, y]) => (
            <rect key={`${x}-${y}`} x={x} y={y} width="2" height="2" />
          ))}
        </svg>
      );
    // The plotter's Perforate (`0159` 19.1): the Cut square dashed 1.5 on 1.5, red.
    case "perforate":
      return (
        <svg {...common} style={{ color: "var(--cut)" }}>
          <rect x="2.25" y="2.25" width="11.5" height="11.5" strokeDasharray="1.5 1.5" />
        </svg>
      );
    // The plotter's slice 4 kinds (`0159` 20.1): Wavy red, the rest ink.
    case "wavy":
      return (
        <svg {...common} style={{ color: "var(--cut)" }}>
          <polygon points={WAVY_POINTS} strokeLinejoin="round" />
        </svg>
      );
    case "deboss":
      return (
        <svg {...common}>
          <polyline points="2,6 6,6 8,10 10,6 14,6" strokeLinejoin="round" />
        </svg>
      );
    case "engrave_line":
      return (
        <svg {...common}>
          <line x1="2" y1="8" x2="14" y2="8" />
          <line x1="3.5" y1="11" x2="5.5" y2="5" strokeWidth={1} />
          <line x1="7" y1="11" x2="9" y2="5" strokeWidth={1} />
          <line x1="10.5" y1="11" x2="12.5" y2="5" strokeWidth={1} />
        </svg>
      );
    case "foil":
      return (
        <svg {...common}>
          <polygon points="5.25,5.5 10.75,5.5 12.5,6.25 13.25,8 12.5,9.75 10.75,10.5 5.25,10.5 3.5,9.75 2.75,8 3.5,6.25" strokeLinejoin="round" />
        </svg>
      );
    // The families' kinds (ADR 0098 decision 3, `0159` 7.1, `0160` 2, `0161` 2): shape only.
    case "draw":
      return (
        <svg {...common}>
          <path d="M3 13 L11 5 L13 7 L5 15 Z" strokeLinejoin="round" />
          <line x1="2" y1="14" x2="3" y2="13" />
        </svg>
      );
    case "running_stitch":
      return (
        <svg {...common}>
          <line x1="2" y1="8" x2="14" y2="8" strokeDasharray="2.5 1.5" />
        </svg>
      );
    // `0160` 18.1: Bean the Running line bold, Manual nodes on a polyline, Zigzag open along the line.
    case "bean_stitch":
      return (
        <svg {...common}>
          <line x1="2" y1="8" x2="14" y2="8" strokeWidth={2.5} strokeDasharray="3 1.5" strokeLinecap="butt" />
        </svg>
      );
    case "manual_stitch":
      return (
        <svg {...common}>
          <polyline points="2,12 6,5 10,11 14,4" strokeWidth={1} strokeLinejoin="round" />
          {[[2, 12], [6, 5], [10, 11], [14, 4]].map(([x, y]) => (
            <rect key={`${x}-${y}`} x={x - 1.5} y={y - 1.5} width="3" height="3" fill="currentColor" stroke="none" />
          ))}
        </svg>
      );
    case "zigzag_stitch":
      return (
        <svg {...common}>
          <polyline points="2,10 4,6 6,10 8,6 10,10 12,6 14,10" strokeLinejoin="round" />
        </svg>
      );
    // `0160` 19.1: E-stitch a blanket stitch, Ripple three concentric rings.
    case "e_stitch":
      return (
        <svg {...common}>
          <polyline points="2,12 14,12" />
          <polyline points="4,12 4,5" />
          <polyline points="8,12 8,5" />
          <polyline points="12,12 12,5" />
        </svg>
      );
    case "ripple":
      return (
        <svg {...common}>
          {[6.5, 4, 1.5].map((r) => (
            <polygon key={r} points={ring(r)} strokeLinejoin="round" />
          ))}
        </svg>
      );
    case "tatami_fill":
      return (
        <svg {...common}>
          <line x1="2" y1="4" x2="14" y2="4" strokeDasharray="3 1" />
          <line x1="2" y1="8" x2="14" y2="8" strokeDasharray="1 1 3 1" />
          <line x1="2" y1="12" x2="14" y2="12" strokeDasharray="3 1" />
        </svg>
      );
    case "satin":
      return (
        <svg {...common}>
          <path d="M3 3 L13 5 L3 7 L13 9 L3 11 L13 13" strokeLinejoin="round" />
        </svg>
      );
    // `0160` 21.1: three nested closed squares, sides 12, 7 and 2.
    case "contour":
      return (
        <svg {...common}>
          <rect x="2" y="2" width="12" height="12" />
          <rect x="4.5" y="4.5" width="7" height="7" />
          <rect x="7" y="7" width="2" height="2" />
        </svg>
      );
    // `0160` 21.1: Guided's three dashed arcs, Meander's square wave, Circular's spiral and
    // Gradient's thinning dashed rows.
    case "guided":
      return (
        <svg {...common}>
          {[0, 4, 8].map((dy) => (
            <polyline key={dy} points={`2,${6 + dy} 5,${4 + dy} 8,${3.5 + dy} 11,${4 + dy} 14,${6 + dy}`} strokeDasharray="3 1" />
          ))}
        </svg>
      );
    case "meander":
      return (
        <svg {...common}>
          <polyline points="2,13 2,3 6,3 6,13 10,13 10,3 14,3 14,13" strokeLinejoin="round" />
        </svg>
      );
    case "circular":
      return (
        <svg {...common}>
          <polyline points="9.00,8.00 9.08,8.29 9.06,8.61 8.95,8.95 8.73,9.26 8.41,9.52 8.00,9.69 7.53,9.74 7.04,9.66 6.56,9.44 6.14,9.07 5.82,8.59 5.62,8.00 5.60,7.36 5.74,6.70 6.08,6.08 6.58,5.55 7.24,5.15 8.00,4.94 8.82,4.93 9.65,5.15 10.41,5.59 11.05,6.24 11.51,7.06 11.75,8.00 11.73,9.00 11.45,9.99 10.89,10.89 10.10,11.64 9.12,12.18 8.00,12.44 6.82,12.40 5.67,12.04 4.62,11.38 3.76,10.45 3.16,9.30 2.88,8.00 2.94,6.64 3.36,5.32 4.13,4.13 5.21,3.16 6.53,2.50 8.00,2.19 9.53,2.27 11.02,2.77 12.35,3.65 13.43,4.86 14.17,6.35 14.50,8.00" />
        </svg>
      );
    case "gradient":
      return (
        <svg {...common}>
          {[2.5, 4.5, 7.5, 12.5].map((y) => (
            <line key={y} x1="2" y1={y} x2="14" y2={y} strokeDasharray="3 1" />
          ))}
        </svg>
      );
    // `0160` 26.1: Pattern stitch's diamonds on a line, Cross stitch's four X's, Tartan's plaid.
    case "pattern_stitch":
      return (
        <svg {...common}>
          <line x1="1" y1="12" x2="15" y2="12" />
          {[4, 8, 12].map((x) => (
            <polygon key={x} points={`${x},5.5 ${x + 2},8.5 ${x},11.5 ${x - 2},8.5`} strokeWidth={1.25} strokeLinejoin="round" />
          ))}
        </svg>
      );
    case "cross_stitch":
      return (
        <svg {...common} strokeWidth={1.25}>
          {[
            [0, 0],
            [6, 0],
            [0, 6],
            [6, 6],
          ].map(([dx, dy]) => (
            <g key={`${dx}-${dy}`}>
              <line x1={3 + dx} y1={3 + dy} x2={7 + dx} y2={7 + dy} />
              <line x1={7 + dx} y1={3 + dy} x2={3 + dx} y2={7 + dy} />
            </g>
          ))}
        </svg>
      );
    case "tartan":
      return (
        <svg {...common} strokeWidth={1}>
          <rect x="1.5" y="1.5" width="13" height="13" />
          <line x1="5.5" y1="1.5" x2="5.5" y2="14.5" strokeWidth={2.5} />
          <line x1="11" y1="1.5" x2="11" y2="14.5" />
          <line x1="1.5" y1="5.5" x2="14.5" y2="5.5" strokeWidth={2.5} />
          <line x1="1.5" y1="11" x2="14.5" y2="11" />
        </svg>
      );
    // `0160` 30.1: a capital A, a needle from (10, 3) to (15, 15) and its eye (`stitch_symbol.rs`).
    case "lettering":
      return (
        <svg {...common}>
          <polyline points="2,14 7,2 12,14" strokeLinejoin="round" />
          <line x1="3.67" y1="10" x2="10.33" y2="10" />
          <line x1="10" y1="3" x2="15" y2="15" />
          <rect x="10.5" y="4" width="1" height="2" strokeWidth={0.5} />
        </svg>
      );
    // `0160` 20.1: two rails widening to the right with a 1 px zigzag between them.
    case "satin_column":
      return (
        <svg {...common}>
          <polyline points="2,5 14,3" />
          <polyline points="2,11 14,13" />
          <polyline
            points="3,11.17 4.5,4.58 6,11.67 7.5,4.08 9,12.17 10.5,3.58 12,12.67 13.5,3.08"
            strokeWidth={1}
            strokeLinejoin="round"
          />
        </svg>
      );
    case "profile_outside":
      return (
        <svg {...common}>
          <rect x="4.25" y="4.25" width="7.5" height="7.5" strokeWidth={1} />
          <rect x="1.25" y="1.25" width="13.5" height="13.5" strokeDasharray="3 1.5" />
        </svg>
      );
    case "profile_inside":
      return (
        <svg {...common}>
          <rect x="1.25" y="1.25" width="13.5" height="13.5" strokeWidth={1} />
          <rect x="4.25" y="4.25" width="7.5" height="7.5" strokeDasharray="3 1.5" />
        </svg>
      );
    case "profile_on_line":
      return (
        <svg {...common}>
          <rect x="2.75" y="2.75" width="10.5" height="10.5" strokeWidth={1} />
          <rect x="2.75" y="2.75" width="10.5" height="10.5" strokeDasharray="3 1.5" />
        </svg>
      );
    case "pocket":
      return (
        <svg {...common}>
          <rect x="1.25" y="1.25" width="13.5" height="13.5" strokeWidth={1} />
          <rect x="4.25" y="4.25" width="7.5" height="7.5" strokeDasharray="3 1.5" />
          <rect x="7" y="7" width="2" height="2" />
        </svg>
      );
    case "drill":
      return (
        <svg {...common}>
          <circle cx="8" cy="8" r="5.5" strokeWidth={1} />
          <rect x="6.5" y="6.5" width="3" height="3" fill="currentColor" stroke="none" />
        </svg>
      );
    case "v_carve":
      // `0161` 19.1: a V-groove.
      return (
        <svg {...common}>
          <polyline points="2,3 8,13 14,3" />
        </svg>
      );
    case "face":
      // `bn46` 2: a 1 px square with the raster zigzag dashed inside.
      return (
        <svg {...common}>
          <rect x="1.25" y="1.25" width="13.5" height="13.5" strokeWidth={1} />
          <polyline points="4,4.5 12,4.5 12,8 4,8 4,11.5 12,11.5" strokeDasharray="3 1.5" />
        </svg>
      );
    case "bore":
      return (
        <svg {...common}>
          <circle cx="8" cy="8" r="6.25" strokeWidth={1} />
          <circle cx="8" cy="8" r="3.75" strokeDasharray="3 1.5" />
          <rect x="7" y="7" width="2" height="2" />
        </svg>
      );
    case "chamfer":
      return (
        <svg {...common}>
          <polyline points="1.5,5 7,5" strokeWidth={1} />
          <polyline points="12,10 12,14.5" strokeWidth={1} />
          <polyline points="7,5 12,10" />
        </svg>
      );
    case "dogbone":
      return (
        <svg {...common}>
          <rect x="2.75" y="4.75" width="10.5" height="6.5" strokeWidth={1} />
          <circle cx="2.75" cy="4.75" r="1.5" />
          <circle cx="13.25" cy="4.75" r="1.5" />
          <circle cx="13.25" cy="11.25" r="1.5" />
          <circle cx="2.75" cy="11.25" r="1.5" />
        </svg>
      );
    case "unknown":
      return <CircleHelp size={size} strokeWidth={1.5} absoluteStrokeWidth aria-hidden className="shrink-0" />;
  }
}

/**
 * The Test grid glyph of the Add test grid button (`specs/0028` `ux-notes.md` 2): nine outlined
 * squares, 3 x 3, ink, 16 px. Not the fixture Grid `#` of `0102`.
 */
export function TestGridGlyph({ size = 16 }: { size?: number }) {
  const squares = [0, 1, 2].flatMap((row) =>
    [0, 1, 2].map((column) => (
      <rect key={`${row}${column}`} x={0.75 + column * 5.5} y={0.75 + row * 5.5} width="3.5" height="3.5" />
    )),
  );
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={1.5} aria-hidden focusable={false} className="shrink-0">
      {squares}
    </svg>
  );
}

/** The Test cut tool's glyph (`specs/0159` UX 21.3): Cricut's test shape, a square with a triangle. */
export function TestCutGlyph({ size = 16 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={1.5} aria-hidden focusable={false} className="shrink-0">
      <path d="M2.5 2.5H13.5V13.5H2.5Z" />
      <path d="M8 4.9L11.5 10.96H4.5Z" />
    </svg>
  );
}

/**
 * The Tabs glyph (`specs/0139` `ux-notes.md` 4.1): a horizontal cut line in `--cut` with a 4 px gap
 * and an ink bar across the gap, the canvas tab look in small. `pressed` turns the red part to the
 * toggle's pressed foreground.
 */
export function TabsGlyph({ size = 16, pressed = false }: { size?: number; pressed?: boolean }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" strokeWidth={1.5} aria-hidden focusable={false} className="shrink-0">
      <g stroke={pressed ? "currentColor" : "var(--cut)"}>
        <line x1="2" y1="8" x2="6" y2="8" />
        <line x1="10" y1="8" x2="14" y2="8" />
      </g>
      <line x1="8" y1="5" x2="8" y2="11" stroke="currentColor" />
    </svg>
  );
}

/**
 * The lead glyphs of the Path options group (`specs/0139` `ux-notes.md` 4.1): an edge at y 6 from
 * x 2 to 14; Line adds a stub from (5, 13) up to the edge, Arc a quarter circle from (2, 13) to
 * (6, 6) meeting the edge tangentially. `mirrored` puts the lead at the right (lead-out).
 */
export function LeadGlyph({ kind, mirrored = false, size = 16 }: { kind: "none" | "line" | "arc"; mirrored?: boolean; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={1.5} aria-hidden focusable={false} className="shrink-0">
      <g transform={mirrored ? "matrix(-1 0 0 1 16 0)" : undefined}>
        <line x1="2" y1="6" x2="14" y2="6" />
        {kind === "line" ? <line x1="5" y1="13" x2="5" y2="6" /> : null}
        {kind === "arc" ? <path d="M2 13 A4 7 0 0 1 6 6" /> : null}
      </g>
    </svg>
  );
}

/**
 * The Burns glyphs (`specs/0166` `ux-notes.md` 2.2, Proposal B2), all on one S-curve from (2, 12)
 * to (14, 4): Path the curve as one line, Stroke the outline of a 4 px band along it, Both the band
 * outline with the centre line. Ink, not red: the strip is not a kind.
 */
export function BurnGlyph({ value, size = 16 }: { value: "path" | "stroke" | "both"; size?: number }) {
  const centre = "M2 12 C6 12 10 4 14 4";
  const band = "M2 14 C7 14 9 6 14 6 A2 2 0 0 0 14 2 C9 2 7 10 2 10 A2 2 0 0 0 2 14 Z";
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={1.5} aria-hidden focusable={false} className="shrink-0">
      {value !== "path" ? <path d={band} /> : null}
      {value !== "stroke" ? <path d={centre} /> : null}
    </svg>
  );
}

/** The 12 px thread swatch after an embroidery row's glyph (`0160` E5); `thread` is "#RRGGBB". */
export function ThreadChip({ thread }: { thread: string }) {
  return (
    <span
      aria-hidden
      data-thread-swatch
      className="size-3 shrink-0 rounded-sm border border-[color-mix(in_srgb,var(--toolbar-icon)_40%,transparent)]"
      style={{ background: thread }}
    />
  );
}
