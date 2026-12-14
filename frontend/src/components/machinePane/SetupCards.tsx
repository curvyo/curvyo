// The cards and word strips of the Set up tab's questions (`specs/3q0n-machine-setup-and-jog` slice 1b,
// UX notes 2.3; slice 7 adds the one-column list of the scenario, UX 11.10).
import type { LucideIcon } from "lucide-react";
import { RadioGroup } from "radix-ui";

import { ToggleGroup } from "@/components/ui/toggle-group";

export interface Choice {
  value: string;
  label: string;
  note?: string;
  icon?: LucideIcon;
}


export const EDGE = "border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)]";

/** Cards of one question: a radiogroup named by the question, each card named by label and note. */
export function Cards({
  label,
  choices,
  value,
  onPick,
  list = false,
}: {
  label: string;
  choices: Choice[];
  value: string | undefined;
  onPick: (value: string) => void;
  /** One column of 36 px rows: glyph, label and note on one line (UX 11.10). */
  list?: boolean;
}) {
  return (
    <div className="mt-2">
      <p aria-hidden className="mb-1 text-xs text-[var(--panel-muted-fg)]">
        {label}
      </p>
      <RadioGroup.Root
        aria-label={label}
        orientation={list ? "vertical" : "horizontal"}
        value={value ?? ""}
        onValueChange={onPick}
        className={list ? "flex flex-col gap-1" : "grid grid-cols-2 gap-1 min-[440px]:grid-cols-4"}
      >
        {choices.map((c) =>
          list ? (
            <RadioGroup.Item
              key={c.value}
              value={c.value}
              aria-label={c.note ? `${c.label}, ${c.note}` : c.label}
              className={`flex h-9 items-center gap-2 rounded-[5px] border px-2 text-left outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${EDGE} aria-checked:border-l-2 aria-checked:border-l-[var(--editor-accent)] aria-checked:bg-[var(--value-fill)]`}
            >
              {c.icon ? <c.icon size={16} strokeWidth={1.5} aria-hidden className="shrink-0 text-[var(--toolbar-icon)]" /> : null}
              <span className="text-sm text-[var(--toolbar-icon)]">{c.label}</span>
              {c.note ? <span className="text-[11px] text-[var(--panel-muted-fg)]">{c.note}</span> : null}
            </RadioGroup.Item>
          ) : (
          <RadioGroup.Item
            key={c.value}
            value={c.value}
            aria-label={c.note ? `${c.label}, ${c.note}` : c.label}
            className={`flex min-h-12 flex-col items-center justify-center rounded-[5px] border px-1 py-1 text-center outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${EDGE} aria-checked:border-2 aria-checked:border-[var(--editor-accent)] aria-checked:bg-[var(--value-fill)]`}
          >
            <span className="text-xs text-[var(--toolbar-icon)]">{c.label}</span>
            {c.note ? <span className="text-[11px] text-[var(--panel-muted-fg)]">{c.note}</span> : null}
          </RadioGroup.Item>
          ),
        )}
      </RadioGroup.Root>
    </div>
  );
}

export function Words({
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

