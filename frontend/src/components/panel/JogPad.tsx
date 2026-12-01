import { ChevronDown, ChevronLeft, ChevronRight, ChevronUp, LocateFixed, Target } from "lucide-react";
import { type KeyboardEvent, type PointerEvent, type ReactNode, useCallback, useEffect, useRef, useState } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH, ICON_BUTTON } from "@/components/workbench/machineStyles";
import { type FocusPointToggle, focusMode, useFocusPoint } from "@/hooks/useFocusPoint";
import { type FramePage } from "@/hooks/useFramePage";
import { type MachineControlsModel } from "@/hooks/useMachineControls";
import { FOCUS_POINT } from "@/lib/focusPoint";
import {
  type Arrow,
  type Corner,
  type JogFamily,
  type JogStep,
  type PadKey,
  type PressEffect,
  type PressEvent,
  type PressState,
  ARROWS,
  HOLD_AFTER_MS,
  IDLE,
  KEEP_EVERY_MS,
  focusAfter,
  keyPress,
  padFocusAfter,
  padRequest,
  press,
  stepsOf,
} from "@/lib/jog";
import { jogCause, positionReadout, setOriginCause } from "@/lib/machineControls";
import { userOriginWords } from "@/lib/outputView";

const GLYPHS: Record<Arrow, ReactNode> = {
  up: <ChevronUp {...GLYPH} />,
  down: <ChevronDown {...GLYPH} />,
  left: <ChevronLeft {...GLYPH} />,
  right: <ChevronRight {...GLYPH} />,
};

/** Where each arrow sits in the 3 x 3 grid. */
const CELLS: Record<Arrow, string> = {
  up: "col-start-2 row-start-1",
  left: "col-start-1 row-start-2",
  right: "col-start-3 row-start-2",
  down: "col-start-2 row-start-3",
};

const PRESSED = "bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)] hover:bg-[var(--toolbar-icon-active-bg)]";
const OFF = "aria-disabled:opacity-40 aria-disabled:hover:bg-transparent";

interface Props {
  /** The id the Jog toggle's `aria-controls` names. */
  id: string;
  model: MachineControlsModel;
  corner: Corner;
  step: JogStep;
  onStep: (step: JogStep) => void;
  /** Set origin here: stores the work position `(x, y)` mm on the page; whether it changed. */
  onSetOrigin: (x: number, y: number) => boolean;
  /** The active page's frame and focus API: the Focus point mode maps presses with it. */
  frame: FramePage;
  /** A CNC page's pad (`specs/0161` 96, 97): Zero X Y in the centre, the Z column, no Focus
   * point; the laser's otherwise. */
  family?: JogFamily;
}

/** One arrow press at a time: which arrow, its reducer state, and what started it. */
interface Active {
  arrow: PadKey;
  state: PressState;
  source: "pointer" | "space";
  /** The pointer of a pointer press: the ends of other pointers are not this press's end. */
  pointerId: number | null;
  /** The host took the hold; its keep-alives run. */
  holding: boolean;
  timeout: ReturnType<typeof setTimeout> | undefined;
  interval: ReturnType<typeof setInterval> | undefined;
}

/**
 * The jog pad (`specs/0118-machine-control` slice 2a, UX notes W16 to W27): four arrows by screen
 * direction named by the machine axis they drive, and the step pick. A press released within
 * 300 ms is one step, a press held past it moves the head until the release, kept alive every
 * 100 ms from here; the connector stops a hold whose keep-alive is late.
 */
