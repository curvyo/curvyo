import { ArrowDownToLine, Check, LoaderCircle, MapPin, PackagePlus, RotateCcw, TriangleAlert } from "lucide-react";
import { type MouseEvent, useEffect, useRef } from "react";

import { Button } from "@/components/ui/button";
import { GLYPH } from "@/components/ui/looks";
import { type ToolStep, rowButtonText } from "@/lib/continueTool";
import { type WorkpieceStep, headOnIndex, mapText, workpieceDescription } from "@/lib/continueWorkpiece";
import { guardOpen } from "@/lib/continueJob";
import { CONFIRM_GUARD_MS } from "@/lib/jobList";

const TEXT = "text-xs text-[var(--toolbar-icon)]";
const MUTED = "text-xs text-[var(--panel-muted-fg)]";
const OPEN = <span aria-hidden className="size-2 rounded-full bg-[var(--editor-accent)]" />;

/** A press goes out only once the control has been in the bar for `CONFIRM_GUARD_MS`, so a double press
 * never answers two steps (ux-notes 2). `key` names the control: a new one starts the guard again. */
export function useGuard(key: string): (event: MouseEvent) => boolean {
  const appeared = useRef<number | null>(null);
  useEffect(() => {
    appeared.current = performance.now();
  }, [key]);
  return (event) => guardOpen(appeared.current, event.timeStamp, CONFIRM_GUARD_MS);
}

/** Moves the focus to the control that took a pressed button's place (ux-notes 10). */
export function focusIn(box: HTMLElement | null, selector: string) {
  requestAnimationFrame(() => box?.querySelector<HTMLElement>(selector)?.focus());
}

function Lead({ tone }: { tone: "open" | "done" | "working" | "failed" }) {
  if (tone === "done") return <Check {...GLYPH} aria-hidden className="text-[var(--toolbar-icon)]" />;
  if (tone === "working") return <LoaderCircle {...GLYPH} aria-hidden className="text-[var(--toolbar-icon)] motion-safe:animate-spin" />;
  if (tone === "failed") return <TriangleAlert {...GLYPH} aria-hidden className="text-[var(--destructive)]" />;
  return OPEN;
}

/** A greyed step button keeps its place: the name on the tooltip's first line, the cause on the second
 * and as the accessible description (the bar's rule, ux-notes 8). */
export function greyed(name: string, cause: string | null) {
  return cause === null ? {} : { "aria-disabled": true as const, "aria-description": cause, tooltip: `${name}\n${cause}` };
}

/** The Workpiece group (ux-notes 2, 11; criteria 11 to 15). A mill sets the zero again in the Jog tab and
 * confirms; a laser shows done with Workpiece moved and jogs onto the reference point when it is open. */
export function WorkpieceGroup({
  step,
  confirmCause,
  setUpCause,
  movedCause,
  onMoved,
  onSetUp,
  onHeadOn,
}: {
  step: WorkpieceStep | null;
  /** Why the reference confirm waits ("Machine is moving"), `null` when it reads the head. */
  confirmCause: string | null;
  /** Why "Workpiece is set up" waits ("Connection lost", "No position from the machine"), `null` when it reads the offset. */
  setUpCause: string | null;
  /** Why "Workpiece moved" waits ("Not for <name> yet" on a controller Curvyo does not move: it uses the Jog tab's reference points), `null` when it presses. */
  movedCause: string | null;
  onMoved: () => void;
  onSetUp: () => void;
  onHeadOn: () => void;
}) {
  const index = headOnIndex(step);
  const key = step === null ? "none" : `${step.kind}|${step.state}|${index ?? 0}`;
  const guarded = useGuard(key);
  if (step === null) {
    // A mill's step that was shown stays to the end as its done form.
    return (
      <div role="group" aria-label="Workpiece" className="flex items-center gap-1">
        <Lead tone="done" />
        <span className={MUTED}>Workpiece set up</span>
      </div>
    );
  }
  const shift = mapText(step.shift, step.degrees);
  // A cleared confirm returns the step open, not failed: Failed is for the distance and turn refusals (ux-notes 2, 11).
  const tone = step.failed === true ? "failed" : step.state === "open" ? "open" : "done";
  const word = step.word ?? "Workpiece in place";
  return (
    <div role="group" aria-label="Workpiece" aria-description={workpieceDescription(step)} className="flex flex-wrap items-center gap-1">
      <Lead tone={tone} />
      <span className={step.failed === true ? "text-xs text-[var(--destructive)]" : step.state === "open" ? TEXT : MUTED}>{word}</span>
      {step.state === "open" && step.axes.length > 0 ? <span className={`${MUTED} tabular-nums`}>{step.axes.join(", ")}</span> : null}
      {step.state !== "open" && shift !== null ? <span className={`${MUTED} tabular-nums`}>{shift}</span> : null}
      {step.state === "confirmed" && step.kind === "reference" && step.axes.length > 0 ? <span className={`${MUTED} tabular-nums`}>{step.axes.join(", ")}</span> : null}
      {step.kind === "mill" && step.state === "open" ? (
        <Button
          variant="primary"
          size="bar"
          icon={Check}
          data-step-button
          data-workpiece-confirm
          {...greyed("Workpiece is set up", setUpCause)}
          onClick={(event) => {
            if (setUpCause === null && guarded(event)) onSetUp();
          }}
        >
          Workpiece is set up
        </Button>
      ) : null}
      {step.kind === "reference" && step.state === "in_place" ? (
        <Button
          icon={MapPin}
          size="bar"
          data-workpiece-moved
          {...greyed("Workpiece moved", movedCause)}
          onClick={(event) => {
            if (movedCause === null && guarded(event)) onMoved();
          }}
        >
          Workpiece moved
        </Button>
      ) : null}
      {step.kind === "reference" && step.state === "open" && step.setUp === true ? (
        <>
          <Button
            variant="primary"
            size="bar"
            icon={Check}
            data-step-button
            data-workpiece-confirm
            {...greyed("Workpiece is set up", setUpCause)}
            onClick={(event) => {
              if (setUpCause === null && guarded(event)) onSetUp();
            }}
          >
            Workpiece is set up
          </Button>
          {step.movedDone === true ? null : (
            <Button
              icon={MapPin}
              size="bar"
              data-workpiece-moved
              {...greyed("Workpiece moved", movedCause)}
              onClick={(event) => {
                if (movedCause === null && guarded(event)) onMoved();
              }}
            >
              Workpiece moved
            </Button>
          )}
        </>
      ) : null}
      {step.kind === "reference" && step.state === "open" && step.setUp !== true ? (
        <Button
          variant="primary"
          size="bar"
          icon={Check}
          data-step-button
          data-workpiece-confirm
          aria-label={index === null ? "Confirm: the head is on the reference point" : `Confirm: the head is on reference ${index}`}
          {...greyed(index === null ? "Head is on the point" : `Head is on ${index}`, confirmCause)}
          onClick={(event) => {
            if (confirmCause === null && guarded(event)) onHeadOn();
          }}
        >
          {index === null ? "Head is on the point" : `Head is on ${index}`}
        </Button>
      ) : null}
    </div>
  );
}

