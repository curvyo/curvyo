// The bodies of the Set up steps Tool change, Change position and Plate or Sensor position
// (`specs/3q0n-machine-setup-and-jog` slice 7, UX notes 11.10). The answers are the hook's draft;
// every refusal is the session's words (S7-C4); the description is written once, at Next of the
// last step (a Skip anywhere writes none). Not built: the jog pad inside the step (the Jog tab
// moves the head, the answers are kept), see `docs/technical-debt.md`.
import { ArrowDownToLine, ArrowRight, Hand, LocateFixed, Target, CircleDot, CircleHelp, SkipForward } from "lucide-react";
import { useState } from "react";

import { Cards } from "@/components/machinePane/SetupCards";
import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { ToggleGroup } from "@/components/ui/toggle-group";
import type { ToolChangeSetup } from "@/hooks/useToolChangeSetup";
import {
  type ChangeDraft,
  type ChangeScenario,
  type ChangeStepId,
  type Pair,
  SCENARIOS,
  mmText,
  parseMm,
} from "@/lib/toolChangeSetup";

const ICONS = { manual: Hand, plate: CircleDot, sensor: Target, plate_on_stock: ArrowDownToLine } as const;
const WORD = "text-[11px] text-[var(--panel-muted-fg)]";

/** What "Set from here" may take, and why it may not. */
export interface Here {
  cause: string | null;
  /** The head's machine position. */
  position: [number, number, number] | null;
}

interface FieldProps {
  setup: ToolChangeSetup;
  /** The session's field name a refusal must carry to show here. */
  field: string;
  label: string;
  unit: string;
  shown: number | undefined;
  width: 112 | 152;
  /** The draft with this field's typed number. */
  next: (n: number) => ChangeDraft;
  onReturnFocus: () => void;
}

/** One number: typed, checked by the session, kept on commit. */
function Num({ setup, field, label, unit, shown, width, next, onReturnFocus }: FieldProps) {
  const [words, setWords] = useState("");
  return (
    <EntryField
      label={`${label}, ${unit}`}
      prefix={label}
      shown={mmText(shown)}
      mixed={false}
      suffix={unit}
      width={width}
      messages={{ e: "Not a valid number", r: words }}
      onReturnFocus={onReturnFocus}
      commitOnBlur
      inputMode="decimal"
      onSubmit={(text) => {
        const n = parseMm(text);
        if (n === null) return "invalid:e";
        const draft = next(n);
        const refused = setup.refusal(draft);
        if (refused !== null && refused.field === field) {
          setWords(refused.message);
          return "invalid:r";
        }
        setup.change(draft);
        return "committed";
      }}
    />
  );
}

function SetHere({ name, here, onTake }: { name: string; here: Here; onTake: (p: [number, number, number]) => void }) {
  const off = here.cause !== null || here.position === null;
  return (
    <Button
      variant="secondary"
      size="bar"
      icon={LocateFixed}
      aria-label={name}
      aria-disabled={off ? true : undefined}
      aria-description={here.cause ?? undefined}
      tooltip={here.cause ?? name}
      onClick={() => {
        if (!off && here.position !== null) onTake(here.position);
      }}
    >
      Set from here
    </Button>
  );
}

const round = (n: number) => Math.round(n * 1000) / 1000;

/** X and Y of a position, each its own field, with the word "machine" or "work" after them. */
function PairFields({
  setup,
  field,
  what,
  pair,
  here,
  word,
  set,
  onReturnFocus,
}: {
  setup: ToolChangeSetup;
  field: string;
  what: string;
  pair: Pair | undefined;
  here: Here | null;
  word: "machine" | "work";
  set: (p: Pair) => ChangeDraft;
  onReturnFocus: () => void;
}) {
  const [x, y] = pair ?? [undefined, undefined];
  return (
    <div className="mt-1 flex flex-wrap items-center gap-1">
      <Num setup={setup} field={field} label="X" unit="mm" shown={x} width={112} next={(n) => set([n, y])} onReturnFocus={onReturnFocus} />
      <Num setup={setup} field={field} label="Y" unit="mm" shown={y} width={112} next={(n) => set([x, n])} onReturnFocus={onReturnFocus} />
      <span className={WORD}>{word}</span>
      {here !== null ? (
        <SetHere name={`Set the ${what} from here`} here={here} onTake={(p) => setup.change(set([round(p[0]), round(p[1])]))} />
      ) : null}
    </div>
  );
}

function Strip({ label, options, value, onPick, onReturnFocus }: {
  label: string;
  options: [string, string][];
  value: string;
  onPick: (value: string) => void;
  onReturnFocus: () => void;
}) {
  return (
    <ToggleGroup
      label={label}
      options={options.map(([v, text]) => ({ value: v, label: text, tooltip: "", icon: null, text }))}
      value={value}
      onChange={onPick}
      itemWidth={112}
      onReturnFocus={onReturnFocus}
    />
  );
}

interface BodyProps {
  setup: ToolChangeSetup;
  here: Here;
  onReturnFocus: () => void;
}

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
        onPick={(v) => setup.change({ scenario: v as ChangeScenario })}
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
  if (d.scenario === "sensor") {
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
  const ready = setup.answered(step);
  const body = { setup, here, onReturnFocus };
  const press = (event: { detail: number }) => {
    if (!ready) return;
    // A Skip anywhere leaves the machine as it was: nothing is written for a half description.
    const words = last && setup.skipped.length === 0 ? setup.store() : "";
    setWords(words);
    if (words !== "") return;
    setup.unskip(step);
    onDone(event.detail === 0);
  };
  return (
    <>
      {step === "tool" ? <ToolBody {...body} /> : step === "position" ? <PositionBody {...body} /> : <TargetBody {...body} />}
      <div className="mt-3 flex items-center gap-2">
        <Button
          variant="primary"
          icon={ArrowRight}
          aria-disabled={ready ? undefined : true}
          aria-description={ready ? undefined : "Not everything answered"}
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
      {words !== "" ? (
        <div className="mt-2">
          <AlertLine>{words}</AlertLine>
        </div>
      ) : null}
    </>
  );
}