export function JogPad({ id, model, corner, step, onStep, onSetOrigin, frame, family = "full" }: Props) {
  const cnc = family === "cnc";
  const [pressed, setPressed] = useState<PadKey | null>(null);
  // A jog of this pad keeps the Focus point mode on until the connector leaves Jogging (W56).
  const [jogged, setJogged] = useState(false);
  const jogging = model.entry.status?.state.name === "Jogging";
  const [wasJogging, setWasJogging] = useState(jogging);
  if (wasJogging !== jogging) {
    setWasJogging(jogging);
    if (!jogging && pressed === null) setJogged(false);
  }
  const focus = useFocusPoint(model, frame, jogged || pressed !== null);
  const [rover, setRover] = useState<PadKey>("up");
  const active = useRef<Active | null>(null);
  const buttons = useRef<Partial<Record<PadKey, HTMLButtonElement | null>>>({});
  const jog = model.jog;
  const cause = jogCause(model.entry, pressed !== null);
  const enabled = cause === null;
  // The latest values for the timers, which outlive a render.
  const latest = useRef({ jog, corner, step });
  useEffect(() => {
    latest.current = { jog, corner, step };
  });

  const stop = useCallback(() => {
    const now = active.current;
    if (now === null) return;
    clearTimeout(now.timeout);
    clearInterval(now.interval);
    active.current = null;
    setPressed(null);
  }, []);

  const dispatch = useCallback(
    function dispatch(event: PressEvent) {
      const now = active.current;
      if (now === null) return;
      const [next, effect]: [PressState, PressEffect] = press(now.state, event);
      now.state = next;
      const request = padRequest(latest.current.corner, now.arrow, latest.current.step);
      if (effect === "step") latest.current.jog.step(request);
      if (effect === "keep") {
        void latest.current.jog.keep().then((lives) => {
          if (!lives && active.current === now) dispatch({ kind: "end" });
        });
      }
      if (effect === "hold") {
        void latest.current.jog.hold(request).then((took) => {
          if (active.current !== now) {
            // Released before the host answered: close what it opened.
            if (took) latest.current.jog.release();
            return;
          }
          if (!took) {
            dispatch({ kind: "end" });
            return;
          }
          now.holding = true;
          now.interval = setInterval(() => dispatch({ kind: "tick", at: performance.now() }), KEEP_EVERY_MS);
        });
      }
      if (effect === "release") {
        if (now.holding) latest.current.jog.release();
      }
      if (next.phase === "idle") stop();
    },
    [stop],
  );

  const begin = useCallback(
    (arrow: PadKey, source: "pointer" | "space", at: number, pointerId: number | null = null) => {
      // Only the first press counts; other pointers on the pad are ignored while one holds.
      if (active.current !== null || !enabled) return false;
      const now: Active = { arrow, state: IDLE, source, pointerId, holding: false, timeout: undefined, interval: undefined };
      active.current = now;
      setPressed(arrow);
      setJogged(true);
      dispatch({ kind: "down", at });
      now.timeout = setTimeout(() => dispatch({ kind: "tick", at: performance.now() }), HOLD_AFTER_MS);
      return true;
    },
    [dispatch, enabled],
  );

  // Every end of a hold the pad can see: the window, the tab, the pad going away, a state that
  // no longer allows it.
  useEffect(() => {
    const end = () => dispatch({ kind: "end" });
    const hidden = () => {
      if (document.hidden) end();
    };
    window.addEventListener("blur", end);
    document.addEventListener("visibilitychange", hidden);
    return () => {
      window.removeEventListener("blur", end);
      document.removeEventListener("visibilitychange", hidden);
      end();
    };
  }, [dispatch]);
  useEffect(() => {
    if (!enabled && active.current === null) return;
    if (!enabled && model.entry.status?.state.name !== "Jogging") dispatch({ kind: "end" });
  }, [enabled, dispatch, model.entry.status?.state.name]);

  const onPointerDown = (arrow: PadKey) => (event: PointerEvent<HTMLButtonElement>) => {
    if (event.button !== 0 || !event.isPrimary) return;
    event.preventDefault();
    if (begin(arrow, "pointer", event.timeStamp, event.pointerId)) event.currentTarget.setPointerCapture(event.pointerId);
  };
  // Up, cancel and lost capture end the press only for the pointer that started it.
  const onPointerEnd = (event: PointerEvent<HTMLButtonElement>) => {
    if (active.current?.pointerId === event.pointerId) dispatch({ kind: "end" });
  };
  // The pointer leaving the button's box ends the hold (W21); a captured pointer sends no leave.
  const onPointerMove = (event: PointerEvent<HTMLButtonElement>) => {
    if (active.current?.pointerId !== event.pointerId) return;
    const box = event.currentTarget.getBoundingClientRect();
    const inside = event.clientX >= box.left && event.clientX <= box.right && event.clientY >= box.top && event.clientY <= box.bottom;
    if (!inside) dispatch({ kind: "end" });
  };
  const onKeyDown = (arrow: PadKey) => (event: KeyboardEvent<HTMLButtonElement>) => {
    const moved = cnc ? padFocusAfter(arrow, event.key) : isArrow(arrow) ? focusAfter(arrow, event.key) : null;
    if (moved !== null) {
      // The arrow keys move the focus and never the head.
      event.preventDefault();
      setRover(moved);
      buttons.current[moved]?.focus();
      return;
    }
    if (event.key === "Escape" || event.key === "Tab") {
      dispatch({ kind: "end" });
      return;
    }
    const key = keyPress(event.key, event.repeat);
    if (key === null) {
      if (event.key === " " || event.key === "Enter") event.preventDefault();
      return;
    }
    event.preventDefault();
    if (key === "enter") {
      if (enabled) {
        setJogged(true);
        jog.step(padRequest(corner, arrow, step));
      }
    } else {
      begin(arrow, "space", event.timeStamp);
    }
  };
  const onKeyUp = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (event.key === " " && active.current?.source === "space") dispatch({ kind: "end" });
  };

  const jogButton = (key: PadKey, name: string, glyph: ReactNode, cell: string) => {
    const causeId = `${id}-${key}-cause`;
    return (
      <div key={key} className={cell}>
        <Tooltip
          side="top"
          content={
            cause === null ? (
              name
            ) : (
              <>
                <div>{name}</div>
                <div className="text-muted-foreground">{cause}</div>
              </>
            )
          }
        >
          <button
            type="button"
            ref={(node) => {
              buttons.current[key] = node;
            }}
            aria-label={JOG_NAMES[name] ?? name}
            aria-disabled={!enabled}
            aria-describedby={cause === null ? undefined : causeId}
            tabIndex={rover === key ? 0 : -1}
            className={`${ICON_BUTTON} ${OFF} ${pressed === key ? PRESSED : ""} [-webkit-touch-callout:none]`}
            onFocus={() => setRover(key)}
            onPointerDown={onPointerDown(key)}
            onPointerMove={onPointerMove}
            onPointerUp={onPointerEnd}
            onPointerCancel={onPointerEnd}
            onLostPointerCapture={onPointerEnd}
            onContextMenu={(event) => event.preventDefault()}
            onBlur={() => dispatch({ kind: "end" })}
            onKeyDown={onKeyDown(key)}
            onKeyUp={onKeyUp}
          >
            {glyph}
          </button>
        </Tooltip>
        {cause === null ? null : (
          <span id={causeId} className="sr-only">
            {cause}
          </span>
        )}
      </div>
    );
  };

  const arrows: Arrow[] = ["up", "left", "right", "down"];
  const readout = cnc ? positionReadout(model.entry.status) : null;
  return (
    <div
      id={id}
      role="group"
      aria-label="Jog"
      className={`flex select-none [touch-action:none] ${cnc ? "flex-col gap-3" : "flex-wrap items-start gap-3"}`}
      onKeyDown={(event) => {
        // Escape in the pad ends the Focus point mode, one step per press (W64).
        if (event.key === "Escape" && focusMode.get()) {
          event.stopPropagation();
          focusMode.end();
        }
      }}
    >
      <div className="flex items-start gap-1">
        <div className="grid grid-cols-[repeat(3,28px)] grid-rows-[repeat(3,28px)] gap-1 pointer-coarse:grid-cols-[repeat(3,36px)] pointer-coarse:grid-rows-[repeat(3,36px)]">
          {arrows.map((arrow) => jogButton(arrow, ARROWS[corner][arrow].name, GLYPHS[arrow], CELLS[arrow]))}
          {cnc ? (
            <ZeroButton id={id} axes="xy" cause={cause} onZero={() => jog.zero("xy")} />
          ) : (
            <SetOriginHere id={id} model={model} onSetOrigin={onSetOrigin} />
          )}
          {cnc ? null : <FocusPointButton id={id} focus={focus} />}
        </div>
        {cnc ? (
          // The Z column, 4 px right of the cross, level with its rows (`specs/0161` UX 23.2).
          <div className="grid grid-rows-[repeat(3,28px)] gap-1 pointer-coarse:grid-rows-[repeat(3,36px)]">
            {jogButton("zplus", "Z+", <span className="text-xs font-semibold">Z+</span>, "row-start-1")}
            <ZeroButton id={id} axes="z" cause={cause} onZero={() => jog.zero("z")} />
            {jogButton("zminus", "Z\u2212", <span className="text-xs font-semibold">{"Z\u2212"}</span>, "row-start-3")}
          </div>
        ) : null}
      </div>
      <StepPick step={step} steps={stepsOf(family)} onStep={onStep} homed={model.entry.status?.homed === true} />
      {readout !== null ? <p className="text-xs tabular-nums text-[var(--toolbar-icon)]">{readout}</p> : null}
    </div>
  );
}

