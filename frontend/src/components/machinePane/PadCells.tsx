import { LocateFixed, Target } from "lucide-react";
import { useState } from "react";

import { RAIL_GLYPH, toggleClass } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { ICON_BUTTON } from "@/components/workbench/machineStyles";
import { type FocusPointToggle } from "@/hooks/useFocusPoint";
import { type MachineControlsModel } from "@/hooks/useMachineControls";
import { FOCUS_POINT } from "@/lib/focusPoint";
import { setOriginCause } from "@/lib/machineControls";
import { userOriginWords } from "@/lib/outputView";

// The centre and corner cells of the jog pad that are not arrows: Zero X Y and Zero Z, Set origin
// here and Focus point (`specs/0118` W39 to W64, `specs/0161` UX 23.2; moved into the Jog tab,
// `specs/3q0n` slice 4). Each is its own Tab stop and sends exactly what it sent before the move.

/** A pad cell: 40 px with a 20 px glyph (`specs/3q0n` UX 9, enlarged on the customer's word);
 * important, since the base buttons carry their own 28 px size. */
export const PAD_BUTTON = `${ICON_BUTTON} size-10! pointer-coarse:size-10!`;
/** A pad cell's glyph: 20 px. */
export const PAD_GLYPH = { ...RAIL_GLYPH, "aria-hidden": true } as const;

export const OFF = "aria-disabled:opacity-40 aria-disabled:hover:bg-transparent";

/** A cell's tooltip: its name, and its cause as the second line when it is greyed. */
function named(name: string, cause: string | null) {
  return cause === null ? (
    name
  ) : (
    <>
      <div>{name}</div>
      <div className="text-muted-foreground">{cause}</div>
    </>
  );
}

/** Zero Z's glyph on the 16 grid: a tool meeting the surface (`specs/0161` UX 23.2). */
function ZeroZGlyph() {
  return (
    <svg width={20} height={20} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={1.5} strokeLinecap="round" aria-hidden>
      <path d="M2 12H14M8 3V12" />
    </svg>
  );
}

/** One press on key down; a held key repeats nothing. */
function onceOnKey(press: () => void) {
  return (event: React.KeyboardEvent) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    if (!event.repeat) press();
  };
}

/**
 * Zero X Y in the cross's centre (`LocateFixed`, the slot of the laser's Set origin here) or Zero Z
 * in the Z column's middle cell (`specs/0161` criterion 97, UX 23.2): its own Tab stop, one
 * command per press, no notice; greyed with the arrows' cause.
 */
export function ZeroButton({ id, axes, cause, onZero }: { id: string; axes: "xy" | "z"; cause: string | null; onZero: () => void }) {
  const name = axes === "xy" ? "Zero X Y" : "Zero Z";
  const causeId = `${id}-zero-${axes}-cause`;
  const press = () => {
    if (cause === null) onZero();
  };
  return (
    <div className={axes === "xy" ? "col-start-2 row-start-2" : "row-start-2"}>
      <Tooltip side="top" content={named(name, cause)}>
        <button
          type="button"
          data-zero={axes}
          aria-label={name}
          aria-disabled={cause !== null}
          aria-describedby={cause === null ? undefined : causeId}
          className={`${PAD_BUTTON} ${OFF}`}
          onClick={press}
          onKeyDown={onceOnKey(press)}
        >
          {axes === "xy" ? <LocateFixed {...PAD_GLYPH} /> : <ZeroZGlyph />}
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
 * Set origin here in the cross's centre cell (`specs/0118` W39 to W41, W51): a press stores the
 * head's work position as the page's user origin and sends nothing to the controller; the point is
 * said once. It acts on a page, so it is greyed with `pageCause` when the active page is not a
 * laser page of this pane's machine (UX 6.4).
 */
export function SetOriginHere({
  id,
  model,
  pageCause,
  onSetOrigin,
}: {
  id: string;
  model: MachineControlsModel;
  pageCause: string | null;
  onSetOrigin: (x: number, y: number) => boolean;
}) {
  // `n` toggles a trailing no-break space, so the same point stored again is said again.
  const [said, setSaid] = useState({ text: "", n: 0 });
  const cause = pageCause ?? setOriginCause(model.entry);
  const causeId = `${id}-origin-cause`;
  const press = () => {
    const position = model.entry.status?.position;
    if (cause !== null || position === null || position === undefined) return;
    const [x, y] = position;
    if (onSetOrigin(x, y)) setSaid((was) => ({ text: userOriginWords(x, y), n: was.n + 1 }));
  };
  return (
    <div className="col-start-2 row-start-2">
      <Tooltip side="top" content={named("Set origin here", cause)}>
        <button
          type="button"
          data-set-origin
          aria-label="Set origin here"
          aria-disabled={cause !== null}
          aria-describedby={cause === null ? undefined : causeId}
          className={`${PAD_BUTTON} ${OFF}`}
          onClick={press}
          onKeyDown={onceOnKey(press)}
        >
          <LocateFixed {...PAD_GLYPH} />
        </button>
      </Tooltip>
      {cause === null ? null : (
        <span id={causeId} className="sr-only">
          {cause}
        </span>
      )}
      <span role="status" aria-atomic="true" className="sr-only">
        {said.n % 2 === 1 ? `${said.text} ` : said.text}
      </span>
    </div>
  );
}

/**
 * The Focus point toggle in the cross's top-left corner cell (`specs/0118` W53, W54, W64): on, a
 * press on the canvas moves the head to that point. Greyed with its cause in the tooltip's second
 * line (`pageCause` first); Enter or Space toggles on key down.
 */
export function FocusPointButton({ id, focus, pageCause }: { id: string; focus: FocusPointToggle; pageCause: string | null }) {
  const causeId = `${id}-focus-cause`;
  const { on, toggle } = focus;
  const cause = pageCause ?? focus.cause;
  const press = () => {
    if (pageCause === null) toggle();
  };
  return (
    <div className="col-start-1 row-start-1">
      <Tooltip side="top" content={named(FOCUS_POINT, cause)}>
        <button
          type="button"
          data-focus-point
          aria-label={FOCUS_POINT}
          aria-pressed={on && cause === null}
          aria-disabled={cause !== null}
          aria-describedby={cause === null ? undefined : causeId}
          className={toggleClass("icon", false, "size-10! pointer-coarse:size-10!")}
          onClick={press}
          onKeyDown={onceOnKey(press)}
        >
          <Target {...PAD_GLYPH} />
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