/** The Tool group (ux-notes 2, 11; criteria 16 to 19): "Same tool" with New tool beside it, or the current
 * row of the measurement with its one button. The rows themselves are in the footer. */
export function ToolGroup({
  step,
  measuring,
  failure,
  cause,
  onStart,
  onRow,
}: {
  step: ToolStep;
  measuring: boolean;
  failure: string | null;
  /** Why the buttons wait ("Connection lost", "Machine is moving"), `null` when they press. */
  cause: string | null;
  /** New tool, or Measure of a sensor job without a stored length. */
  onStart: () => void;
  /** The press of the current row. */
  onRow: (row: string) => void;
}) {
  const guarded = useGuard(`${step.form}|${step.current}|${failure ?? ""}`);
  const current = step.rows[step.current];
  const look = current === undefined ? null : rowButtonText(current, failure);
  const retry = look?.retry === true;
  const tone = step.form === "same" || step.form === "measured" ? "done" : measuring ? "working" : failure !== null ? "failed" : "open";
  const several = step.rows.length > 1 && step.form === "rows";
  return (
    <div role="group" aria-label="Tool" aria-description={step.word} className="flex flex-wrap items-center gap-1">
      <Lead tone={tone} />
      <span className={tone === "failed" ? "text-xs text-[var(--destructive)]" : step.form === "same" || step.form === "measured" ? MUTED : TEXT}>{step.word}</span>
      {several ? <span className={`${MUTED} tabular-nums`}>{`${Math.min(step.current + 1, step.rows.length)} of ${step.rows.length}`}</span> : null}
      {step.form === "same" ? (
        <Button
          icon={PackagePlus}
          size="bar"
          data-tool-start
          {...greyed("New tool", cause)}
          onClick={(event) => {
            if (cause === null && guarded(event)) onStart();
          }}
        >
          New tool
        </Button>
      ) : null}
      {step.form === "need" ? (
        <Button
          variant="primary"
          size="bar"
          icon={step.button === "Measure" ? ArrowDownToLine : PackagePlus}
          data-step-button
          data-tool-start
          {...greyed(step.button ?? "New tool", cause)}
          onClick={(event) => {
            if (cause === null && guarded(event)) onStart();
          }}
        >
          {step.button ?? "New tool"}
        </Button>
      ) : null}
      {step.form === "rows" && current !== undefined && current.button !== null ? (
        <Button
          variant="primary"
          size="bar"
          icon={retry ? RotateCcw : current.button === "Measure" ? ArrowDownToLine : Check}
          data-step-button
          data-tool-row={current.row}
          busy={measuring}
          aria-label={retry ? "Retry probe" : `${current.button}: ${current.label}`}
          {...(cause === null ? { "aria-disabled": measuring || undefined } : greyed(look?.text ?? "", cause))}
          onClick={(event) => {
            if (!measuring && cause === null && guarded(event)) onRow(current.row);
          }}
        >
          {look?.text}
        </Button>
      ) : null}
    </div>
  );
}