/** The accessible names of the Z column's text buttons (`specs/0161` UX 23.2, N42). */
const JOG_NAMES: Record<string, string> = { "Z+": "Z plus", "Z\u2212": "Z minus" };

function isArrow(key: PadKey): key is Arrow {
  return key !== "zplus" && key !== "zminus";
}

/** Zero Z's glyph on the 16 grid: a tool meeting the surface (`specs/0161` UX 23.2). */
function ZeroZGlyph() {
  return (
    <svg width={16} height={16} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={1.5} strokeLinecap="round" aria-hidden>
      <path d="M2 12H14M8 3V12" />
    </svg>
  );
}

/**
 * Zero X Y in the cross's centre (`LocateFixed`, the slot of the laser's Set origin here) or Zero Z
 * in the Z column's middle cell (`specs/0161` criterion 97, UX 23.2): its own Tab stop, one
 * command per press, no notice; greyed with the arrows' cause. The new work position is said once.
 */
function ZeroButton({ id, axes, cause, onZero }: { id: string; axes: "xy" | "z"; cause: string | null; onZero: () => void }) {
  const name = axes === "xy" ? "Zero X Y" : "Zero Z";
  const causeId = `${id}-zero-${axes}-cause`;
  const press = () => {
    if (cause === null) onZero();
  };
  return (
    <div className={axes === "xy" ? "col-start-2 row-start-2" : "row-start-2"}>
      <Tooltip
        side="top"
        content={
          cause === null ? (
            name
          ) : (
            <>
              <div>{name}</div>
              <div className="text-muted-foreground">{cause}</div>
            </>
          )
        }
      >
        <button
          type="button"
          data-zero={axes}
          aria-label={name}
          aria-disabled={cause !== null}
          aria-describedby={cause === null ? undefined : causeId}
          className={`${ICON_BUTTON} ${OFF}`}
          onClick={press}
          onKeyDown={(event) => {
            // One press on key down; a held key repeats nothing.
            if (event.key !== "Enter" && event.key !== " ") return;
            event.preventDefault();
            if (!event.repeat) press();
          }}
        >
          {axes === "xy" ? <LocateFixed {...GLYPH} /> : <ZeroZGlyph />}
        </button>
      </Tooltip>
      {cause === null ? null : (
        <span id={causeId} className="sr-only">
          {cause}
        </span>
      )}
    </div>
  );
}

