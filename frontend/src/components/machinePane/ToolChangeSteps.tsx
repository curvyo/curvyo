// The bodies of the Set up steps Tool change, Change position and Plate or Sensor position
// (`specs/3q0n-machine-setup-and-jog` slice 7, UX notes 11.10). The answers are the hook's draft;
// every refusal is the session's words (S7-C4); the description is written once, at Next of the
// last step (a Skip anywhere writes none). Not built: the jog pad inside the step (the Jog tab
// moves the head, the answers are kept), see `docs/technical-debt.md`.
import { ArrowDownToLine, ArrowRight, Cylinder, Hand, Target, CircleDot, CircleHelp, SkipForward } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { ChangerBody, MagazineBody } from "@/components/machinePane/ChangerSteps";
import { type BodyProps, type Here, Num, PairFields, SetHere, Strip, WORD, round } from "@/components/machinePane/ChangeFields";
import { Cards } from "@/components/machinePane/SetupCards";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import type { ToolChangeSetup } from "@/hooks/useToolChangeSetup";
import { stepFailure } from "@/lib/machineConfigLink";
import { type ChangeScenario, type ChangeStepId, SCENARIOS } from "@/lib/toolChangeSetup";

const ICONS = { manual: Hand, plate: CircleDot, sensor: Target, plate_on_stock: ArrowDownToLine, changer: Cylinder } as const;

function ToolBody({ setup, onReturnFocus }: BodyProps) {
  const d = setup.draft;
  const measures = d.scenario !== undefined && d.scenario !== "manual";
  return (
    <>
      <Cards
        list
        label="How do you change tools?"
        choices={SCENARIOS.map((s) => ({ ...s, icon: ICONS[s.value] }))}
        value={d.scenario}
        onPick={(v) =>
          setup.change(
            v === "changer"
              ? { scenario: "changer", path: d.path ?? "written", drawbar: d.drawbar ?? "M8", dwell: d.dwell ?? 1.5, pockets: d.pockets ?? [] }
              : { scenario: v as ChangeScenario },
          )
        }
      />
      {measures ? (
        <div className="mt-2 flex flex-wrap items-center gap-1">
          <Num setup={setup} field="feed" label="Probe feed" unit="mm/min" shown={d.feed} width={152} next={(n) => ({ ...d, feed: n })} onReturnFocus={onReturnFocus} />
          <Num setup={setup} field="max" label="Max distance" unit="mm" shown={d.max} width={152} next={(n) => ({ ...d, max: n })} onReturnFocus={onReturnFocus} />
        </div>
      ) : null}
    </>
  );
}

function PositionBody({ setup, here, onReturnFocus }: BodyProps) {
  const d = setup.draft;
  const at = d.where === "position";
  return (
    <>
      <div className="mt-2 flex flex-wrap items-center gap-1">
        <Num setup={setup} field="safe_z" label="Safe Z" unit="mm" shown={d.safe_z} width={152} next={(n) => ({ ...d, safe_z: n })} onReturnFocus={onReturnFocus} />
        <span className={WORD}>machine</span>
        <SetHere name="Set the safe Z from here" here={here} onTake={(p) => setup.change({ safe_z: round(p[2]) })} />
      </div>
      <p className="mt-2 mb-1 text-xs text-[var(--panel-muted-fg)]">Where does the head go for a change?</p>
      <Strip
        label="Where does the head go for a change?"
        options={[["stops", "Where it stops"], ["position", "At a position"]]}
        value={at ? "position" : "stops"}
        onPick={(v) => setup.change({ where: v as "stops" | "position" })}
        onReturnFocus={onReturnFocus}
      />
      {at ? (
        <PairFields
          setup={setup}
          field="change_at"
          what="change position"
          pair={d.change_at}
          here={here}
          word="machine"
          set={(p) => ({ ...d, change_at: p })}
          onReturnFocus={onReturnFocus}
        />
      ) : null}
    </>
  );
}

