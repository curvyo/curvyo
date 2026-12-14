// The Tool change pane (`specs/3q0n` slice 9, ADR qyhc decision 5, `ux-notes.md` 13): the canvas
// area's side pane of kind `tool-change`: header, check lines, the top view and the step list
// side by side, footer with Stop. Read-only except a pending You row's button, Retry and Stop;
// a member sees it and presses nothing. It never says what the controller did not report.
import { ArrowUpToLine, Check, CircleDashed, LoaderCircle, Maximize2, Minimize2, Play, RotateCcw, Square, TriangleAlert, X } from "lucide-react";
import { useEffect, useState, useSyncExternalStore } from "react";

import { ToolChangePlan } from "@/components/toolChange/ToolChangePlan";
import { Button } from "@/components/ui/button";
import { GLYPH, iconButtonClass } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { SMALL } from "@/components/workbench/machineStyles";
import type { PaneLayout } from "@/lib/fontPreviewLayout";
import { retryable } from "@/lib/toolChange";
import {
  TOOL_CHANGE_PANE_ID,
  TOOL_CHANGE_TOGGLE_ID,
  type StepState,
  type ToolChangeView,
  changeGuide,
  closeToolChange,
  currentStep,
  footerText,
  playHead,
  playStates,
  stepStates,
  stoppedLine,
  stoppedText,
  subscribeToolChangeLive,
  toolChangeLive,
} from "@/lib/toolChangePane";
import { cnc_tool_change_failure_json } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** From this pane width the plan and the steps stand side by side. */
const WIDE_PX = 640;

function failureLines(failure: unknown): string[] {
  try {
    return JSON.parse(cnc_tool_change_failure_json(JSON.stringify(failure))) as string[];
  } catch {
    return [];
  }
}

function Lead({ state, current, actor }: { state: StepState; current: boolean; actor: string }) {
  if (state === "failed") return <TriangleAlert {...SMALL} size={16} className="text-[var(--destructive)]" />;
  if (state === "done") return <Check {...SMALL} size={16} className="text-[var(--toolbar-icon)]" />;
  if (state === "controller") return <CircleDashed {...SMALL} size={16} className="text-[var(--panel-muted-fg)]" />;
  if (!current) return <span aria-hidden className="size-2 rounded-full border border-[var(--panel-muted-fg)]" />;
  if (actor === "you") return <span aria-hidden className="size-2 rounded-full bg-[var(--editor-accent)]" />;
  return <LoaderCircle {...SMALL} size={16} className="text-[var(--toolbar-icon)] motion-safe:animate-spin" />;
}

const CHIP = { automatic: "Automatic", you: "You", controller: "Controller" } as const;
/** The accessible names of the chips: "Controller does this", "You confirm" (S9-C14). */
const CHIP_NAME = { automatic: "Automatic", you: "You confirm", controller: "Controller does this" } as const;

/** One step of the played route per this long (S9-C17: Toolpath Play drives the pane). */
const PLAY_STEP_MS = 700;

