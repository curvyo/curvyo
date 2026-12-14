// The Jog tab's Probe section (`specs/3q0n-machine-setup-and-jog` slice 16, UX notes section 18):
// the cycle, its options, the legs as they read before the press, the press of the current leg, the
// contacts, the failure block and the proposal with Apply. The rules are Rust's; this draws what the
// session says. Nothing pops open, nothing says "done", and Stop is the footer's.
import { ChevronDown, ChevronRight, CircleAlert, Play, RotateCcw } from "lucide-react";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { SECTION_HEADING } from "@/components/ui/looks";
import { NumberField } from "@/components/ui/number-field";
import { ToggleGroup, type ToggleOption } from "@/components/ui/toggle-group";
import { SMALL } from "@/components/workbench/machineStyles";
import type { Probe } from "@/hooks/useProbe";
import {
  CORNER_NAMES,
  type CornerName,
  type CycleName,
  type Toward,
  checklist,
  differenceText,
  mmText,
  pressLabel,
} from "@/lib/probeView";

const text = (value: string, label: string): ToggleOption<string> => ({ value, label, tooltip: "", icon: null, text: label, width: 64 });

const CYCLES: ToggleOption<CycleName>[] = [
  { value: "edge", label: "Edge", tooltip: "", icon: null, text: "Edge", width: 64 },
  { value: "corner", label: "Corner", tooltip: "", icon: null, text: "Corner", width: 64 },
  { value: "centre", label: "Centre", tooltip: "", icon: null, text: "Centre", width: 64 },
  { value: "z", label: "Z", tooltip: "", icon: null, text: "Z", width: 64 },
];
const TOWARD: ToggleOption<Toward>[] = (["x+", "x-", "y+", "y-"] as const).map((v) => ({
  value: v,
  label: `Toward ${v[0].toUpperCase()}${v[1] === "+" ? "+" : "−"}`,
  tooltip: "",
  icon: null,
  text: `${v[0].toUpperCase()}${v[1] === "+" ? "+" : "−"}`,
  width: 44,
}));
const CORNERS: ToggleOption<CornerName>[] = (Object.keys(CORNER_NAMES) as CornerName[]).map((v) => ({
  value: v,
  label: CORNER_NAMES[v],
  tooltip: "",
  icon: null,
  text: v.toUpperCase(),
  width: 44,
}));

interface Props {
  probe: Probe;
  /** Heading facts: the controller's probe pin from the last report, `null` when it has none. */
  pin: boolean | null;
  onReturnFocus: () => void;
}

