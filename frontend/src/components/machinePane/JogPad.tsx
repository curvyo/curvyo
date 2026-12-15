import { ArrowDownToLine, ArrowUpToLine, ChevronDown, ChevronLeft, ChevronRight, ChevronUp } from "lucide-react";
import { type KeyboardEvent, type PointerEvent, type ReactNode, useCallback, useEffect, useRef, useState } from "react";

import { FocusPointButton, OFF, PAD_BUTTON, PAD_GLYPH, SetOriginHere, ZeroButton } from "@/components/machinePane/PadCells";
import { HELD } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { type PulseGate, focusMode, useFocusPoint } from "@/hooks/useFocusPoint";
import { type FramePage } from "@/hooks/useFramePage";
import { type JogDevices } from "@/hooks/useJogDevices";
import { type MachineControlsModel } from "@/hooks/useMachineControls";
import {
  type Arrow,
  type Corner,
  type JogFamily,
  type JogRequest,
  type PadKey,
  type PressEffect,
  type PressEvent,
  type PressState,
  ARROWS,
  DEFAULT_STEP,
  HOLD_AFTER_MS,
  IDLE,
  KEEP_EVERY_MS,
  focusAfter,
  keyPress,
  padFocusAfter,
  padRequest,
  press,
} from "@/lib/jog";
import { padKeyOf, wireKeyOf, wireKeyUpOf } from "@/lib/jogDevices";
import { jogCause, positionReadout } from "@/lib/machineControls";

const GLYPHS: Record<Arrow, ReactNode> = {
  up: <ChevronUp {...PAD_GLYPH} />,
  down: <ChevronDown {...PAD_GLYPH} />,
  left: <ChevronLeft {...PAD_GLYPH} />,
  right: <ChevronRight {...PAD_GLYPH} />,
};

/** Where each arrow sits in the 3 x 3 grid. */
const CELLS: Record<Arrow, string> = {
  up: "col-start-2 row-start-1",
  left: "col-start-1 row-start-2",
  right: "col-start-3 row-start-2",
  down: "col-start-2 row-start-3",
};

interface Props {
  /** The id the cells' cause descriptions hang from. */
  id: string;
  model: MachineControlsModel;
  corner: Corner;
  /** The request of a press, from the arrow's axis and way: the typed values the session
   * clamped, or the closed step on an older connector; `null` sends nothing (UX 6.4). */
  request: (base: JogRequest, rapid?: boolean) => JogRequest | null;
  /** Set origin here: stores the work position `(x, y)` mm on the page; whether it changed. */
  onSetOrigin: (x: number, y: number) => boolean;
  /** The active page's frame and focus API: the Focus point mode maps presses with it. */
  frame: FramePage;
  /** A CNC machine's pad (`specs/0161` 96, 97): Zero X Y in the centre, the Z column, no Focus
   * point; the laser's otherwise. */
  family: JogFamily;
  /** The Z column is drawn: always on a CNC machine, on a laser only with a motorised Z (S4-C9). */
  zColumn: boolean;
  /** Why the page-bound cells (Set origin here, Focus point) are greyed: the active page is not a
   * laser page of this machine. */
  pageCause: string | null;
  /** Asks the maker before a pulse (the safety checklist). */
  pulseGate?: PulseGate;
  /** The armed keyboard and gamepads (`specs/3q0n` slice 5): their presses are this pad's presses. */
  devices: JogDevices;
}

