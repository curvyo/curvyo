// The Machine pane's Set up tab (`specs/3q0n-machine-setup-and-jog` slice 1b, UX notes section 2):
// a few questions about what the machine looks like, and at the end the safe start values as
// changed rows. It never writes by itself: Write is the Settings tab's Write for these rows.
import { ArrowRight, ArrowUp, CircleCheck, CircleHelp, SlidersHorizontal, Square, Undo2, Upload } from "lucide-react";
import { RadioGroup } from "radix-ui";
import { useEffect, useRef, useState } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { LockGlyph, NumberValue, type RowCommands } from "@/components/machinePane/SettingRows";
import { TestRunStep } from "@/components/machinePane/TestRunStep";
import { Button } from "@/components/ui/button";
import { GLYPH, iconButtonClass } from "@/components/ui/looks";
import { AlertLine } from "@/components/ui/notice";
import { ToggleGroup } from "@/components/ui/toggle-group";
import { Tooltip } from "@/components/ui/tooltip";
import { useMachineControls } from "@/hooks/useMachineControls";
import type { SettingsIo } from "@/hooks/useMachineSettingsIo";
import { useTestRun } from "@/hooks/useTestRun";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { groupedValue } from "@/lib/machineSettingsView";
import { runFooter } from "@/lib/machineTestRunView";
import { isTauri } from "@/platform/host";
import {
  type AnswerField,
  type Answers,
  STEPS,
  STEP_TITLES,
  type SetupRow,
  type SetupView,
  type StepId,
  rigidityFor,
  stepAnswered,
  stepAnswers,
  stepFooter,
  stepSummary,
  writeName,
} from "@/lib/machineSetupView";

interface Choice {
  value: string;
  label: string;
  note?: string;
}

const SOURCES: Choice[] = [
  { value: "diode", label: "Diode" },
  { value: "co2", label: "CO2" },
];
const CLASSES: Choice[] = [
  { value: "mill_light", label: "Light desktop", note: "3018, Volksfräse class" },
  { value: "mill_medium", label: "Medium", note: "aluminium profile or steel frame" },
  { value: "mill_heavy", label: "Heavy", note: "cast or welded, ball screws" },
];
const MOVES: Choice[] = [
  { value: "gantry", label: "Moving gantry" },
  { value: "bed_y", label: "Bed moves Y" },
  { value: "bed_x", label: "Bed moves X" },
  { value: "corexy", label: "CoreXY", note: "needs CoreXY firmware" },
];
const DRIVES: Choice[] = [
  { value: "belt", label: "Belt" },
  { value: "lead_screw", label: "Lead screw" },
  { value: "ball_screw", label: "Ball screw" },
  { value: "rack", label: "Rack" },
];
const FRAMES: Choice[] = [
  { value: "light", label: "Light", note: "aluminium profiles" },
  { value: "medium", label: "Medium", note: "aluminium plate" },
  { value: "rigid", label: "Heavy", note: "steel or cast" },
];
const LIMITS: Choice[] = [
  { value: "yes", label: "Yes" },
  { value: "no", label: "No" },
];

const EDGE = "border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)]";

/** Cards of one question: a radiogroup named by the question, each card named by label and note. */
function Cards({
  label,
  choices,
  value,
  onPick,
}: {
  label: string;
  choices: Choice[];
  value: string | undefined;
  onPick: (value: string) => void;
}) {
  return (
    <div className="mt-2">
      <p aria-hidden className="mb-1 text-xs text-[var(--panel-muted-fg)]">
        {label}
      </p>
      <RadioGroup.Root
        aria-label={label}
        orientation="horizontal"
        value={value ?? ""}
        onValueChange={onPick}
        className="grid grid-cols-2 gap-1 min-[440px]:grid-cols-4"
      >
        {choices.map((c) => (
          <RadioGroup.Item
            key={c.value}
            value={c.value}
            aria-label={c.note ? `${c.label}, ${c.note}` : c.label}
            className={`flex min-h-12 flex-col items-center justify-center rounded-[5px] border px-1 py-1 text-center outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${EDGE} aria-checked:border-2 aria-checked:border-[var(--editor-accent)] aria-checked:bg-[var(--value-fill)]`}
          >
            <span className="text-xs text-[var(--toolbar-icon)]">{c.label}</span>
            {c.note ? <span className="text-[11px] text-[var(--panel-muted-fg)]">{c.note}</span> : null}
          </RadioGroup.Item>
        ))}
      </RadioGroup.Root>
    </div>
  );
}