/**
 * Set origin here in the cross's centre cell (`specs/0118` W39 to W41, W51): its own Tab stop after
 * the arrows, outside their roving. A press stores the head's work position as the page's user
 * origin and sends nothing to the controller; the point is said once.
 */
function SetOriginHere({ id, model, onSetOrigin }: Pick<Props, "id" | "model" | "onSetOrigin">) {
  // `n` toggles a trailing no-break space, so the same point stored again is said again.
  const [said, setSaid] = useState({ text: "", n: 0 });
  const cause = setOriginCause(model.entry);
  const causeId = `${id}-origin-cause`;
  const press = () => {
    const position = model.entry.status?.position;
    if (cause !== null || position === null || position === undefined) return;
    const [x, y] = position;
    if (onSetOrigin(x, y)) setSaid((was) => ({ text: userOriginWords(x, y), n: was.n + 1 }));
  };
  return (
    <div className="col-start-2 row-start-2">
      <Tooltip
        side="top"
        content={
          cause === null ? (
            "Set origin here"
          ) : (
            <>
              <div>Set origin here</div>
              <div className="text-muted-foreground">{cause}</div>
            </>
          )
        }
      >
        <button
          type="button"
          data-set-origin
          aria-label="Set origin here"
          aria-disabled={cause !== null}
          aria-describedby={cause === null ? undefined : causeId}
          className={`${ICON_BUTTON} ${OFF}`}
          onClick={press}
          onKeyDown={(event) => {
            // One press on key down; a held key repeats nothing.
            if (event.key !== "Enter" && event.key !== " ") return;
            event.preventDefault();
            if (!event.repeat) press();
          }}
        >
          <LocateFixed {...GLYPH} />
        </button>
      </Tooltip>
      {cause === null ? null : (
        <span id={causeId} className="sr-only">
          {cause}
        </span>
      )}
      <span role="status" aria-atomic="true" className="sr-only">
        {said.n % 2 === 1 ? `${said.text}\u00a0` : said.text}
      </span>
    </div>
  );
}

