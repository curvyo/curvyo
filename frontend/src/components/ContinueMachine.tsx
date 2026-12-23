import { Check, House, LoaderCircle, LockOpen, TriangleAlert } from "lucide-react";

import { Button } from "@/components/ui/button";
import { greyed, useGuard } from "@/components/ContinueSteps";
import { GLYPH } from "@/components/ui/looks";
import { type MachineStep } from "@/lib/machineControls";

const TEXT = "text-xs text-[var(--toolbar-icon)]";
const MUTED = "text-xs text-[var(--panel-muted-fg)]";
const OPEN = <span aria-hidden className="size-2 rounded-full bg-[var(--editor-accent)]" />;

/** A step button: whether it presses and the cause it greys with. */
export interface Press {
  enabled: boolean;
  busy: boolean;
  cause: string | null;
}

/** The Machine group of the Continue bar (`specs/x0k2-continue-job` ux-notes 2, 4; criteria 20, 21). While the
 * status cannot be read the group keeps the form it last had (the action carries the cause). A machine
 * that homes: Home, or Unlock in alarm, then "Homed". A machine that cannot: "Position unknown" with no
 * control (the Workpiece step proves it), Unlock in alarm, then "Position is your word" with the
 * You chip and no tick, because nothing here is measured. */
export function MachineGroup({
  step,
  noHome,
  yourWord,
  home,
  unlock,
  onHome,
  onUnlock,
}: {
  step: MachineStep | null;
  /** The controller said it cannot home (`$22=0`). */
  noHome: boolean;
  /** The owner's confirm proves the position of a machine without homing. */
  yourWord: boolean;
  /** Whether Home presses, and why not when it does not (the footer's cause, a word or none). */
  home: Press;
  /** The same for Unlock. */
  unlock: Press;
  onHome: () => void;
  onUnlock: () => void;
}) {
  const guarded = useGuard(`${step}|${noHome}`);
  const word = step ?? (yourWord ? "Position is your word" : noHome ? "Position known" : "Homed");
  let body;
  if (step === null && yourWord) {
    body = (
      <>
        <span className={TEXT}>Position is your word</span>
        <span role="img" aria-label="You confirm" className="rounded border border-[var(--toolbar-icon)] px-1.5 text-[11px] font-semibold text-[var(--toolbar-icon)]">
          You
        </span>
      </>
    );
  } else if (step === null && noHome) {
    // The position was proven by the connector (the head stands where the Stop left it): no tick, no claim of homing.
    body = <span className={MUTED}>Position known</span>;
  } else if (step === null) {
    body = (
      <>
        <Check {...GLYPH} aria-hidden className="text-[var(--toolbar-icon)]" />
        <span className={MUTED}>Homed</span>
      </>
    );
  } else if (step === "Homing") {
    body = (
      <>
        <LoaderCircle {...GLYPH} aria-hidden className="text-[var(--toolbar-icon)] motion-safe:animate-spin" />
        <span className={TEXT}>Homing</span>
        <Button icon={House} size="bar" busy aria-disabled="true" data-step-button>
          Home
        </Button>
      </>
    );
  } else if (step === "Position unknown") {
    body = (
      <>
        {OPEN}
        <span className={TEXT}>{step}</span>
      </>
    );
  } else {
    const alarm = step === "Alarm";
    body = (
      <>
        {alarm ? <TriangleAlert {...GLYPH} aria-hidden className="text-[var(--destructive)]" /> : OPEN}
        <span className={alarm ? "text-xs text-[var(--destructive)]" : TEXT}>{step}</span>
        {alarm && noHome ? (
          <Button
            icon={LockOpen}
            size="bar"
            data-step-button
            busy={unlock.busy}
            {...greyed("Unlock", unlock.enabled ? null : unlock.cause)}
            aria-disabled={!unlock.enabled || undefined}
            onClick={(event) => {
              if (unlock.enabled && guarded(event)) onUnlock();
            }}
          >
            Unlock
          </Button>
        ) : (
          <Button
            icon={House}
            size="bar"
            data-step-button
            {...greyed("Home", home.enabled ? null : home.cause)}
            onClick={(event) => {
              if (home.enabled && guarded(event)) onHome();
            }}
          >
            Home
          </Button>
        )}
      </>
    );
  }
  return (
    <div role="group" aria-label="Machine" aria-description={word} className="flex items-center gap-1">
      {body}
    </div>
  );
}
