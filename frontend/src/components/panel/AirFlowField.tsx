import { useId, useState } from "react";

import { ValueField } from "@/components/panel/ValueField";
import { HELP_SETTINGS_FIELD } from "@/lib/sliderNames";
import { CHIP_IS_MESSAGE, outcomeOf } from "@/lib/settingsFieldText";

/**
 * The Air flow of a laser operation (`specs/qg91-machine-heads` criterion 36, `ux-notes.md` 14.3):
 * whole percent 0 to 100 with its bar; empty shows the Air pump's Default flow in the derived
 * look and reads "Add-on default"; a drag or a step starts from it; a cleared entry returns to
 * empty. Each change is one step "Edit air flow".
 */
export function AirFlowField({
  value,
  fallback,
  width,
  onCommit,
  onReturnFocus,
}: {
  /** The operation's own flow, `null` for the default. */
  value: number | null;
  /** The Air pump's Default flow. */
  fallback: number;
  width: number;
  /** Sends the text (empty for the default); the chip, empty when taken. */
  onCommit: (text: string) => string;
  onReturnFocus: () => void;
}) {
  const [draft, setDraft] = useState<number | null>(null);
  const descriptionId = useId();
  const shown = draft ?? value ?? fallback;
  const derived = draft === null && value === null;
  const at = (p: number) => Math.round(Math.min(1, Math.max(0, p)) * 100);
  const commit = (next: number) => {
    if (next !== value) onCommit(String(next));
  };
  return (
    <div className="flex flex-col" style={{ width }}>
      <ValueField
        label="Air flow"
        smallLabel
        name="Air flow, percent"
        text={String(shown)}
        bar={shown / 100}
        mixed={false}
        derived={derived}
        resettable={false}
        noResetSlot
        width={width}
        help={HELP_SETTINGS_FIELD}
        unit="%"
        valueNow={shown}
        valueMin={0}
        valueMax={100}
        unitWords="percent"
        describedBy={derived ? descriptionId : undefined}
        defaultText=""
        messages={CHIP_IS_MESSAGE}
        onPreview={(p) => setDraft(at(p))}
        onSettle={() => {
          if (draft !== null) commit(draft);
          setDraft(null);
        }}
        onStep={(steps) => commit(Math.min(100, Math.max(0, shown + steps)))}
        onReset={() => undefined}
        onSubmit={(typed) => outcomeOf(onCommit(typed.trim()))}
        onCancel={() => setDraft(null)}
        onReturnFocus={onReturnFocus}
      />
      {derived ? (
        <span id={descriptionId} className="sr-only">
          Add-on default
        </span>
      ) : null}
    </div>
  );
}