/** One arrow press at a time: which arrow, its reducer state, and what started it. */
interface Active {
  arrow: PadKey;
  state: PressState;
  source: "pointer" | "space" | "device";
  /** Ctrl was down at the pointer press: its step or hold goes at the rapid rate (S5-C15). */
  rapid: boolean;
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
export function JogPad({ id, model, corner, request, onSetOrigin, frame, family, zColumn, pageCause, pulseGate, devices }: Props) {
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
  const focus = useFocusPoint(model, frame, jogged || pressed !== null, pulseGate);
  const [rover, setRover] = useState<PadKey>("up");
  const active = useRef<Active | null>(null);
  const buttons = useRef<Partial<Record<PadKey, HTMLButtonElement | null>>>({});
  const jog = model.jog;
  const cause = jogCause(model.entry, pressed !== null);
  const enabled = cause === null;
  // The latest values for the timers, which outlive a render.
  const latest = useRef({ jog, corner, request });
  useEffect(() => {
    latest.current = { jog, corner, request };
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
      const asks = effect === "step" || effect === "hold";
      const sent = asks ? latest.current.request(padRequest(latest.current.corner, now.arrow, DEFAULT_STEP), now.rapid) : null;
      // A press the session refused sends nothing: a step is dropped, a hold ends at once.
      if (effect === "step" && sent !== null) latest.current.jog.step(sent);
      if (effect === "hold" && sent === null) dispatch({ kind: "end" });
      if (effect === "keep") {
        void latest.current.jog.keep().then((lives) => {
          if (!lives && active.current === now) dispatch({ kind: "end" });
        });
      }
      if (effect === "hold" && sent !== null) {
        void latest.current.jog.hold(sent).then((took) => {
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
    (arrow: PadKey, source: "pointer" | "space" | "device", at: number, pointerId: number | null = null, rapid = false) => {
      // Only the first press counts; other pointers on the pad are ignored while one holds.
      if (active.current !== null || !enabled) return false;
      const now: Active = { arrow, state: IDLE, source, rapid, pointerId, holding: false, timeout: undefined, interval: undefined };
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
  // The armed devices press and release this pad's keys: one press at a time, the pad's reducer
  // (a step within 300 ms, a hold past it, one cancel on the release).
  const presses = useRef({ begin, dispatch });
  // Set only around the keyboard's key-down (Ctrl held, S5-C17); a gamepad press never sees it.
  const keyRapid = useRef(false);
  useEffect(() => {
    presses.current = { begin, dispatch };
  });
  const { subscribe } = devices;
  useEffect(
    () =>
      subscribe((outs) => {
        for (const out of outs) {
          if (out.kind === "press") presses.current.begin(padKeyOf(out.key), "device", performance.now(), null, keyRapid.current);
          if (out.kind === "release" && active.current?.source === "device") presses.current.dispatch({ kind: "end" });
        }
      }),
    [subscribe],
  );
  useEffect(() => {
    if (!enabled && active.current === null) return;
    if (!enabled && model.entry.status?.state.name !== "Jogging") dispatch({ kind: "end" });
  }, [enabled, dispatch, model.entry.status?.state.name]);

  const onPointerDown = (arrow: PadKey) => (event: PointerEvent<HTMLButtonElement>) => {
    if (event.button !== 0 || !event.isPrimary) return;
    event.preventDefault();
    if (begin(arrow, "pointer", event.timeStamp, event.pointerId, event.ctrlKey)) event.currentTarget.setPointerCapture(event.pointerId);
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
    // An armed keyboard jogs with these keys instead of moving the focus (UX 9.7): the pad's group handles them.
    if (devices.keyboardArmed && isDeviceKey(event.key)) return;
    const moved = zColumn ? padFocusAfter(arrow, event.key) : isArrow(arrow) ? focusAfter(arrow, event.key) : null;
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
      const sent = enabled ? request(padRequest(corner, arrow, DEFAULT_STEP)) : null;
      if (sent !== null) {
        setJogged(true);
        jog.step(sent);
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
            aria-label={name}
            aria-disabled={!enabled}
            aria-describedby={cause === null ? undefined : causeId}
            tabIndex={rover === key ? 0 : -1}
            data-held={pressed === key || undefined}
            className={`${PAD_BUTTON} ${OFF} ${HELD} [-webkit-touch-callout:none]`}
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
  const readout = positionReadout(model.entry.status, zColumn);
  return (
    <div
      id={id}
      role="group"
      aria-label="Jog pad"
      className="flex select-none flex-col gap-2 [touch-action:none]"
      onFocus={() => devices.padFocus(true)}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) devices.padFocus(false);
      }}
      onKeyDown={(event) => {
        // Escape in the pad ends the Focus point mode, one step per press (W64).
        if (event.key === "Escape" && focusMode.get()) {
          event.stopPropagation();
          focusMode.end();
        }
        // The keyboard's keys: arrows and Page Up and Down, key repeat ignored, a modifier does nothing.
        if (devices.keyboardArmed && isDeviceKey(event.key)) event.preventDefault();
        const down = wireKeyOf(event.nativeEvent);
        if (down !== null && !event.repeat && (zColumn || (down.key !== "z_plus" && down.key !== "z_minus"))) {
          // Rapid or not is decided here, at key-down, and stays for the press; the outs come back synchronously.
          keyRapid.current = down.rapid;
          devices.key(down.key, true);
          keyRapid.current = false;
        }
      }}
      onKeyUp={(event) => {
        // A release counts whatever modifier is held: a dropped key-up would leave the jog running.
        const wire = wireKeyUpOf(event.key);
        if (wire !== null) devices.key(wire, false);
      }}
    >
      <div className="flex items-start gap-1">
        <div className="grid grid-cols-[repeat(3,40px)] grid-rows-[repeat(3,40px)] gap-1">
          {arrows.map((arrow) => jogButton(arrow, ARROWS[corner][arrow].name, GLYPHS[arrow], CELLS[arrow]))}
          {cnc ? (
            <ZeroButton id={id} axes="xy" cause={cause} onZero={() => jog.zero("xy")} />
          ) : (
            <SetOriginHere id={id} model={model} pageCause={pageCause} onSetOrigin={onSetOrigin} />
          )}
          {cnc ? null : <FocusPointButton id={id} focus={focus} pageCause={pageCause} />}
        </div>
        {zColumn ? (
          // The Z column, 4 px right of the cross, level with its rows (`specs/0161` UX 23.2);
          // a laser's middle cell stays empty (S4-C9).
          <div className="grid grid-rows-[repeat(3,40px)] gap-1">
            {jogButton("zplus", "Z up", <ArrowUpToLine {...PAD_GLYPH} />, "row-start-1")}
            {cnc ? <ZeroButton id={id} axes="z" cause={cause} onZero={() => jog.zero("z")} /> : <div className="row-start-2" />}
            {jogButton("zminus", "Z down", <ArrowDownToLine {...PAD_GLYPH} />, "row-start-3")}
          </div>
        ) : null}
      </div>
      {readout !== null ? <p className="text-xs tabular-nums text-[var(--toolbar-icon)]">{readout}</p> : null}
    </div>
  );
}


/** The keys an armed keyboard takes (UX 9.7). */
function isDeviceKey(key: string): boolean {
  return key.startsWith("Arrow") || key === "PageUp" || key === "PageDown";
}

function isArrow(key: PadKey): key is Arrow {
  return key !== "zplus" && key !== "zminus";
}