/**
 * The Focus point toggle in the cross's top-left corner cell (`specs/0118` W53, W54, W64): its own
 * Tab stop after Set origin here; on, a press on the canvas moves the head to that point. Greyed
 * with its cause in the tooltip's second line; Enter or Space toggles on key down.
 */
function FocusPointButton({ id, focus }: { id: string; focus: FocusPointToggle }) {
  const causeId = `${id}-focus-cause`;
  const { on, cause, toggle } = focus;
  return (
    <div className="col-start-1 row-start-1">
      <Tooltip
        side="top"
        content={
          cause === null ? (
            FOCUS_POINT
          ) : (
            <>
              <div>{FOCUS_POINT}</div>
              <div className="text-muted-foreground">{cause}</div>
            </>
          )
        }
      >
        <button
          type="button"
          data-focus-point
          aria-label={FOCUS_POINT}
          aria-pressed={on && cause === null}
          aria-disabled={cause !== null}
          aria-describedby={cause === null ? undefined : causeId}
          className={`${ICON_BUTTON} ${OFF} ${on ? PRESSED : ""}`}
          onClick={toggle}
          onKeyDown={(event) => {
            if (event.key !== "Enter" && event.key !== " ") return;
            event.preventDefault();
            if (!event.repeat) toggle();
          }}
        >
          <Target {...GLYPH} />
        </button>
      </Tooltip>
      {cause === null ? null : (
        <span id={causeId} className="sr-only">
          {cause}
        </span>
      )}
    </div>
  );
}

/** The step pick, a four-segment pill named "Step" (UX notes W17), and the state label "Not homed". */
function StepPick({
  step,
  steps,
  onStep,
  homed,
}: {
  step: JogStep;
  steps: readonly JogStep[];
  onStep: (step: JogStep) => void;
  homed: boolean;
}) {
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const move = (event: KeyboardEvent, at: number) => {
    const to = event.key === "ArrowLeft" ? at - 1 : event.key === "ArrowRight" ? at + 1 : null;
    if (to === null || to < 0 || to >= steps.length) return;
    event.preventDefault();
    onStep(steps[to]);
    refs.current[to]?.focus();
  };
  return (
    <div className="flex flex-col gap-1">
      <span className="text-xs text-[var(--panel-muted-fg)]">Step (mm)</span>
      <div role="radiogroup" aria-label="Step" className="flex overflow-hidden rounded-[5px] border border-[var(--field-border)]">
        {steps.map((value, at) => (
          <button
            key={value}
            type="button"
            role="radio"
            aria-checked={step === value}
            aria-label={`${value} mm`}
            tabIndex={step === value ? 0 : -1}
            ref={(node) => {
              refs.current[at] = node;
            }}
            className={`h-7 min-w-7 px-1.5 text-xs tabular-nums outline-none pointer-coarse:h-9 pointer-coarse:min-w-9 focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${
              step === value
                ? "bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)]"
                : "text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"
            }`}
            onClick={() => onStep(value)}
            onKeyDown={(event) => move(event, at)}
          >
            {value}
          </button>
        ))}
      </div>
      {homed ? null : <span className="text-xs text-[var(--panel-muted-fg)]">Not homed</span>}
    </div>
  );
}
