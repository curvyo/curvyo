import { Trash2 } from "lucide-react";
import { useState } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { PresetStrip } from "@/components/panel/PresetStrip";
import { GLYPH } from "@/components/ui/looks";
import { checkTask } from "@/lib/serviceCheck";
import { type ServiceUnit, UNIT_WORDS, intervalFieldOf, unitRowBreaks } from "@/lib/serviceState";

export interface Draft {
  key: number;
  name: string;
  interval: string;
  unit: ServiceUnit;
}

/** A new custom task until both fields are valid: never written, gone when the row closes. With
 * more than one unit, the Unit strip stands between Name and Interval (UX notes 13.1, MU15). */
export function DraftBlock({
  draft,
  units,
  change,
  drop,
  save,
}: {
  draft: Draft;
  /** The units the connector and the family offer, the first one pressed at first. */
  units: readonly ServiceUnit[];
  change: (next: Draft) => void;
  drop: () => void;
  save: (name: string, unit: ServiceUnit, interval: number) => Promise<void>;
}) {
  const [nameError, setNameError] = useState("");
  const [intervalError, setIntervalError] = useState("");
  const field = intervalFieldOf(draft.unit);
  const submit = (next: Draft, field: "name" | "interval") => {
    change(next);
    const checked = checkTask(next.name, next.interval, next.unit);
    if (field === "name" && checked.nameError !== undefined) {
      setNameError(checked.nameError);
      return "invalid:name";
    }
    if (field === "interval" && checked.intervalError !== undefined) {
      setIntervalError(checked.intervalError);
      return "invalid:interval";
    }
    if (checked.name !== undefined && checked.interval !== undefined) void save(checked.name, next.unit, checked.interval);
    return "committed";
  };
  return (
    <div
      className="flex flex-col gap-1"
      onKeyDown={(event) => {
        // Escape in an empty Name field removes the draft at once: nothing is lost.
        if (event.key === "Escape" && draft.name === "") drop();
      }}
    >
      <div className="flex items-start gap-1">
        <EntryField
          label="Name"
          prefix="Name"
          shown={draft.name}
          mixed={false}
          width={196}
          align="left"
          autoFocus
          onSubmit={(text) => submit({ ...draft, name: text }, "name")}
          messages={{ name: nameError }}
          onReturnFocus={() => {}}
          commitOnBlur
        />
        <button
          type="button"
          aria-label="Remove new task"
          className="flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:size-9"
          tabIndex={-1}
          onClick={drop}
        >
          <Trash2 {...GLYPH} aria-hidden />
        </button>
      </div>
      {units.length > 1 ? (
        <PresetStrip
          label="Unit"
          cells={units.map((unit) => ({ id: unit, label: UNIT_WORDS[unit] ?? unit, tooltip: "", content: UNIT_WORDS[unit] ?? unit }))}
          value={draft.unit}
          // A unit changes the field's unit and range; the typed text stays and is checked on
          // its next commit (UX notes 13.1).
          onPress={(id) => {
            setIntervalError("");
            change({ ...draft, unit: id });
          }}
          onReturnFocus={() => {}}
          width="w-[228px]"
          fixedRows={{ breakAfter: unitRowBreaks(units) }}
        />
      ) : null}
      <EntryField
        // The unit's field is another field: its words and range follow the strip.
        key={draft.unit}
        label={field.label}
        prefix="Interval"
        suffix={field.suffix}
        shown={draft.interval}
        mixed={false}
        width={112}
        inputMode="decimal"
        messageFromLeft
        onSubmit={(text) => submit({ ...draft, interval: text }, "interval")}
        messages={{ interval: intervalError }}
        onReturnFocus={() => {}}
        commitOnBlur
      />
    </div>
  );
}
