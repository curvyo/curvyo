// The Set up tab's Calibrate step (`specs/3q0n-machine-setup-and-jog` slice 11, UX 15): the axis, the
// commanded length, the Mark's legs, the measured length and the correction. It draws the
// session's view and sends the presses back; no rule lives here. Stop is the Set up footer's
// button, not this step's, and no press here writes: the correction's own press does, once.
import { ArrowRight, ArrowUpToLine, Download, MoveRight, MoveUp, Pencil, RotateCcw, TriangleAlert } from "lucide-react";
import { useRef } from "react";

import { CorrectionStep } from "@/components/machinePane/CorrectionStep";
import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { AlertLine } from "@/components/ui/notice";
import { ToggleGroup } from "@/components/ui/toggle-group";
import type { Calibrate } from "@/hooks/useCalibrate";
import { isPositiveNumber } from "@/lib/fieldUnitRoom";

const MUTED = "text-xs text-[var(--panel-muted-fg)]";
const LABEL = "w-[4.5rem] shrink-0 text-sm text-[var(--toolbar-icon)]";

export function CalibrateStep({
  calibrate,
  onNext,
  onRead,
  onReturnFocus,
}: {
  calibrate: Calibrate;
  /** The Settings tab's Read, for a key that was never read. */
  onRead: () => void;
  /** Next: the step is done; there is no Skip (UX 15.8). */
  onNext: (pressedByKey: boolean) => void;
  onReturnFocus: () => void;
}) {
  const view = calibrate.view;
  const measured = useRef<HTMLDivElement>(null);
  if (view === null) return null;
  const busy = view.phase === "marking";
  const grey = (control: { enabled: boolean; cause: string | null }) => ({
    "aria-disabled": control.enabled ? undefined : (true as const),
    "aria-description": control.cause ?? undefined,
  });
  const number = (event: string) => (text: string) => {
    calibrate.send({ event, text });
    return isPositiveNumber(text) ? ("committed" as const) : ("invalid:e" as const);
  };
  const mark = (control: { enabled: boolean; busy: boolean }) => () => {
    if (control.enabled && !control.busy) calibrate.send({ event: "mark" });
  };
  const checkAgain = view.check_again;
  return (
    <div className="mt-1">
      <div className="mt-2 flex items-center gap-2">
        <span className={LABEL}>Axis</span>
        <ToggleGroup
          label="Axis"
          options={view.axes.map((a) => ({ value: a, label: a, tooltip: "", icon: null, text: a }))}
          value={view.axis}
          onChange={(v: string) => {
            if (!busy) calibrate.send({ event: "axis", axis: v });
          }}
          itemWidth={36}
          onReturnFocus={onReturnFocus}
        />
      </div>
      <div className="mt-2 flex items-center gap-2">
        <span className={LABEL}>Length</span>
        <EntryField
          key={`${view.axis}-commanded-${view.commanded.text}`}
          label="Commanded length"
          description={view.travel_line ?? undefined}
          shown={view.commanded.text}
          mixed={false}
          suffix="mm"
          width={152}
          messages={{ e: view.commanded.error ?? "A positive number" }}
          onReturnFocus={onReturnFocus}
          commitOnBlur
          inputMode="decimal"
          onSubmit={number("commanded")}
        />
      </div>
      {view.travel_line !== null ? <p className={`mt-1 ${MUTED}`}>{view.travel_line}</p> : null}
      {!view.mill ? (
        <div className="mt-2 flex items-center gap-2">
          <EntryField
            label="Mark power"
            shown={view.power.text}
            mixed={false}
            suffix="%"
            width={112}
            messages={{ e: "A power from above 0 to 100 %" }}
            onReturnFocus={onReturnFocus}
            commitOnBlur
            inputMode="decimal"
            onSubmit={number("power")}
          />
          <EntryField
            label="Mark speed"
            shown={view.speed.text}
            mixed={false}
            suffix="mm/min"
            width={152}
            messages={{ e: "A positive speed" }}
            onReturnFocus={onReturnFocus}
            commitOnBlur
            inputMode="decimal"
            onSubmit={number("speed")}
          />
        </div>
      ) : null}
      {view.lines.length > 0 ? (
        <div role="group" aria-label="Before the mark" className="mt-3">
          {view.lines.map((line) => (
            <div key={line.id} className="mt-1 flex items-start gap-2">
              <Checkbox
                checked={line.checked}
                aria-label={line.text}
                onClick={() => calibrate.send({ event: "confirm", line: line.id, on: !line.checked })}
              />
              <span className="text-sm text-[var(--toolbar-icon)]">{line.text}</span>
            </div>
          ))}
        </div>
      ) : null}
      {view.mill && view.legs.length > 0 ? (
        <ol aria-label="Mark legs" className="mt-3 flex flex-col gap-2">
          {view.legs.map((leg, i) => (
            <li key={`${leg.label}-${i}`} className="flex items-center gap-2">
              <span className="min-w-0 flex-1">
                <span className="block text-sm text-[var(--toolbar-icon)]">{leg.label}</span>
                <span className={`block ${MUTED}`}>{leg.detail}</span>
              </span>
              {i === 0 ? (
                <Button
                  icon={leg.glyph === "up" ? ArrowUpToLine : view.axis === "Y" ? MoveUp : MoveRight}
                  variant="primary"
                  busy={busy}
                  aria-label={leg.name}
                  {...grey(leg.control)}
                  onClick={mark(leg.control)}
                >
                  {checkAgain && leg.glyph === "move" ? "Check again" : leg.press}
                </Button>
              ) : null}
            </li>
          ))}
        </ol>
      ) : null}
      {!view.mill || view.legs.length === 0 ? (
        <div className="mt-3 flex items-center gap-2">
          <Button
            icon={checkAgain ? RotateCcw : Pencil}
            variant="primary"
            busy={busy}
            aria-label={checkAgain ? `Check again: ${view.mark_name.toLowerCase()}` : view.mark_name}
            {...grey(view.mark)}
            onClick={mark(view.mark)}
          >
            {checkAgain ? "Check again" : "Mark"}
          </Button>
        </div>
      ) : null}
      {!view.mark.enabled && view.mark.cause !== null && (view.legs.length === 0 || view.mark.cause.includes("outside the travel")) ? (
        <p className={`mt-1 flex items-center gap-1 ${MUTED}`}>
          <TriangleAlert size={12} aria-hidden />
          <span>{view.mark.cause}</span>
        </p>
      ) : null}
      <div ref={measured} className="mt-3 flex items-center gap-2">
        <span className={LABEL}>Measured</span>
        <EntryField
          key={`measured-${view.axis}-${view.measured.text}`}
          label="Measured length"
          description={view.measured_cause ?? undefined}
          shown={view.measured.text}
          mixed={false}
          suffix="mm"
          width={152}
          messages={{ e: view.measured.error ?? "A positive number" }}
          onReturnFocus={onReturnFocus}
          commitOnBlur
          inputMode="decimal"
          // Until the setting is read the field takes nothing and says why in the line below; a
          // valid number must not be refused as "A positive number".
          onSubmit={(text) => (view.measured_cause !== null ? "unchanged" : number("measured")(text))}
        />
      </div>
      {view.measured_cause !== null ? (
        <div className="mt-1 flex items-center gap-2">
          <p className={MUTED}>{view.measured_cause}</p>
          <Button icon={Download} onClick={onRead}>
            Read
          </Button>
        </div>
      ) : null}
      <CorrectionStep
        result={view.result}
        again={view.again}
        onAgain={(text) => calibrate.send({ event: "again", text })}
        onPress={() => calibrate.send({ event: "write" })}
        onReturnFocus={onReturnFocus}
      />
      {view.failure !== null ? (
        <div className="mt-2">
          <AlertLine>{view.failure}</AlertLine>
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
