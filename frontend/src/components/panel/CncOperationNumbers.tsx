import { TriangleAlert } from "lucide-react";

import { SMALL_GLYPH } from "@/components/ui/looks";

const MUTED = "text-[11px] text-[var(--panel-muted-fg)]";

/** The Reason lines under a number (`specs/hhhm-cnc-materials` `ux-notes.md` 8.5): a warning glyph and
 * the words, wrapping to two lines, never truncated. They are the number's description. */
export function CncReasonLines({ lines }: { lines: unknown }) {
  const texts = Array.isArray(lines) ? lines.filter((l): l is string => typeof l === "string") : [];
  if (texts.length === 0) return null;
  return (
    <div className="flex flex-col gap-0.5">
      {texts.map((text) => (
        <span key={text} className={`${MUTED} flex items-start gap-1`}>
          <TriangleAlert {...SMALL_GLYPH} aria-hidden className="mt-0.5 shrink-0" />
          <span className="whitespace-normal">{text}</span>
        </span>
      ))}
    </div>
  );
}

/** The result lines of a calculated operation (UX 8.1): the cutting speed and feed per tooth it really
 * cuts at and the window it used; no glyph, they are results. Absent when nothing is calculated. */
export function CncResultLines({ values }: { values: Record<string, unknown> }) {
  const lines = [values.cuts, values.window].filter((l): l is string => typeof l === "string");
  if (lines.length === 0) return null;
  return (
    <div className="flex flex-col">
      {lines.map((line) => (
        <span key={line} className={`${MUTED} truncate tabular-nums`} title={line}>
          {line}
        </span>
      ))}
    </div>
  );
}

/** The read-only Step-down box of an operation row (UX 8.4): the number in the derived colour inside
 * a field border, not a Tab stop, with its Source line under it. None on a Drill. */
export function CncStepDown({ values, drill }: { values: Record<string, unknown>; drill: boolean }) {
  if (drill || typeof values.stepDown_mm !== "number") return null;
  const line = typeof values.stepDownLine === "string" ? values.stepDownLine : "";
  const value = String(values.stepDown_mm);
  return (
    <div className="flex flex-col" role="group" aria-label={`Step-down ${value} mm, ${line}`}>
      <div aria-hidden className="flex h-7 w-[228px] items-center justify-between rounded-[5px] border border-[var(--field-border)] px-2 text-sm tabular-nums text-[var(--field-derived-fg)]">
        <span className="text-[var(--panel-muted-fg)]">Step-down</span>
        <span>{value} mm</span>
      </div>
      <span className={`${MUTED} flex h-4 w-full items-center truncate tabular-nums`} title={line}>
        {line}
      </span>
    </div>
  );
}
