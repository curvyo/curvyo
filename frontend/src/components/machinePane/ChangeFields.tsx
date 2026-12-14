// The fields the Set up steps of the tool change share (`specs/3q0n-machine-setup-and-jog` slices 7
// and 9, UX notes 11.10, 13.9): a checked number, Set from here, a position pair, a word strip.
import { LocateFixed } from "lucide-react";
import { useState } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { ToggleGroup } from "@/components/ui/toggle-group";
import type { ToolChangeSetup } from "@/hooks/useToolChangeSetup";
import { type ChangeDraft, type Pair, mmText, parseMm } from "@/lib/toolChangeSetup";

export const WORD = "text-[11px] text-[var(--panel-muted-fg)]";

/** What "Set from here" may take, and why it may not. */
export interface Here {
  cause: string | null;
  /** The head's machine position. */
  position: [number, number, number] | null;
}

export interface FieldProps {
  setup: ToolChangeSetup;
  /** The session's field name a refusal must carry to show here. */
  field: string;
  label: string;
  unit: string;
  shown: number | undefined;
  width: number;
  /** The draft with this field's typed number. */
  next: (n: number) => ChangeDraft;
  onReturnFocus: () => void;
}

/** One number: typed, checked by the session, kept on commit. */
export function Num({ setup, field, label, unit, shown, width, next, onReturnFocus }: FieldProps) {
  const [words, setWords] = useState("");
  return (
    <EntryField
      label={`${label}, ${unit}`}
      prefix={label}
      shown={mmText(shown)}
      mixed={false}
      suffix={unit}
      width={width}
      messages={{ e: "Not a valid number", r: words }}
      onReturnFocus={onReturnFocus}
      commitOnBlur
      inputMode="decimal"
      onSubmit={(text) => {
        const n = parseMm(text);
        if (n === null) return "invalid:e";
        const draft = next(n);
        const refused = setup.refusal(draft);
        if (refused !== null && refused.field === field) {
          setWords(refused.message);
          return "invalid:r";
        }
        setup.change(draft);
        return "committed";
      }}
    />
  );
}

export function SetHere({ name, here, onTake }: { name: string; here: Here; onTake: (p: [number, number, number]) => void }) {
  const off = here.cause !== null || here.position === null;
  return (
    <Button
      variant="secondary"
      size="bar"
      icon={LocateFixed}
      aria-label={name}
      aria-disabled={off ? true : undefined}
      aria-description={here.cause ?? undefined}
      tooltip={here.cause ?? name}
      onClick={() => {
        if (!off && here.position !== null) onTake(here.position);
      }}
    >
      Set from here
    </Button>
  );
}

export const round = (n: number) => Math.round(n * 1000) / 1000;

/** X and Y of a position, each its own field, with the word "machine" or "work" after them. */
export function PairFields({
  setup,
  field,
  what,
  pair,
  here,
  word,
  set,
  onReturnFocus,
}: {
  setup: ToolChangeSetup;
  field: string;
  what: string;
  pair: Pair | undefined;
  here: Here | null;
  word: "machine" | "work";
  set: (p: Pair) => ChangeDraft;
  onReturnFocus: () => void;
}) {
  const [x, y] = pair ?? [undefined, undefined];
  return (
    <div className="mt-1 flex flex-wrap items-center gap-1">
      <Num setup={setup} field={field} label="X" unit="mm" shown={x} width={112} next={(n) => set([n, y])} onReturnFocus={onReturnFocus} />
      <Num setup={setup} field={field} label="Y" unit="mm" shown={y} width={112} next={(n) => set([x, n])} onReturnFocus={onReturnFocus} />
      <span className={WORD}>{word}</span>
      {here !== null ? (
        <SetHere name={`Set the ${what} from here`} here={here} onTake={(p) => setup.change(set([round(p[0]), round(p[1])]))} />
      ) : null}
    </div>
  );
}

export function Strip({ label, options, value, onPick, onReturnFocus }: {
  label: string;
  options: [string, string][];
  value: string;
  onPick: (value: string) => void;
  onReturnFocus: () => void;
}) {
  return (
    <ToggleGroup
      label={label}
      options={options.map(([v, text]) => ({ value: v, label: text, tooltip: "", icon: null, text }))}
      value={value}
      onChange={onPick}
      itemWidth={112}
      onReturnFocus={onReturnFocus}
    />
  );
}


/** What each step body gets. */
export interface BodyProps {
  setup: ToolChangeSetup;
  here: Here;
  onReturnFocus: () => void;
}
