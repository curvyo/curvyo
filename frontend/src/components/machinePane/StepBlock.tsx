import { EntryField } from "@/components/panel/EntryField";
import { ToggleGroup } from "@/components/ui/toggle-group";
import { type JogFamily, type JogStep, type TypedValues, STEP_FEEDS, pressedStep, stepsOf } from "@/lib/jog";

// The pad's step block (`specs/3q0n` UX 6.4): the step strip, the typed Step and Speed next to
// it, and a line for each clamp that applies. A strip press sets Step to that value and Speed to
// that step's feed; a typed Step keeps Speed and a typed Speed keeps Step (S4-C5).

const MESSAGES = { positive: "A positive number" } as const;

interface Props {
  family: JogFamily;
  values: TypedValues;
  onValues: (values: TypedValues) => void;
  /** The field's refusal for `text`, `null` when it is a positive number (the session's rule). */
  refusal: (field: "step" | "speed", text: string) => string | null;
  /** The clamp lines, in words (not live: the fields' description). */
  lines: readonly string[];
  /** The connector is older than the typed values: the fields are greyed with the cause. */
  off: boolean;
  onReturnFocus: () => void;
}

export function StepBlock({ family, values, onValues, refusal, lines, off, onReturnFocus }: Props) {
  const steps = stepsOf(family);
  // The steps name themselves: no tooltip.
  const tooltip = "";
  const pressed = pressedStep(family, values.step);
  const submit = (field: "step" | "speed") => (text: string) => {
    const trimmed = text.trim();
    if (refusal(field, trimmed) !== null) return "invalid:positive";
    if (trimmed === values[field]) return "unchanged";
    onValues({ ...values, [field]: trimmed });
    return "committed";
  };
  const describedBy = lines.length === 0 ? undefined : lines.join(". ");
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-1">
        <ToggleGroup
          label="Step"
          options={steps.map((value) => ({ value, label: `${value} mm`, tooltip, icon: null, text: value }))}
          value={pressed}
          onChange={(step: JogStep) => onValues({ step, speed: STEP_FEEDS[step] })}
          itemWidth={36}
          onReturnFocus={() => {}}
        />
        <span aria-hidden className="text-xs text-[var(--panel-muted-fg)]">
          mm
        </span>
      </div>
      <fieldset disabled={off} title={off ? "Needs a newer connector" : undefined} className={`m-0 flex min-w-0 flex-wrap gap-1 border-0 p-0 ${off ? "opacity-40" : ""}`}>
        <EntryField
          label="Jog step"
          description={describedBy}
          shown={values.step}
          mixed={false}
          prefix="Step"
          suffix="mm"
          width={112}
          align="right"
          inputMode="decimal"
          messages={MESSAGES}
          onSubmit={submit("step")}
          onReturnFocus={onReturnFocus}
          commitOnBlur
        />
        <EntryField
          label="Jog speed"
          description={describedBy}
          shown={values.speed}
          mixed={false}
          prefix="Speed"
          suffix="mm/min"
          width={152}
          align="right"
          inputMode="decimal"
          messages={MESSAGES}
          onSubmit={submit("speed")}
          onReturnFocus={onReturnFocus}
          commitOnBlur
        />
      </fieldset>
      {off ? <span className="text-xs text-[var(--panel-muted-fg)]">Needs a newer connector</span> : null}
      {lines.map((line) => (
        <span key={line} className="text-xs text-[var(--panel-muted-fg)]">
          {line}
        </span>
      ))}
    </div>
  );
}
