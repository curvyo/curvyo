import { useEffect, useRef, useState, useSyncExternalStore } from "react";

import type { WasmSession } from "@/lib/editorSession";
import { decodeMarksOnCanvas, type MarksOnCanvas } from "@/lib/outputView";
import { markDrag } from "@/lib/referenceMarkDrag";
import { watchSession } from "@/lib/sessionWatch";

/** The ink of a burn that is no cut, as the Operations view draws it (`OP_INK`). */
const INK = "#3A3A3F";

/**
 * The laser job's two reference crosses on the canvas (`specs/x0k2-continue-job` criterion 36, ux-notes 18.3):
 * drawn as the job burns them, in the look of the operation whose numbers they use, with their number, at least
 * 12 px across; the one under the pointer or held shows in the accent. A held cross follows the pointer, kept
 * where the drop would put it. View only: `aria-hidden`, no pointer events (the canvas route takes the press).
 */
export function ReferenceMarks({ getSession }: { getSession: () => WasmSession | null }) {
  const [drawn, setDrawn] = useState<MarksOnCanvas | null>(null);
  const view = useSyncExternalStore(markDrag.subscribe, markDrag.view);
  const latest = useRef(view);
  const read = useRef<() => void>(() => {});
  useEffect(() => {
    latest.current = view;
    read.current();
  });
  useEffect(() => {
    let previous = "";
    const refresh = (session: WasmSession | null) => {
      const held = latest.current.held;
      const text = session?.reference_marks_canvas_json(held?.index ?? -1, held?.at[0] ?? 0, held?.at[1] ?? 0) ?? "null";
      if (text === previous) return;
      previous = text;
      setDrawn(decodeMarksOnCanvas(text));
    };
    read.current = () => refresh(getSession());
    return watchSession(getSession, refresh);
  }, [getSession]);
  if (drawn === null) return null;
  const colour = drawn.cut ? "var(--cut)" : INK;
  return (
    <svg aria-hidden data-reference-marks className="pointer-events-none absolute inset-0 size-full overflow-visible">
      {drawn.marks.map(([x, y], index) => {
        const stroke = view.hot === index ? "var(--editor-accent)" : colour;
        return (
          <g key={index} data-reference-mark={index + 1} data-hot={view.hot === index ? "" : undefined}>
            {drawn.disc === null ? (
              <path
                d={`M${x - drawn.half} ${y}H${x + drawn.half}M${x} ${y - drawn.half}V${y + drawn.half}`}
                stroke={stroke}
                strokeWidth={1.5}
                fill="none"
              />
            ) : (
              // A mill's spot: a filled disc the width of the cut, at least 8 px across, with a 1 px ring.
              <circle cx={x} cy={y} r={drawn.disc} stroke={stroke} strokeWidth={1} fill={stroke} />
            )}
            <text x={x + drawn.half + 3} y={y - drawn.half - 3} fontSize={11} fill={stroke}>
              {index + 1}
            </text>
          </g>
        );
      })}
    </svg>
  );
}
