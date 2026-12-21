// The Jog tab's Go to position row (`specs/kf5v`, UX notes sections 1 to 6): X, Y and (Z) work
// coordinates and one Go to under the readout. Empty by default, an empty field stays, Enter in a
// field presses Go to, Tab never sends. The rules are the session's; this lays out and presses.
import { Navigation, TriangleAlert } from "lucide-react";
import { useId, useRef } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { SMALL } from "@/components/workbench/machineStyles";
import type { GoToPosition } from "@/hooks/useGoToPosition";
import { GO_NAME, enterPresses, shownText } from "@/lib/goToPosition";

const MESSAGES = { number: "Not a number" } as const;
const AXES = ["X", "Y", "Z"] as const;

interface Props {
  go: GoToPosition;
  /** The greyed cause of the connection, the state or a motion that runs; `null` when none. */
  cause: string | null;
  /** The Go to position runs now. */
  moving: boolean;
  /** Under 440 px: the button shows its glyph only. */
  narrow: boolean;
  onReturnFocus: () => void;
}

export function GoToRow({ go, cause, moving, narrow, onReturnFocus }: Props) {
  const lineId = useId();
  const { view } = go;
  const why = cause ?? go.refusedCause ?? view.cause;
  const inputs = useRef<(HTMLInputElement | null)[]>([]);
  const refusal = view.outside?.[1] ?? null;
  const fields = view.z ? AXES : AXES.slice(0, 2);
  return (
    <div className="flex flex-col gap-1">
      <div role="group" aria-label={GO_NAME} className="flex h-8 items-center gap-1">
        {fields.map((axis, i) => (
          <EntryField
            key={axis}
            label={`${axis} work position, millimetres`}
            description={refusal !== null && view.outside?.[0] === i ? refusal : undefined}
            shown={shownText(go.typed[i])}
            mixed={false}
            prefix={axis}
            width={88}
            align="right"
            inputMode="decimal"
            messages={MESSAGES}
            flagged={view.outside?.[0] === i}
            onSubmit={(text) => {
              if (text.trim() === go.typed[i]) return "unchanged";
              return go.commit(i, text) === null ? "committed" : "invalid:number";
            }}
            inputRef={(node) => {
              inputs.current[i] = node;
            }}
            // Enter presses where the button would act, and the keyboard stays in the field.
            onEnter={() => {
              if (enterPresses(why)) go.press();
              inputs.current[i]?.focus();
            }}
            onClose={() => go.clearRefused(i)}
            onReturnFocus={onReturnFocus}
            commitOnBlur
          />
        ))}
        <Button
          size="bar"
          icon={Navigation}
          iconOnly={narrow}
          busy={moving}
          className="ml-1"
          aria-disabled={why === null ? undefined : true}
          aria-describedby={refusal !== null && refusal !== why ? lineId : undefined}
          aria-description={why ?? undefined}
          tooltip={
            why === null ? (
              GO_NAME
            ) : (
              <>
                <div>{GO_NAME}</div>
                <div className="text-muted-foreground">{why}</div>
              </>
            )
          }
          onClick={() => {
            if (why === null) go.press();
          }}
          aria-label={GO_NAME}
        >
          Go to
        </Button>
      </div>
      {refusal !== null ? (
        <p id={lineId} className="flex items-start gap-1 text-xs text-[var(--field-invalid)]">
          <TriangleAlert {...SMALL} className="mt-0.5 shrink-0" />
          <span>{refusal}</span>
        </p>
      ) : null}
    </div>
  );
}
