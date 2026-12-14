// The Tool change pane's top view (`specs/3q0n` slice 9, `ux-notes.md` 13.4): the work area, the
// stock, the fixtures' keep-outs, the pockets, the sensor, the route as numbered legs with
// arrows and the head. An `<svg role="img">`: not focusable, no control; the step list is its
// text equivalent. Machine mm, Y up, drawn Y down.
import { type StepState, type ToolChangeView } from "@/lib/toolChangePane";

interface Props {
  view: ToolChangeView;
  /** The state of each step, by the step's leg. */
  legState: (number: number) => StepState | "current";
  /** The head at the reported position, `null` without a live one. */
  head: [number, number] | null;
}

const ACCENT = "var(--editor-accent)";
const INK = "var(--toolbar-icon)";
const MUTED = "var(--panel-muted-fg)";

export function ToolChangePlan({ view, legState, head }: Props) {
  const { min, max } = view.area;
  const w = max[0] - min[0];
  const h = max[1] - min[1];
  const k = Math.max(w, h) / 360;
  const y = (v: number) => max[1] - v;
  const x = (v: number) => v - min[0];
  const text = (size: number) => ({ fontSize: size * k, paintOrder: "stroke", stroke: "var(--selection-casing, #fff)", strokeWidth: 2 * k });
  const [sx, sy] = view.sensor;
  const label = `Top view, work area ${Math.round(w)} by ${Math.round(h)} millimetres, ${view.pockets.length} pockets, sensor at X ${sx} Y ${sy}, ${view.legs.length} legs`;
  return (
    <figure className="m-0 flex flex-col gap-1">
      <svg role="img" aria-label={label} viewBox={`${-12 * k} ${-12 * k} ${w + 24 * k} ${h + 24 * k}`} className="max-h-full w-full">
        <defs>
          <marker id="tc-arrow" viewBox="0 0 8 8" refX="7" refY="4" markerWidth={6} markerHeight={6} orient="auto-start-reverse">
            <path d="M0 0L8 4L0 8z" fill="context-stroke" />
          </marker>
        </defs>
        <rect x={0} y={0} width={w} height={h} fill="white" stroke={INK} strokeWidth={1} vectorEffect="non-scaling-stroke" />
        {view.stock ? (
          <rect
            data-stock
            x={x(view.stock.min[0])}
            y={y(view.stock.max[1])}
            width={view.stock.max[0] - view.stock.min[0]}
            height={view.stock.max[1] - view.stock.min[1]}
            fill="color-mix(in srgb, var(--toolbar-icon) 10%, white)"
            stroke={MUTED}
            vectorEffect="non-scaling-stroke"
          />
        ) : null}
        {view.fixtures.map((f) => (
          <g key={f.name} data-fixture={f.name}>
            <polygon
              points={f.outline.map(([px, py]) => `${x(px)},${y(py)}`).join(" ")}
              fill="none"
              stroke={MUTED}
              strokeDasharray="3 2"
              vectorEffect="non-scaling-stroke"
            />
            {f.label && f.outline.length > 0 ? (
              // `specs/3q0n` UX 17.2: "Clamp 1 · 20", " default" after a default.
              <text data-fixture-label x={x(f.outline[0][0])} y={y(f.outline[0][1]) - 3 * k} fill={MUTED} style={text(11)}>
                {f.label}
              </text>
            ) : null}
          </g>
        ))}
        {view.legs.map((leg) => {
          if (!leg.from) return null;
          const flagged = leg.flags.length > 0;
          const state = legState(leg.number);
          return (
            <line
              key={leg.number}
              data-leg={leg.number}
              x1={x(leg.from[0])}
              y1={y(leg.from[1])}
              x2={x(leg.to[0])}
              y2={y(leg.to[1])}
              stroke={flagged ? "var(--destructive)" : leg.controller ? INK : ACCENT}
              strokeWidth={state === "current" ? 2.5 : 1.5}
              strokeDasharray={flagged ? "2 2" : leg.controller ? "4 3" : undefined}
              opacity={state === "done" ? 0.5 : 1}
              markerEnd="url(#tc-arrow)"
              vectorEffect="non-scaling-stroke"
            />
          );
        })}
        {view.pockets.map((p) => (
          <g key={p.number} data-pocket={p.number}>
            <circle cx={x(p.at[0])} cy={y(p.at[1])} r={10 * k} fill="white" stroke={p.ringed ? ACCENT : INK} strokeWidth={p.ringed ? 2 : 1} vectorEffect="non-scaling-stroke" />
            <text x={x(p.at[0])} y={y(p.at[1])} textAnchor="middle" dominantBaseline="central" fill={INK} style={text(11)}>
              {p.number}
            </text>
          </g>
        ))}
        <g data-sensor>
          <circle cx={x(sx)} cy={y(sy)} r={8 * k} fill="none" stroke={INK} vectorEffect="non-scaling-stroke" />
          <circle cx={x(sx)} cy={y(sy)} r={2 * k} fill={INK} />
          <text x={x(sx) + 11 * k} y={y(sy)} dominantBaseline="central" fill={INK} style={text(11)}>
            {`Sensor X ${sx} Y ${sy}`}
          </text>
        </g>
        {view.legs.map((leg) => {
          const state = legState(leg.number);
          const mid: [number, number] = leg.from ? [(leg.from[0] + leg.to[0]) / 2, (leg.from[1] + leg.to[1]) / 2] : leg.to;
          return (
            <g key={`n${leg.number}`} data-leg-number={leg.number} opacity={state === "done" ? 0.5 : 1}>
              <circle cx={x(mid[0])} cy={y(mid[1])} r={8 * k} fill={state === "current" ? ACCENT : "white"} stroke={leg.flags.length > 0 ? "var(--destructive)" : leg.controller ? INK : ACCENT} vectorEffect="non-scaling-stroke" />
              <text x={x(mid[0])} y={y(mid[1])} textAnchor="middle" dominantBaseline="central" fill={state === "current" ? "white" : INK} style={{ fontSize: 11 * k }}>
                {leg.number}
              </text>
            </g>
          );
        })}
        {head ? <circle data-head cx={x(head[0])} cy={y(head[1])} r={6 * k} fill="none" stroke={ACCENT} strokeWidth={2} vectorEffect="non-scaling-stroke" /> : null}
      </svg>
      <figcaption className="flex flex-wrap gap-x-3 text-[11px] text-[var(--panel-muted-fg)]">
        <span>
          <svg aria-hidden width={20} height={6} className="mr-1 inline">
            <line x1={0} y1={3} x2={20} y2={3} stroke={ACCENT} strokeWidth={1.5} />
          </svg>
          Curvyo writes
        </span>
        <span>
          <svg aria-hidden width={20} height={6} className="mr-1 inline">
            <line x1={0} y1={3} x2={20} y2={3} stroke={INK} strokeWidth={1.5} strokeDasharray="4 3" />
          </svg>
          Controller does this (as configured)
        </span>
        <span>
          <svg aria-hidden width={20} height={8} className="mr-1 inline">
            <rect x={1} y={1} width={18} height={6} fill="none" stroke={MUTED} strokeDasharray="3 2" />
          </svg>
          Keep-out
        </span>
      </figcaption>
    </figure>
  );
}
