// The Set up tab's Power step (`specs/3q0n-machine-setup-and-jog` slice 12, UX 16): the checklist,
// the duration, the ten steps with their readings, the one Fire press, the curve and the scale
// proposal. It draws the session's view and sends the presses back; no rule lives here. Stop is
// the Set up footer's button. Nothing here pops open, hints or announces a success.
import { ArrowRight, RotateCcw, TriangleAlert, Zap } from "lucide-react";

import { CorrectionStep } from "@/components/machinePane/CorrectionStep";
import { PowerCurveChart } from "@/components/machinePane/PowerCurveChart";
import { RampBlock } from "@/components/machinePane/RampBlock";
import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { AlertLine } from "@/components/ui/notice";
import type { Power } from "@/hooks/usePower";
import { WATTS } from "@/lib/correctionView";

const MUTED = "text-xs text-[var(--panel-muted-fg)]";

export function PowerStep({
  power,
  onNext,
  onReturnFocus,
}: {
  power: Power;
  /** Next: the step is done; there is no I don't know (nothing to guess, UX 16.9). */
  onNext: (pressedByKey: boolean) => void;
  onReturnFocus: () => void;
}) {
  const view = power.view;
  if (view === null) return null;
  const fire = view.fire;
  return (
    <div className="mt-1">
      <RampBlock power={power} />
      {view.supported ? (
        <>
          <p className="mt-2 text-xs font-semibold text-[var(--toolbar-icon)]">Power curve</p>
          <div role="group" aria-label="Before the first step" className="mt-1">
            {view.checks.map((check, index) => (
              <div key={check.text} className="mt-1 flex items-start gap-2">
                <Checkbox
                  checked={check.on}
                  aria-label={check.text}
                  onClick={() => power.send({ event: "check", index, on: !check.on })}
                />
                <span className="text-sm text-[var(--toolbar-icon)]">{check.text}</span>
              </div>
            ))}
          </div>
          <div className="mt-2 flex items-center gap-2">
            <EntryField
              key={`duration-${view.duration.text}`}
              label="Duration"
              shown={view.duration.text}
              mixed={false}
              suffix="s"
              width={88}
              messages={{ e: view.duration.error ?? "At most 3 s" }}
              onReturnFocus={onReturnFocus}
              commitOnBlur
              inputMode="decimal"
              onSubmit={(text) => {
                power.send({ event: "duration", text });
                // The verdict of the text just sent, not of the view drawn before it.
                return power.fresh()?.duration.error === null ? "committed" : "invalid:e";
              }}
            />
          </div>
        </>
      ) : null}
      <table aria-label="Power steps" className="mt-2 w-full">
        <tbody>
          {view.steps.map((row) => (
            <tr
              key={row.n}
              aria-current={row.current ? "step" : undefined}
              className={`h-8 ${row.current ? "bg-[var(--value-fill)] shadow-[inset_2px_0_0_var(--editor-accent)]" : ""}`}
            >
              <td className="w-8 pl-2 text-[11px] text-[var(--panel-muted-fg)]">
                {row.n}
                {row.fired ? <span className="sr-only"> fired</span> : null}
              </td>
              <td className="text-xs tabular-nums text-[var(--toolbar-icon)]">
                {view.firing && row.current ? `Firing ${view.duration.text} s` : `S ${row.s} · ${row.percent} %`}
              </td>
              <td>
                <EntryField
                  key={`reading-${row.n}-${row.reading}`}
                  label={`Reading at ${row.percent} %, watts`}
                  shown={row.reading}
                  mixed={false}
                  suffix="W"
                  width={88}
                  messages={{ e: row.error ?? "A number, 0 or more" }}
                  onReturnFocus={onReturnFocus}
                  commitOnBlur
                  inputMode="decimal"
                  onSubmit={(text) => {
                    power.send({ event: "reading", step: row.n - 1, text });
                    power.send({ event: "commit" });
                    return /^\s*([0-9]+([.,][0-9]*)?)?\s*$/.test(text) ? "committed" : "invalid:e";
                  }}
                />
              </td>
              <td className="w-24 pr-1 text-right">
                {view.supported && row.current ? (
                  <Button
                    size="bar"
                    variant="primary"
                    icon={view.check_again && row.n === view.steps.length ? RotateCcw : Zap}
                    busy={view.firing}
                    aria-label={view.check_again && row.n === view.steps.length ? `Check again: ${(fire.label ?? "Fire").toLowerCase()}` : (fire.label ?? "Fire")}
                    aria-disabled={fire.enabled ? undefined : true}
                    aria-description={fire.cause ?? undefined}
                    onClick={() => {
                      if (fire.enabled && !view.firing) power.send({ event: "fire" });
                    }}
                  >
                    {view.check_again && row.n === view.steps.length ? "Check again" : "Fire"}
                  </Button>
                ) : null}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {view.supported && !fire.enabled && fire.cause !== null && !view.unconfirmed ? <p className={`mt-1 ${MUTED}`}>{fire.cause}</p> : null}
      {view.supported && view.started ? (
        <div className="mt-1">
          <Button icon={RotateCcw} onClick={() => power.send({ event: "start_over" })}>
            Start over
          </Button>
        </div>
      ) : null}
      {view.unconfirmed ? (
        <p className="mt-1 flex items-center gap-1 text-xs text-[var(--destructive)]">
          <TriangleAlert size={12} aria-hidden />
          <span>Laser state not confirmed</span>
        </p>
      ) : null}
      <PowerCurveChart view={view} />
      {view.linearity !== null ? <p className="mt-1 text-xs text-[var(--toolbar-icon)]">{view.linearity.text}</p> : null}
      <CorrectionStep
        result={view.result}
        again={view.again}
        pressLabel="Use"
        unit={WATTS}
        onAgain={(text) => power.send({ event: "again", text })}
        onPress={() => power.send({ event: "use_scale" })}
        onReturnFocus={onReturnFocus}
      />
      {view.words !== null ? (
        <div className="mt-2">
          <AlertLine>{view.words}</AlertLine>
        </div>
      ) : null}
      <div className="mt-3 flex items-center gap-2">
        <Button icon={ArrowRight} onClick={(event) => onNext(event.detail === 0)}>
          Next
        </Button>
      </div>
    </div>
  );
}