function Words({
  label,
  choices,
  value,
  onPick,
  onReturnFocus,
}: {
  label: string;
  choices: Choice[];
  value: string | undefined;
  onPick: (value: string) => void;
  onReturnFocus: () => void;
}) {
  return (
    <ToggleGroup
      label={label}
      options={choices.map((c) => ({ value: c.value, label: c.label, tooltip: "", icon: null, text: c.label }))}
      value={value ?? null}
      onChange={onPick}
      itemWidth={choices.length > 2 ? 76 : 64}
      onReturnFocus={onReturnFocus}
    />
  );
}

/** One proposed row: dot, name, Was, and the proposed value as a field with its revert. */
function ProposalRow({ row, narrow, commands }: { row: SetupRow; narrow: boolean; commands: RowCommands }) {
  const your = row.mark === "your_value";
  const was = row.read === null ? "—" : `${groupedValue(row.read)}${row.unit ? ` ${row.unit}` : ""}`;
  const revert = `Revert ${row.name} to ${row.was === null ? "not listed" : groupedValue(row.was)}`;
  return (
    <li className="flex min-h-8 items-center gap-1" data-setting={row.key}>
      <span className="flex w-3 shrink-0 justify-center">
        {row.changed ? <span aria-hidden className="size-1.5 rounded-full bg-[var(--editor-accent)]" /> : null}
      </span>
      <span className="min-w-0 truncate text-sm text-[var(--toolbar-icon)]">{row.name}</span>
      <span className="shrink-0 text-[11px] text-[var(--panel-muted-fg)]">{row.key}</span>
      <span className="ml-auto shrink-0 text-right text-xs tabular-nums text-[var(--panel-muted-fg)]">{was}</span>
      <span className="flex shrink-0 items-center justify-end">
        {row.locked ? (
          <span className="w-[120px] text-right text-xs text-[var(--panel-muted-fg)]">{row.note ?? "locked"}</span>
        ) : your ? (
          <span className="w-[120px] text-right text-xs text-[var(--panel-muted-fg)]">your value</span>
        ) : (
          <>
            {row.mark === "raise" ? (
              <span title="Higher than the controller's value" role="img" aria-label="Higher than the controller's value">
                <ArrowUp size={12} aria-hidden className="text-[var(--panel-muted-fg)]" />
              </span>
            ) : null}
            <NumberValue row={row} narrow={narrow} commands={commands} />
          </>
        )}
      </span>
      <span className="flex w-6 shrink-0 justify-center">
        <LockGlyph row={row} />
        {row.changed && row.editable ? (
          <Tooltip side="left" content={revert}>
            <button type="button" aria-label={revert} className={iconButtonClass("plain", 24)} onClick={() => commands.revert(row.key)}>
              <Undo2 {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        ) : null}
      </span>
    </li>
  );
}

export function SetupTab({
  profileId,
  address,
  workbenches,
  view,
  io,
  narrow,
  onShowInSettings,
  onReturnFocus,
}: {
  profileId: string;
  address: string;
  workbenches: WorkbenchesApi;
  view: SetupView;
  io: SettingsIo;
  narrow: boolean;
  /** Switches to the Settings tab and brings `key` (the first changed row) into view. */
  onShowInSettings: (key: string | null, byKey: boolean) => void;
  onReturnFocus: () => void;
}) {
  const mill = view.mill;
  const controls = useMachineControls(profileId, address, isTauri);
  const testRun = useTestRun(profileId, address, controls, io, workbenches);
  // A profile that has answers opens on its last step; a new one on the first.
  const [step, setStep] = useState(view.has_answers ? STEPS.indexOf("values") : 0);
  const [draft, setDraft] = useState<Answers>(view.answers);
  const byKey = useRef(false);
  const body = useRef<HTMLDivElement>(null);
  const write = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!byKey.current) return;
    byKey.current = false;
    if (STEPS[step] === "values") write.current?.focus();
    else body.current?.querySelector<HTMLElement>('[role="radio"][aria-checked="true"], [role="radio"]')?.focus();
  }, [step]);

  const id = STEPS[step];
  const pick = (field: AnswerField) => (value: string) => setDraft((d) => ({ ...d, [field]: value }));
  const commit = (answers: Answers, from: number, pressedByKey: boolean) => {
    const ok = io.send<boolean>((s) => s.machine_setup_answer(profileId, JSON.stringify(answers), Date.now()));
    if (ok === false) return;
    const next: Answers = { ...draft, ...answers };
    // A mill's frame is prefilled from step 1's class (UX 2.2).
    if (mill && next.rigidity === undefined) next.rigidity = rigidityFor(next.kind);
    setDraft(next);
    setStep(from + 1);
    byKey.current = pressedByKey;
  };
  const frame = draft.rigidity ?? rigidityFor(draft.kind);
  const shown: Answers = { ...draft, rigidity: frame };
  const pressNext = (event: { detail: number }) => commit(stepAnswers(id, mill, shown, "leave"), step, event.detail === 0);
  const pressUnknown = (event: { detail: number }) => commit(stepAnswers(id, mill, shown, "unknown"), step, event.detail === 0);

  const commands: RowCommands = {
    edit: (key, text) => {
      const answer = JSON.parse(io.send<string>((s) => s.machine_settings_edit(profileId, key, text)) ?? "{}") as { error?: string };
      return answer.error ?? "";
    },
    toggle: () => undefined,
    revert: (key) => void io.send((s) => s.machine_settings_revert(profileId, key)),
    onReturnFocus,
  };

  const questions = (current: StepId) => {
    const words = (label: string, choices: Choice[], field: AnswerField) => (
      <div key={field} className="mt-2">
        <p className="mb-1 text-xs text-[var(--panel-muted-fg)]">{label}</p>
        <Words label={label} choices={choices} value={shown[field]} onPick={pick(field)} onReturnFocus={onReturnFocus} />
      </div>
    );
    if (current === "look") {
      return (
        <>
          {!mill ? words("Which source?", SOURCES, "kind") : <Cards label="Which is closest?" choices={CLASSES} value={shown.kind} onPick={pick("kind")} />}
          <Cards label="How does it move?" choices={MOVES} value={shown.kinematics} onPick={pick("kinematics")} />
        </>
      );
    }
    if (current === "drives") {
      const axes: [AnswerField, string][] =
        mill
          ? [["drive_x", "X"], ["drive_y", "Y"], ["drive_z", "Z"]]
          : [["drive_x", "X"], ["drive_y", "Y"]];
      return (
        <>
          <p className="mt-2 text-xs text-[var(--panel-muted-fg)]">How is each axis driven?</p>
          {axes.map(([field, axis]) => (
            <div key={field} className="mt-1 flex items-center gap-2">
              <span className="w-4 text-sm text-[var(--toolbar-icon)]">{axis}</span>
              <Words label={`${axis} drive`} choices={DRIVES} value={shown[field]} onPick={pick(field)} onReturnFocus={onReturnFocus} />
            </div>
          ))}
          {mill ? <Cards label="How stiff is the frame?" choices={FRAMES} value={shown.rigidity} onPick={pick("rigidity")} /> : null}
        </>
      );
    }
    if (current === "limits") {
      return (
        <>
          {words("Does it have limit switches?", LIMITS, "limit_switches")}
          {view.fields.length > 0 ? (
            <div className="mt-3">
              {view.fields.map((f) => (
                <div key={f.key} className="flex h-8 items-center gap-2">
                  <span className="text-sm text-[var(--toolbar-icon)]">{f.name}</span>
                  <span className="text-[11px] text-[var(--panel-muted-fg)]">{f.key}</span>
                  <span className="ml-auto">
                    <EntryField
                      label={f.unit ? `${f.name}, ${f.unit}` : f.name}
                      shown={f.value}
                      mixed={false}
                      suffix={f.unit || undefined}
                      width={112}
                      messages={{ e: "Not a valid number" }}
                      onReturnFocus={onReturnFocus}
                      commitOnBlur
                      inputMode="decimal"
                      onSubmit={(text) => (commands.edit(f.key, text.replace(/,/g, "")) === "" ? "committed" : "invalid:e")}
                    />
                  </span>
                </div>
              ))}
            </div>
          ) : null}
        </>
      );
    }
    return null;
  };

  const stopOn = testRun.moving || (testRun.view?.stop ?? false) || controls.entry.status?.state.name === "Jogging";
  const first = view.rows.find((r) => r.mark !== "your_value" && r.changed)?.key ?? null;
  const writeCause = view.write.cause;
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div
        role="region"
        aria-label="Machine setup"
        tabIndex={0}
        className="min-h-0 flex-1 overflow-y-auto px-3 py-2 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)]"
      >
        <ol aria-label="Setup steps" className="flex flex-col gap-3">
          {STEPS.map((stepId, i) => {
            const title = STEP_TITLES[stepId];
            if (i < step) {
              const summary = stepSummary(stepId, mill, draft);
              return (
                <li key={stepId}>
                  <button
                    type="button"
                    aria-label={`${title}: ${summary.replaceAll(" · ", ", ")}. Change`}
                    className="flex w-full items-start gap-2 rounded-[5px] text-left outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
                    onClick={() => setStep(i)}
                  >
                    <CircleCheck size={20} strokeWidth={1.5} aria-hidden className="shrink-0 text-[var(--toolbar-icon)]" />
                    <span className="min-w-0">
                      <span className="block text-sm text-[var(--toolbar-icon)]">{title}</span>
                      <span className="block text-xs text-[var(--panel-muted-fg)]">{summary}</span>
                    </span>
                  </button>
                </li>
              );
            }
            if (i > step) {
              return (
                <li key={stepId} className="flex items-center gap-2 text-[var(--panel-muted-fg)]">
                  <span aria-hidden className="flex size-5 shrink-0 items-center justify-center rounded-full border border-current text-[11px]">
                    {i + 1}
                  </span>
                  <span className="text-sm">{title}</span>
                </li>
              );
            }
            return (
              <li key={stepId} aria-current="step">
                <div className="flex items-center gap-2">
                  <span aria-hidden className="flex size-5 shrink-0 items-center justify-center rounded-full bg-[var(--editor-accent)] text-[11px] text-white">
                    {i + 1}
                  </span>
                  <h3 className="text-sm font-semibold text-[var(--toolbar-icon)]">{title}</h3>
                </div>
                <div ref={body} className="ml-7">
                  {stepId === "values" ? (
                    <div className="mt-1">
                      <p className="text-sm text-[var(--toolbar-icon)]">{view.class_line}</p>
                      {view.notes.map((n) => (
                        <p key={n} className="mt-1 text-xs text-[var(--panel-muted-fg)]">
                          {n}
                        </p>
                      ))}
                      {view.rows.length === 0 ? (
                        <p className="mt-2 text-sm text-[var(--panel-muted-fg)]">Nothing to change.</p>
                      ) : (
                        <ul aria-label="Proposed settings" className="mt-2">
                          <li aria-hidden className="flex h-5 items-center gap-1 text-[11px] text-[var(--panel-muted-fg)]">
                            <span className="ml-auto">Was</span>
                            <span className={narrow ? "w-[120px]" : "w-[152px]"}>Proposed</span>
                            <span className="w-6" />
                          </li>
                          {view.rows.map((r) => (
                            <ProposalRow key={r.key} row={r} narrow={narrow} commands={commands} />
                          ))}
                        </ul>
                      )}
                      <div className="mt-3 flex items-center gap-2">
                        <Button
                          ref={write}
                          icon={Upload}
                          variant={view.write_count > 0 ? "primary" : "secondary"}
                          busy={view.write.busy}
                          aria-label={writeName(view.write_count)}
                          aria-disabled={view.write.enabled ? undefined : true}
                          aria-description={writeCause ?? undefined}
                          onClick={() => {
                            if (view.write.enabled && !view.write.busy) void io.write("setup");
                          }}
                        >
                          {view.write_count > 0 ? `Write ${view.write_count}` : "Write"}
                        </Button>
                        <Button
                          icon={SlidersHorizontal}
                          aria-label="Show in Settings"
                          onClick={(event) => onShowInSettings(first, event.detail === 0)}
                        >
                          Show in Settings
                        </Button>
                        <Button
                          icon={ArrowRight}
                          onClick={(event) => {
                            byKey.current = event.detail === 0;
                            setStep(step + 1);
                          }}
                        >
                          Next
                        </Button>
                      </div>
                      {view.failure ? (
                        <div className="mt-2">
                          <AlertLine>{view.failure}</AlertLine>
                        </div>
                      ) : null}
                    </div>
                  ) : stepId === "test" ? (
                    <TestRunStep run={testRun} commands={commands} narrow={narrow} onShowInSettings={onShowInSettings} onReturnFocus={onReturnFocus} />
                  ) : (
                    <>
                      {questions(stepId)}
                      <div className="mt-3 flex items-center gap-2">
                        <Button
                          variant="primary"
                          icon={ArrowRight}
                          aria-disabled={stepAnswered(stepId, mill, shown) ? undefined : true}
                          aria-description={stepAnswered(stepId, mill, shown) ? undefined : "Not everything answered"}
                          onClick={(event) => {
                            if (stepAnswered(stepId, mill, shown)) pressNext(event);
                          }}
                        >
                          Next
                        </Button>
                        <Button icon={CircleHelp} onClick={pressUnknown}>
                          I don&apos;t know
                        </Button>
                      </div>
                    </>
                  )}
                </div>
              </li>
            );
          })}
        </ol>
      </div>
      <footer className={`flex h-8 shrink-0 items-center justify-between border-t px-3 text-xs text-[var(--panel-muted-fg)] ${EDGE}`}>
        <span>{STEPS[step] === "test" ? runFooter(stepFooter(step), testRun.view) : stepFooter(step)}</span>
        {STEPS[step] === "test" ? (
          <Button
            variant="destructive"
            size="bar"
            icon={Square}
            aria-disabled={stopOn ? undefined : true}
            aria-description={stopOn ? undefined : "Nothing to stop"}
            onClick={() => {
              if (stopOn) testRun.stop();
            }}
          >
            Stop
          </Button>
        ) : null}
      </footer>
    </div>
  );
}