function TargetBody({ setup, here, onReturnFocus }: BodyProps) {
  const d = setup.draft;
  const thickness = (
    <Num setup={setup} field="thickness" label="Plate thickness" unit="mm" shown={d.thickness} width={152} next={(n) => ({ ...d, thickness: n })} onReturnFocus={onReturnFocus} />
  );
  if (d.scenario === "sensor" || d.scenario === "changer") {
    return (
      <>
        <p className="mt-2 text-xs text-[var(--panel-muted-fg)]">Where is the sensor?</p>
        <PairFields setup={setup} field="at" what="sensor position" pair={d.at} here={here} word="machine" set={(p) => ({ ...d, at: p })} onReturnFocus={onReturnFocus} />
        <div className="mt-1 flex flex-wrap items-center gap-1">
          <Num setup={setup} field="top" label="Top" unit="mm" shown={d.top} width={112} next={(n) => ({ ...d, top: n })} onReturnFocus={onReturnFocus} />
          <span className={WORD}>machine</span>
          <SetHere name="Set the sensor's top from here" here={here} onTake={(p) => setup.change({ top: round(p[2]) })} />
        </div>
      </>
    );
  }
  if (d.scenario === "plate") {
    return (
      <>
        <p className="mt-2 text-xs text-[var(--panel-muted-fg)]">Where is the plate?</p>
        <PairFields setup={setup} field="at" what="plate position" pair={d.at} here={here} word="machine" set={(p) => ({ ...d, at: p })} onReturnFocus={onReturnFocus} />
        <div className="mt-1">{thickness}</div>
      </>
    );
  }
  const at = d.stock_where === "position";
  return (
    <>
      <div className="mt-2">{thickness}</div>
      <p className="mt-2 mb-1 text-xs text-[var(--panel-muted-fg)]">Where does the tool touch the plate?</p>
      <Strip
        label="Where does the tool touch the plate?"
        options={[["centre", "Stock centre"], ["position", "At a position"]]}
        value={at ? "position" : "centre"}
        onPick={(v) => setup.change({ stock_where: v as "centre" | "position" })}
        onReturnFocus={onReturnFocus}
      />
      {at ? (
        <PairFields setup={setup} field="stock_at" what="touch point" pair={d.stock_at} here={null} word="work" set={(p) => ({ ...d, stock_at: p })} onReturnFocus={onReturnFocus} />
      ) : null}
    </>
  );
}

/** One of the three steps with its buttons: Next (greyed until everything is answered), "I
 * don't know" on Tool change only and Skip. `last` writes the description at Next. */
export function ToolChangeStep({
  step,
  last,
  setup,
  here,
  onDone,
  onReturnFocus,
}: {
  step: ChangeStepId;
  last: boolean;
  setup: ToolChangeSetup;
  here: Here;
  /** The step is over: go to the next one. */
  onDone: (byKey: boolean) => void;
  onReturnFocus: () => void;
}) {
  const [words, setWords] = useState("");
  // The magazine's own refusals (S9-C1) hold Next back: "Fix the pockets first".
  const fix = step === "magazine" && setup.refusal(setup.draft)?.field === "pockets";
  // A machine whose connector holds another setup (or one this Curvyo cannot read) is not written
  // by the steps: Next is not armed, as the rows are read-only (S1b-C14); a write on its way holds it.
  const lock = setup.facts?.lock ?? null;
  const writing = setup.write?.state === "writing";
  const ready = setup.answered(step) && !fix && lock === null && !writing;
  const cause = ready ? null : (lock ?? (writing ? "Saving the connector's setup" : fix ? "Fix the pockets first" : "Not everything answered"));
  const failure = last && setup.write ? stepFailure(setup.write) : null;
  const body = { setup, here, onReturnFocus };
  // A moved machine's write is answered later: the step stays current until it is stored, and a
  // refusal leaves it open with the failure line and the kept answers (S1b-C14, ux-notes 2.4).
  const sent = useRef<boolean | null>(null);
  const stored = setup.stage === "stored";
  useEffect(() => {
    if (sent.current === null || !stored) return;
    const byKey = sent.current;
    sent.current = null;
    setup.unskip(step);
    onDone(byKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [stored]);
  const press = (event: { detail: number }) => {
    if (!ready) return;
    // A Skip anywhere leaves the machine as it was: nothing is written for a half description.
    const writes = last && setup.skipped.length === 0;
    const words = writes ? setup.store() : "";
    setWords(words);
    if (words !== "") return;
    if (writes && setup.moved) {
      sent.current = event.detail === 0;
      return;
    }
    setup.unskip(step);
    onDone(event.detail === 0);
  };
  return (
    <>
      {step === "tool" ? (
        <ToolBody {...body} />
      ) : step === "position" ? (
        <PositionBody {...body} />
      ) : step === "changer" ? (
        <ChangerBody {...body} />
      ) : step === "magazine" ? (
        <MagazineBody {...body} />
      ) : (
        <TargetBody {...body} />
      )}
      <div className="mt-3 flex items-center gap-2">
        <Button
          variant="primary"
          icon={ArrowRight}
          aria-disabled={ready ? undefined : true}
          busy={writing}
          aria-description={cause ?? undefined}
          tooltip={cause === null ? undefined : `Next\n${cause}`}
          onClick={press}
        >
          Next
        </Button>
        {step === "tool" ? (
          <Button
            icon={CircleHelp}
            onClick={(event) => {
              // The safe guesses only: Manual, 50 mm/min and the writer's own distance.
              setup.change(setup.guess(setup.draft));
              setup.unskip(step);
              onDone(event.detail === 0);
            }}
          >
            I don&apos;t know
          </Button>
        ) : null}
        <Button
          icon={SkipForward}
          onClick={(event) => {
            setup.skip(step);
            onDone(event.detail === 0);
          }}
        >
          Skip
        </Button>
      </div>
      {failure !== null && words === "" ? (
        <div className="mt-2">
          <AlertLine>{failure}</AlertLine>
        </div>
      ) : null}
      {words !== "" ? (
        <div className="mt-2">
          <AlertLine>{words}</AlertLine>
        </div>
      ) : null}
    </>
  );
}