export function ProbeSection({ probe, pin, onReturnFocus }: Props) {
  const { options: o, view } = probe;
  const [limits, setLimits] = useState(false);
  const set = (patch: Partial<typeof o>) => probe.setOptions({ ...o, ...patch });
  const rows = view !== null ? view.legs : probe.plan;
  const label = pressLabel(view, o);
  const failure = view?.failure ?? null;
  const offer = view?.offer ?? null;
  return (
    <section aria-labelledby="jog-probe-heading" className="mt-2 flex flex-col gap-2 p-1.5">
      <div className="flex h-8 items-center gap-1">
        <h3 id="jog-probe-heading" className={SECTION_HEADING}>
          Probe
        </h3>
        {pin !== null ? (
          <span className="ml-2 text-xs text-[var(--panel-muted-fg)]">{pin ? "Controller: probe closed" : "Controller: probe open"}</span>
        ) : null}
      </div>
      <ToggleGroup
        label="Cycle"
        options={CYCLES}
        value={o.cycle}
        onChange={(cycle) => set({ cycle })}
        disabled={probe.running}
        itemWidth={64}
        onReturnFocus={onReturnFocus}
      />
      <div className="flex flex-wrap items-center gap-2">
        {o.cycle === "edge" ? (
          <ToggleGroup label="Toward" options={TOWARD} value={o.toward} onChange={(toward) => set({ toward })} itemWidth={44} onReturnFocus={onReturnFocus} />
        ) : null}
        {o.cycle === "corner" ? (
          <ToggleGroup label="Corner" options={CORNERS} value={o.corner} onChange={(corner) => set({ corner })} itemWidth={44} onReturnFocus={onReturnFocus} />
        ) : null}
        {o.cycle === "centre" ? (
          <>
            <ToggleGroup
              label="Shape"
              options={[text("hole", "Hole"), text("boss", "Boss")]}
              value={o.inside ? "hole" : "boss"}
              onChange={(v) => set({ inside: v === "hole" })}
              itemWidth={64}
              onReturnFocus={onReturnFocus}
            />
            <NumberField
              label="Approx. Ø"
              labelPx={72}
              width={112}
              unit="mm"
              aria-label="Approximate diameter"
              value={o.diameter}
              onChange={(e) => set({ diameter: e.target.value })}
            />
          </>
        ) : null}
        {o.cycle === "z" ? (
          <>
            <ToggleGroup
              label="Touch on"
              options={[text("plate", "Plate"), text("stock", "Stock top")]}
              value={o.plate ? "plate" : "stock"}
              onChange={(v) => set({ plate: v === "plate" })}
              itemWidth={72}
              onReturnFocus={onReturnFocus}
            />
            {o.plate ? <span className="text-xs text-[var(--panel-muted-fg)]">{`Plate ${probe.defaults.plate.toFixed(3)} mm`}</span> : null}
          </>
        ) : (
          <NumberField
            label={"Tip Ø"}
            labelPx={48}
            width={112}
            unit="mm"
            aria-label="Tip diameter"
            value={o.tip}
            onChange={(e) => set({ tip: e.target.value })}
          />
        )}
      </div>
      <div className="flex items-center gap-1">
        <button
          type="button"
          aria-expanded={limits}
          className="flex h-7 items-center gap-1 text-xs text-[var(--toolbar-icon)]"
          onClick={() => setLimits(!limits)}
        >
          {limits ? <ChevronDown {...SMALL} /> : <ChevronRight {...SMALL} />}
          Limits
        </button>
        <span className="text-xs text-[var(--panel-muted-fg)]">{`${o.maxTravel === "" ? "at most 20" : `at most ${o.maxTravel}`} mm · ±${o.tolerance === "" ? "0.050" : o.tolerance} mm · ${probe.defaults.feed.toFixed(0)} mm/min`}</span>
      </div>
      {limits ? (
        <div className="flex flex-wrap gap-2">
          <NumberField label="Max travel" labelPx={72} width={140} unit="mm" aria-label="Max travel" value={o.maxTravel} onChange={(e) => set({ maxTravel: e.target.value })} />
          <NumberField label={"±"} labelPx={20} width={100} unit="mm" aria-label="Tolerance" value={o.tolerance} onChange={(e) => set({ tolerance: e.target.value })} />
          <span className="self-center text-xs text-[var(--panel-muted-fg)]">{`Feed ${probe.defaults.feed.toFixed(0)} mm/min, slow ${(probe.defaults.feed * 0.2).toFixed(0)} mm/min`}</span>
        </div>
      ) : null}
      <div className="flex flex-col gap-1">
        {checklist(o, probe.fixturesUnchecked).map((line, i) => (
          <label key={line} className="flex items-center gap-2 text-xs">
            {i < probe.checks.length ? (
              <Checkbox checked={probe.checks[i] ?? false} aria-label={line} onClick={() => probe.setCheck(i, !(probe.checks[i] ?? false))} />
            ) : null}
            {line}
          </label>
        ))}
      </div>
      <ol aria-label="Probe legs" className="flex flex-col gap-1">
        {rows.map((leg, i) => (
          <li key={`${leg.label}-${i}`} aria-current={leg.state === "current" ? "step" : undefined} className="flex flex-col text-xs">
            <span className={leg.state === "failed" ? "text-[var(--destructive)]" : ""}>{`${i + 1}. ${leg.label}`}</span>
            {leg.detail !== "" ? <span className="text-[var(--panel-muted-fg)]">{leg.detail}</span> : null}
          </li>
        ))}
      </ol>
      <div className="flex gap-2">
        <Button
          size="bar"
          icon={failure !== null ? RotateCcw : Play}
          busy={probe.running}
          aria-disabled={probe.cause === null ? undefined : true}
          aria-description={probe.cause ?? undefined}
          tooltip={probe.cause ?? label}
          onClick={() => {
            if (probe.cause === null) probe.press();
          }}
        >
          {label}
        </Button>
      </div>
      {view !== null && view.contacts.length > 0 ? (
        <ul className="flex flex-col gap-0.5 text-xs tabular-nums text-[var(--toolbar-icon)]">
          {view.contacts.map((c, i) => (
            <li key={i}>{`${c.axis} contact ${c.first === null ? "" : `${mmText(c.first)}, again `}${mmText(c.second)}`}</li>
          ))}
        </ul>
      ) : null}
      {failure !== null ? (
        <div role="alert" className="flex items-start gap-1 text-xs [overflow-wrap:anywhere]">
          <CircleAlert {...SMALL} className="mt-0.5 shrink-0 text-[var(--destructive)]" />
          <div className="flex flex-col">
            <span className="text-[var(--destructive)]">{failure.line1}</span>
            {failure.line2 !== "" ? <span className="text-[var(--panel-muted-fg)]">{failure.line2}</span> : null}
            <span className="text-[var(--toolbar-icon)]">{failure.line3}</span>
          </div>
        </div>
      ) : null}
      {probe.refusal !== null && failure === null ? <p role="alert" className="text-xs text-[var(--destructive)]">{probe.refusal}</p> : null}
      {offer !== null ? (
        <div className="flex flex-col gap-1">
          {offer.zeros.map((z) => {
            const p = probe.proposal(z.axis);
            const shown = p.proposal;
            return (
              <div key={z.axis} className="flex items-center gap-2 text-xs tabular-nums">
                <span>
                  {shown === undefined
                    ? `Work zero ${z.axis}`
                    : `Work zero ${z.axis} · Was ${mmText(shown.old)} · New ${mmText(shown.new)} · ${differenceText(shown.difference ?? 0)}`}
                </span>
                <span className="text-[var(--panel-muted-fg)]">{`From the probe, repeatability ±${offer.repeatability.toFixed(3)} mm`}</span>
                <Button
                  size="bar"
                  icon={Play}
                  aria-label={`Apply work zero ${z.axis}`}
                  aria-disabled={shown === undefined || shown.same === true ? true : undefined}
                  onClick={() => probe.apply(z.axis)}
                >
                  Apply
                </Button>
              </div>
            );
          })}
          {offer.diameter !== null ? <span className="text-xs tabular-nums">{`Ø ${offer.diameter.toFixed(3)} mm`}</span> : null}
        </div>
      ) : null}
    </section>
  );
}
