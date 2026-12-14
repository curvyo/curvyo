// The power curve of the Power step (`specs/3q0n-machine-setup-and-jog` UX 16.7): an SVG of the typed
// readings, a gap breaks the line, the straight line through the first and the last reading is
// dashed and the largest deviation is ringed. The table is its text equivalent, so it is not focusable.
import { curveGeometry, curveName, type PowerView } from "@/lib/powerView";

const W = 320;
const H = 160;
const PAD = 12;

export function PowerCurveChart({ view }: { view: PowerView }) {
  if (view.steps.filter((s) => s.watts !== null).length < 2) return null;
  const geometry = curveGeometry(view.steps, view.linearity?.at ?? null, W, H, PAD);
  return (
    <svg role="img" aria-label={curveName(view)} viewBox={`0 0 ${W} ${H}`} className="mt-2 h-40 w-full">
      <line x1={PAD} y1={H - PAD} x2={W - PAD} y2={H - PAD} stroke="var(--panel-muted-fg)" strokeWidth={1} />
      <line x1={PAD} y1={PAD} x2={PAD} y2={H - PAD} stroke="var(--panel-muted-fg)" strokeWidth={1} />
      <text x={W - PAD} y={H - 2} textAnchor="end" fontSize={11} fill="var(--panel-muted-fg)">
        S %
      </text>
      <text x={PAD + 2} y={PAD} fontSize={11} fill="var(--panel-muted-fg)">
        {geometry.top} W
      </text>
      {geometry.line !== null ? (
        <line
          x1={geometry.line[0]}
          y1={geometry.line[1]}
          x2={geometry.line[2]}
          y2={geometry.line[3]}
          stroke="var(--panel-muted-fg)"
          strokeWidth={1}
          strokeDasharray="4 3"
        />
      ) : null}
      {geometry.segments.map((segment, i) => (
        <g key={`${segment[0]?.x ?? 0}-${i}`}>
          {segment.length > 1 ? (
            <polyline points={segment.map((p) => `${p.x},${p.y}`).join(" ")} fill="none" stroke="var(--toolbar-icon)" strokeWidth={1.5} />
          ) : null}
          {segment.map((p) => (
            <g key={`${p.x}-${p.y}`}>
              <circle cx={p.x} cy={p.y} r={3} fill="var(--toolbar-icon)" />
              {p.ringed ? <circle cx={p.x} cy={p.y} r={6} fill="none" stroke="var(--editor-accent)" strokeWidth={2} /> : null}
            </g>
          ))}
        </g>
      ))}
    </svg>
  );
}
