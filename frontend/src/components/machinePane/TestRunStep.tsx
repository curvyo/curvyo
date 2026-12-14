// The Set up tab's step 5, Test runs (`specs/3q0n-machine-setup-and-jog` slice 4b, UX notes 8): the
// direction check, the pattern, the checklist, the level with its Return check and the choices
// after it. It draws the session's view and sends the presses back; no rule lives here. Stop is
// the Set up footer's button, not this step's.
import { ArrowDown, ArrowUp, Check, CircleHelp, Move, Play, RotateCcw, SlidersHorizontal, Undo2 } from "lucide-react";
import { useEffect, useRef } from "react";

import { SettingRowView, type RowCommands } from "@/components/machinePane/SettingRows";
import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { AlertLine } from "@/components/ui/notice";
import { ToggleGroup } from "@/components/ui/toggle-group";
import type { TestRun } from "@/hooks/useTestRun";
import { CAP_WORDS, RETURN_ANSWERS, type TestRunView } from "@/lib/machineTestRunView";

const MUTED = "text-xs text-[var(--panel-muted-fg)]";
const YES_NO = [
  { value: "yes", label: "Yes", tooltip: "", icon: null, text: "Yes" },
  { value: "no", label: "No", tooltip: "", icon: null, text: "No" },
];

function Directions({
  view,
  run,
  mill,
  commands,
  narrow,
  onShowInSettings,
  onReturnFocus,
}: {
  view: TestRunView;
  run: TestRun;
  mill: boolean;
  commands: RowCommands;
  narrow: boolean;
  onShowInSettings: (key: string | null, byKey: boolean) => void;
  onReturnFocus: () => void;
}) {
  const d = view.directions;
  const tool = mill ? "tool" : "head";
  const word = (v: boolean | null) => (v === null ? null : v ? "yes" : "no");
  const grey = d.cause !== null || run.moving;
  const one = (axis: "X" | "Y", answer: boolean | null, question: string) => (
    <div className="mt-1">
      <div className="flex items-center gap-2">
        <Button
          icon={Move}
          aria-label={`Check ${axis}`}
          aria-disabled={grey ? true : undefined}
          aria-description={d.cause ?? undefined}
          onClick={() => {
            if (!grey) run.check(axis);
          }}
        >
          {`Check ${axis}`}
        </Button>
      </div>
      <p className={`mt-1 ${MUTED}`}>{question}</p>
      <div className="mt-1">
        <ToggleGroup
          label={question}
          options={YES_NO}
          value={word(answer)}
          onChange={(v: string) => run.send({ event: "direction", axis: axis.toLowerCase(), yes: v === "yes" })}
          itemWidth={64}
          onReturnFocus={onReturnFocus}
        />
      </div>
    </div>
  );
  return (
    <div className="mt-2">
      <p className="text-xs font-semibold text-[var(--toolbar-icon)]">Directions</p>
      {one("X", d.x, `Did the ${tool} move to the right?`)}
      {d.x !== null ? one("Y", d.y, `Did the ${tool} move away from you?`) : null}
      {d.row !== null ? (
        <>
          <ul aria-label="Direction row" className="mt-2">
            <SettingRowView row={d.row} narrow={narrow} commands={commands} />
          </ul>
          <div className="mt-1">
            <Button icon={SlidersHorizontal} aria-label="Show in Settings" onClick={(event) => onShowInSettings(d.show, event.detail === 0)}>
              Show in Settings
            </Button>
          </div>
        </>
      ) : null}
    </div>
  );
}

