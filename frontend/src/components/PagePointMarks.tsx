import { useEffect, useState } from "react";

import type { WasmSession } from "@/lib/editorSession";
import { decodePointMarks, type PointMark } from "@/lib/outputView";
import { watchSession } from "@/lib/sessionWatch";

/**
 * The crosses of the points whose eye is on (`specs/0140-laser-positioning` criterion 13, UX notes
 * LP17): the look of the user origin's cross with the point's name 4 px right of it. View only:
 * `aria-hidden`, no pointer events; read once per frame, like `UserOriginMarks`.
 */
export function PagePointMarks({ getSession }: { getSession: () => WasmSession | null }) {
  const [marks, setMarks] = useState<PointMark[]>([]);
  useEffect(() => {
    let previous = "";
    return watchSession(getSession, (session) => {
      const text = session?.page_point_marks_json() ?? "[]";
      if (text !== previous) {
        previous = text;
        setMarks(decodePointMarks(text));
      }
    });
  }, [getSession]);
  if (marks.length === 0) return null;
  return (
    <svg aria-hidden data-page-point-marks className="pointer-events-none absolute inset-0 size-full overflow-visible">
      {marks.map((mark, index) => (
        <Cross key={index} mark={mark} />
      ))}
    </svg>
  );
}

function Cross({ mark }: { mark: PointMark }) {
  const [x, y] = mark.at;
  const arms = `M${x - 8} ${y}h6M${x + 2} ${y}h6M${x} ${y - 8}v6M${x} ${y + 2}v6`;
  return (
    <g data-page-point-cross>
      <path d={arms} stroke="var(--selection-casing)" strokeWidth={4} strokeLinecap="square" fill="none" />
      <rect x={x - 3} y={y - 3} width={6} height={6} fill="var(--selection-casing)" />
      <path d={arms} stroke="var(--toolbar-icon)" strokeWidth={2} fill="none" />
      <rect x={x - 2} y={y - 2} width={4} height={4} fill="var(--toolbar-icon)" />
      <text
        x={x + 12}
        y={y}
        dominantBaseline="central"
        fontSize={11}
        fill="var(--toolbar-icon)"
        stroke="var(--selection-casing)"
        strokeWidth={3}
        paintOrder="stroke"
      >
        {mark.name}
      </text>
    </g>
  );
}