/** Whether a key press happens in a field, where Escape belongs to the field (UX 13.10). */
function inField(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return el !== null && (["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName) || el.isContentEditable);
}

/** The step the played route stands at: it advances once per step while Toolpath Play stands at
 * the change, and starts over when it comes to another one. */
function usePlayed(playing: number | null, steps: number): number {
  const [state, setState] = useState<{ of: number | null; at: number }>({ of: playing, at: 0 });
  useEffect(() => {
    if (playing === null) return undefined;
    const timer = setInterval(
      () => setState((s) => (s.of === playing ? { of: playing, at: Math.min(s.at + 1, steps) } : { of: playing, at: 1 })),
      PLAY_STEP_MS,
    );
    return () => clearInterval(timer);
  }, [playing, steps]);
  return state.of === playing ? state.at : 0;
}

export function ToolChangePane({
  view,
  playing,
  onRaise,
  layout,
  onSwitchView,
  onReturnFocus,
}: {
  view: ToolChangeView | null;
  /** The change Toolpath Play stands at; `null` when it does not. */
  playing: number | null;
  onRaise: () => void;
  layout: PaneLayout;
  onSwitchView: () => void;
  onReturnFocus: () => void;
}) {
  const live = useSyncExternalStore(subscribeToolChangeLive, toolChangeLive, toolChangeLive);
  const FullGlyph = layout.full ? Minimize2 : Maximize2;
  const close = () => {
    const inside = document.getElementById(TOOL_CHANGE_PANE_ID)?.contains(document.activeElement) ?? false;
    closeToolChange();
    if (!inside) return;
    const toggle = document.getElementById(TOOL_CHANGE_TOGGLE_ID);
    if (toggle) toggle.focus();
    else onReturnFocus();
  };
  const guide = changeGuide(live?.view ?? null);
  const stopped = guide === null ? (live?.stopped ?? null) : null;
  // Toolpath Play drives the pane only while no controller runs a change (S9-C17).
  const playedChange = guide === null && stopped === null ? playing : null;
  const played = usePlayed(playedChange, view?.steps.length ?? 0);
  const running = guide !== null;
  const states = view ? (playedChange !== null ? playStates(view, played) : stepStates(view, guide)) : [];
  const current = playedChange !== null ? (played < states.length ? played : -1) : currentStep(states, running);
  const owner = live?.owner ?? false;
  // Without a connector there is only the maker; a connected member presses nothing (S9-C18).
  const mayRaise = live === null || live.owner;
  // Escape closes the pane when the focus is not in a field; it never sends Stop (UX 13.10).
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || inField(event.target)) return;
      event.preventDefault();
      close();
    };
    // As the font preview: once the canvas, a text edit or a control had nothing of its own to cancel.
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
  const wide = layout.full || layout.width >= WIDE_PX;
  const legState = (number: number): StepState | "current" => {
    const at = view?.steps.findIndex((s) => s.leg === number) ?? -1;
    if (at < 0) return "waiting";
    return at === current ? "current" : (states[at] ?? "waiting");
  };
  const failure = guide?.failure ? failureLines(guide.failure) : [];
  const source = playedChange !== null ? "Toolpath Play" : running || stopped !== null ? "Live from the controller" : "Configured";
  const liveHead: [number, number] | null = live?.position && running ? [live.position[0], live.position[1]] : null;
  const stopHead: [number, number] | null = stopped?.mpos ? [stopped.mpos[0], stopped.mpos[1]] : null;
  const head = playedChange !== null && view ? playHead(view, played) : (liveHead ?? stopHead);
  return (
    <section id={TOOL_CHANGE_PANE_ID} role="region" aria-label="Tool change view" className="flex min-h-0 flex-1 flex-col">
      <header className="flex h-11 shrink-0 items-center gap-2 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--panel-bg)] p-2">
        <span className="text-sm font-semibold text-[var(--toolbar-icon)]">Tool change</span>
        <span className="min-w-0 flex-1 truncate text-xs text-[var(--panel-muted-fg)]">{view?.subject ?? ""}</span>
        {layout.canSplit ? (
          <Tooltip side="bottom" content={layout.full ? "Split view" : "Full view"}>
            <button type="button" aria-label={layout.full ? "Split view" : "Full view"} className={iconButtonClass()} onClick={onSwitchView}>
              <FullGlyph {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        ) : null}
        <Tooltip side="bottom" content="Close tool change view">
          <button type="button" aria-label="Close tool change view" className={iconButtonClass()} onClick={close}>
            <X {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
      </header>
      {view === null ? null : (
        <>
          <ul aria-label="Route check" className="m-0 flex list-none flex-col gap-1 p-2 empty:hidden">
            {view.checks.map((line) => (
              <li
                key={line}
                className={`flex items-start gap-1 text-xs ${line.startsWith("Legs not checked") ? "text-[var(--panel-muted-fg)]" : "text-[var(--destructive)]"}`}
              >
                {line.startsWith("Legs not checked") ? null : <TriangleAlert {...SMALL} className="mt-0.5 shrink-0" />}
                <span>{line}</span>
              </li>
            ))}
          </ul>
          {view.raise_to !== null && mayRaise ? (
            <div className="px-2 pb-1">
              <Button
                variant="secondary"
                size="bar"
                icon={ArrowUpToLine}
                aria-label={`Raise safe Z of this change to ${view.raise_to.toFixed(3).replace("-", "−")}`}
                onClick={onRaise}
              >
                Raise safe Z
              </Button>
            </div>
          ) : null}
          <div className={`flex min-h-0 flex-1 gap-3 overflow-auto p-2 ${wide ? "flex-row" : "flex-col"}`}>
            <div className={wide ? "w-1/2 shrink-0" : ""}>
              <ToolChangePlan view={view} legState={legState} head={head} />
            </div>
            <div className="min-w-0 flex-1">
              <ol aria-label="Tool change steps" className="m-0 flex list-none flex-col gap-1 p-0">
                {view.steps.map((step, i) => {
                  const state = states[i] ?? "waiting";
                  const isCurrent = i === current;
                  const press =
                    isCurrent && owner && step.actor === "you" && step.row !== null && (guide?.offered ?? false) && state === "waiting";
                  const name = step.leg === null ? step.label : `Leg ${step.leg}, ${step.label}`;
                  return (
                    <li
                      key={`${step.label}-${i}`}
                      data-state={state}
                      aria-current={isCurrent ? "step" : undefined}
                      className={`flex flex-col px-1 ${isCurrent ? "bg-[var(--value-fill)]" : ""}`}
                    >
                      <div className="flex items-center gap-2 text-sm text-[var(--toolbar-icon)]">
                        <span className="flex w-5 shrink-0 justify-center">
                          <Lead state={state} current={isCurrent} actor={step.actor} />
                        </span>
                        {step.leg === null ? null : (
                          <span aria-hidden className="flex size-4 shrink-0 items-center justify-center rounded-full border border-[var(--editor-accent)] text-[11px]">
                            {step.leg}
                          </span>
                        )}
                        <span className={state === "failed" ? "text-[var(--destructive)]" : ""}>{step.label}</span>
                        <span className="grow" />
                        <span
                          aria-label={CHIP_NAME[step.actor]}
                          className={`rounded border px-1.5 text-[11px] ${step.actor === "you" ? "border-[var(--toolbar-icon)] font-semibold" : "border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)] text-[var(--panel-muted-fg)]"}`}
                        >
                          {CHIP[step.actor]}
                        </span>
                        <span className="sr-only">{`${name}, ${step.actor === "controller" ? "configured" : state}${isCurrent ? ", current" : ""}`}</span>
                      </div>
                      {press ? (
                        <div className="pl-7">
                          <Button
                            variant="primary"
                            size="bar"
                            icon={Play}
                            className="mt-1 self-start"
                            aria-label={`Confirm: ${step.label}, and continue`}
                            aria-disabled={!(live?.idle ?? false)}
                            onClick={() => {
                              if (live?.idle && step.row) live.confirm(step.row);
                            }}
                          >
                            Confirm and continue
                          </Button>
                        </div>
                      ) : null}
                      {isCurrent && !owner && step.actor === "you" && (guide?.offered ?? false) ? (
                        <span className="pl-7 text-[11px] text-[var(--panel-muted-fg)]">Waiting for an owner</span>
                      ) : null}
                    </li>
                  );
                })}
              </ol>
              {stopped !== null && failure.length === 0 ? (
                <p className="mt-2 flex items-start gap-1 text-xs text-[var(--destructive)]" data-stopped>
                  <TriangleAlert {...SMALL} className="mt-0.5 shrink-0" />
                  <span>{stoppedLine(view, stopped)}</span>
                </p>
              ) : null}
              {failure.length > 0 && guide ? (
                <div className="mt-2 flex flex-col gap-0.5 text-xs" data-changer-failure>
                  <p className="flex items-start gap-1 text-[var(--destructive)]">
                    <TriangleAlert {...SMALL} className="mt-0.5 shrink-0" />
                    <span>{failure[0]}</span>
                  </p>
                  {failure[1] ? <p className="text-[var(--panel-muted-fg)]">{failure[1]}</p> : null}
                  {owner && retryable(guide) ? (
                    <Button variant="secondary" size="bar" icon={RotateCcw} className="self-start" onClick={() => live?.retry()} aria-label="Retry">
                      Retry
                    </Button>
                  ) : null}
                </div>
              ) : null}
            </div>
          </div>
          <footer className="flex h-8 shrink-0 items-center gap-3 border-t border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] px-3 text-xs">
            <span className="text-[var(--toolbar-icon)]">{stopped !== null ? stoppedText(view, stopped) : footerText(view, current)}</span>
            <span className="min-w-0 flex-1 truncate text-[var(--panel-muted-fg)]">{source}</span>
            {live && owner ? (
              <Button
                variant="secondary"
                size="bar"
                icon={Square}
                aria-disabled={!live.stoppable}
                onClick={() => {
                  if (live.stoppable) live.stop();
                }}
              >
                {live.stoppable ? "Stop" : "Nothing to stop"}
              </Button>
            ) : null}
          </footer>
        </>
      )}
    </section>
  );
}
