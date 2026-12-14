// The ramp block of the Power step (`specs/3q0n-machine-setup-and-jog` UX 16.3): the ramp line,
// Place a ramp, and the two picks that are stored on the press. The ramp itself is the Test grid
// tool's; nothing opens here. No rule lives here: the squares, the gate and the picks line are
// the session's.
import { Grid3x3 } from "lucide-react";
import { useRef, type KeyboardEvent } from "react";

import { Button } from "@/components/ui/button";
import { SEGMENT_ITEM, SEGMENT_STRIP } from "@/components/ui/looks";
import type { Power } from "@/hooks/usePower";

const MUTED = "text-xs text-[var(--panel-muted-fg)]";

/** A radiogroup of cells: arrows move the focus and Enter or Space picks (manual activation, a pick is stored). */
function Picks({
  label,
  squares,
  value,
  none,
  onPick,
}: {
  label: string;
  squares: number[];
  value: number | null;
  /** The last cell: its word and its width. */
  none: { word: string; width: number };
  onPick: (percent: number | null) => void;
}) {
  const group = useRef<HTMLDivElement>(null);
  const cells: (number | null)[] = [...squares, null];
  const keys = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = event.key === "ArrowRight" || event.key === "ArrowDown" ? 1 : event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    const buttons = Array.from(group.current?.querySelectorAll<HTMLButtonElement>("button") ?? []);
    const at = buttons.findIndex((button) => button === document.activeElement);
    buttons[Math.min(buttons.length - 1, Math.max(0, at + step))]?.focus();
  };
  const checked = (cell: number | null) => cell === value;
  const tabbable = cells.some(checked) ? cells.findIndex(checked) : 0;
  return (
    <div className="mt-2">
      <p className={MUTED}>{label}</p>
      <div ref={group} role="radiogroup" aria-label={label} onKeyDown={keys} className={`mt-1 flex flex-wrap ${SEGMENT_STRIP}`}>
        {cells.map((cell, index) => (
          <button
            key={cell ?? "none"}
            type="button"
            role="radio"
            aria-checked={checked(cell)}
            tabIndex={index === tabbable ? 0 : -1}
            onClick={() => onPick(cell)}
            style={{ minWidth: cell === null ? none.width : 40 }}
            className={`${SEGMENT_ITEM} h-7 shrink-0 px-1.5 tabular-nums`}
          >
            {cell === null ? none.word : String(cell)}
          </button>
        ))}
      </div>
    </div>
  );
}

export function RampBlock({ power }: { power: Power }) {
  const ramp = power.view?.ramp;
  if (ramp === undefined) return null;
  const place = ramp.place;
  return (
    <div role="group" aria-label="Power ramp" className="mt-2">
      <p className={MUTED}>{ramp.line}</p>
      <div className="mt-1">
        <Button
          size="bar"
          icon={Grid3x3}
          aria-disabled={place.enabled ? undefined : true}
          aria-description={place.cause ?? undefined}
          onClick={() => {
            if (place.enabled) power.placeRamp();
          }}
        >
          Place a ramp
        </Button>
      </div>
      {!place.enabled && place.cause !== null ? <p className={`mt-1 ${MUTED}`}>{place.cause}</p> : null}
      {ramp.squares.length > 0 ? (
        <>
          <Picks
            label="Lowest square that marks"
            squares={ramp.squares}
            value={ramp.floor}
            none={{ word: "None", width: 64 }}
            onPick={(percent) => power.send({ event: "pick_floor", percent })}
          />
          <Picks
            label="First square that gets no darker"
            squares={ramp.squares}
            value={ramp.saturation}
            none={{ word: "All darker", width: 88 }}
            onPick={(percent) => power.send({ event: "pick_saturation", percent })}
          />
          {ramp.picks !== null ? <p className={`mt-1 ${MUTED}`}>{ramp.picks}</p> : null}
        </>
      ) : null}
    </div>
  );
}