export function TestRunStep({
  run,
  commands,
  narrow,
  onShowInSettings,
  onReturnFocus,
}: {
  run: TestRun;
  commands: RowCommands;
  narrow: boolean;
  onShowInSettings: (key: string | null, byKey: boolean) => void;
  onReturnFocus: () => void;
}) {
  const view = run.view;
  const byKey = useRef(false);
  const answers = useRef<HTMLDivElement>(null);
  const phase = view?.phase;
  // After a key-started run, the answers take the focus on Yes (UX 8.10).
  useEffect(() => {
    if (phase === "answering" && byKey.current) {
      byKey.current = false;
      answers.current?.querySelector<HTMLElement>("button")?.focus();
    }
  }, [phase]);
  if (view === null) return null;
  if (view.unread === true) {
    return <p className={`mt-2 ${MUTED}`}>Not read yet. Read the settings in the Settings tab first.</p>;
  }
  const busy = view.run.busy;
  const level = view.level;
  const pressRun = (event: { detail: number }) => {
    if (!view.run.enabled || busy) return;
    byKey.current = event.detail === 0;
    run.send({ event: "run" });
  };
  const grey = (control: { enabled: boolean; cause: string | null }) => ({
    "aria-disabled": control.enabled ? undefined : (true as const),
    "aria-description": control.cause ?? undefined,
  });
  return (
    <div className="mt-1">
      <Directions
        view={view}
        run={run}
        mill={view.mill}
        commands={commands}
        narrow={narrow}
        onShowInSettings={onShowInSettings}
        onReturnFocus={onReturnFocus}
      />
      <div className="mt-3 flex flex-col gap-2">
        {view.mill ? (
          <div className="flex items-center gap-2">
            <span className="w-12 text-sm text-[var(--toolbar-icon)]">Axes</span>
            <ToggleGroup
              label="Axes"
              options={[
                { value: "xy", label: "X Y", tooltip: "", icon: null, text: "X Y" },
                { value: "z", label: "Z", tooltip: "", icon: null, text: "Z" },
              ]}
              value={view.z ? "z" : "xy"}
              onChange={(v: string) => run.send({ event: "axes", z: v === "z" })}
              itemWidth={64}
              onReturnFocus={onReturnFocus}
            />
          </div>
        ) : null}
        <div className="flex items-center gap-2">
          <span className="w-12 text-sm text-[var(--toolbar-icon)]">Size</span>
          <EntryField
            key={view.z ? "z" : "xy"}
            label="Size, mm"
            shown={view.size}
            mixed={false}
            suffix="mm"
            width={112}
            messages={{ e: "Not a valid number" }}
            onReturnFocus={onReturnFocus}
            commitOnBlur
            inputMode="decimal"
            onSubmit={(text) => {
              run.send({ event: "size", text });
              return /^[0-9][0-9,]*\.?[0-9]*$/.test(text.trim()) ? "committed" : "invalid:e";
            }}
          />
        </div>
        {view.size_note !== null ? <p className={MUTED}>{view.size_note}</p> : null}
      </div>
      <div role="group" aria-label="Before the run" className="mt-3">
        <p className="text-xs font-semibold text-[var(--toolbar-icon)]">Before the run</p>
        {view.lines.map((line) => (
          <div key={line.id} className="mt-1 flex items-start gap-2">
            <Checkbox
              checked={line.checked}
              aria-label={line.text}
              onClick={() => run.send({ event: "confirm", line: line.id, on: !line.checked })}
            />
            <span className="text-sm text-[var(--toolbar-icon)]">{line.text}</span>
          </div>
        ))}
      </div>
      {level !== null ? (
        <div className="mt-3">
          <p className={MUTED}>{`Level ${level.n} of ${level.of}`}</p>
          <p className="text-[20px] font-semibold tabular-nums leading-7 text-[var(--toolbar-icon)]">
            {level.rate}
            <span className="text-sm font-normal">{` · ${level.accel}`}</span>
          </p>
          {level.measure !== "" ? <p className={MUTED}>{level.measure}</p> : null}
          <div className="mt-2 flex items-center gap-2">
            <Button
              icon={Play}
              variant="primary"
              busy={busy}
              aria-label="Run level 1"
              aria-description={view.run.enabled ? "Writes the level's rows and runs the pattern" : (view.run.cause ?? undefined)}
              aria-disabled={view.run.enabled ? undefined : true}
              onClick={pressRun}
            >
              Run level 1
            </Button>
          </div>
        </div>
      ) : null}
      {view.ladder.length > 0 ? (
        <table aria-label="Levels tried" className="mt-2 w-full text-xs text-[var(--toolbar-icon)]">
          <thead>
            <tr className="text-left text-[var(--panel-muted-fg)]">
              <th className="h-6 font-normal">Level</th>
              <th className="font-normal">Speed</th>
              <th className="font-normal">Acceleration</th>
              <th className="font-normal">Returned</th>
            </tr>
          </thead>
          <tbody>
            {view.ladder.map((r) => (
              <tr key={r.level} className="h-6">
                <td>
                  {r.current ? <span aria-hidden className="mr-1 inline-block size-1.5 rounded-full bg-[var(--editor-accent)]" /> : null}
                  {r.level}
                </td>
                <td className="tabular-nums">{r.speed}</td>
                <td className="tabular-nums">{r.accel}</td>
                <td>
                  {r.returned !== "" ? <Check size={12} aria-hidden className="mr-1 inline" /> : null}
                  {r.returned}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : null}
      {view.answering ? (
        <div ref={answers} className="mt-2">
          <p className="text-sm text-[var(--toolbar-icon)]">{`Did the ${view.mill ? "tool" : "head"} come back to your mark?`}</p>
          <div className="mt-1 flex items-center gap-2">
            {RETURN_ANSWERS.map((a) => (
              <Button
                key={a.id}
                icon={Check}
                variant={view.returned === a.id ? "primary" : "secondary"}
                aria-pressed={view.returned === a.id}
                onClick={() => run.send({ event: "return", answer: a.id })}
              >
                {a.label}
              </Button>
            ))}
          </div>
          {view.returned === "yes" || view.returned === "not_sure" ? (
            <div className="mt-2">
              {view.returned === "yes" ? <p className="text-sm text-[var(--toolbar-icon)]">Do you feel safe going faster?</p> : null}
              <div className="mt-1 flex flex-wrap items-center gap-2">
                {view.returned === "yes" ? (
                  <Button
                    icon={ArrowUp}
                    {...grey(view.faster)}
                    onClick={() => {
                      if (view.faster.enabled) run.send({ event: "answer", choice: "faster" });
                    }}
                  >
                    Faster
                  </Button>
                ) : (
                  <Button icon={RotateCcw} onClick={() => run.send({ event: "answer", choice: "again" })}>
                    Run again
                  </Button>
                )}
                <Button icon={Check} variant="primary" onClick={() => run.send({ event: "answer", choice: "keep" })}>
                  {view.keep_label}
                </Button>
                {view.returned === "yes" ? (
                  <Button icon={ArrowDown} onClick={() => run.send({ event: "answer", choice: "slower" })}>
                    Slower
                  </Button>
                ) : null}
                {view.show_in_settings ? (
                  <Button icon={SlidersHorizontal} aria-label="Show in Settings" onClick={(event) => onShowInSettings(null, event.detail === 0)}>
                    Show in Settings
                  </Button>
                ) : null}
              </div>
              {view.at_cap || view.faster.cause === CAP_WORDS ? <p className={`mt-1 ${MUTED}`}>{CAP_WORDS}</p> : null}
            </div>
          ) : null}
        </div>
      ) : null}
      {view.failure !== null ? (
        <div className="mt-2">
          <AlertLine>{view.failure}</AlertLine>
        </div>
      ) : null}
      <div className="mt-3 flex items-center gap-2">
        {view.restore.enabled || view.restore.cause !== null ? (
          <Button
            icon={Undo2}
            {...grey(view.restore)}
            onClick={() => {
              if (view.restore.enabled) run.send({ event: "restore" });
            }}
          >
            Restore previous values
          </Button>
        ) : null}
        {view.dont_know ? (
          <Button icon={CircleHelp} onClick={() => run.send({ event: "skip" })}>
            I don&apos;t know
          </Button>
        ) : null}
      </div>
    </div>
  );
}
