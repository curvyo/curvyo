import { useState } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { SECTION_HEADING } from "@/components/ui/looks";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { MachineRow, MotionValue } from "@/lib/machinesView";

const STATE_WORDS: Record<string, string> = {
  read: "From machine",
  entered: "Entered by hand",
  default: "Default",
  max_feed: "Max feed",
};

const PLAIN_LINE = "flex h-5 items-baseline justify-between gap-2 text-xs";

function MotionField({
  row,
  value,
  axis,
  quantity,
  unit,
  workbenches,
  onReturnFocus,
}: {
  row: MachineRow;
  value: MotionValue;
  axis: string;
  quantity: string;
  unit: string;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
}) {
  const [error, setError] = useState("");
  const state = STATE_WORDS[value.state] ?? "";
  return (
    <div className="flex w-[112px] flex-col gap-0.5">
      <EntryField
        label={`${quantity} ${axis}, ${unit}`}
        description={state}
        prefix={axis}
        shown={value.value}
        mixed={false}
        suffix={unit}
        width={112}
        onSubmit={(text) => {
          const result = workbenches.machines.set(row.id, value.key, text);
          if (result.error === undefined) return "committed";
          setError(result.error || "Enter a number.");
          return "invalid:field";
        }}
        messages={{ field: error }}
        onReturnFocus={onReturnFocus}
        commitOnBlur
        align="right"
        inputMode="decimal"
      />
      <p className="text-xs text-[var(--panel-muted-fg)]" data-motion-state={value.state}>
        {state}
      </p>
    </div>
  );
}

function Pair({
  row,
  label,
  quantity,
  unit,
  values,
  workbenches,
  onReturnFocus,
}: {
  row: MachineRow;
  label: string;
  quantity: string;
  unit: string;
  values: [MotionValue, MotionValue];
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
}) {
  return (
    <div className="flex flex-col gap-0.5">
      <span className="text-xs text-[var(--panel-muted-fg)]">{label}</span>
      <div className="flex items-start gap-1">
        {values.map((value, index) => (
          <MotionField
            key={value.key}
            row={row}
            value={value}
            axis={index === 0 ? "X" : "Y"}
            quantity={quantity}
            unit={unit}
            workbenches={workbenches}
            onReturnFocus={onReturnFocus}
          />
        ))}
      </div>
    </div>
  );
}

/**
 * The Motion group of a maker's laser (`specs/0174` UX 1): Rapid and Acceleration with the state
 * of each value. What the controller reports comes in through Take from machine (`specs/cac8`),
 * not from a button here.
 */
export function MotionGroup({
  row,
  workbenches,
  onReturnFocus,
}: {
  row: MachineRow;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
}) {
  const motion = row.motion;
  if (motion === undefined) return null;
  if (row.builtin) {
    const lines: [string, MotionValue, string][] = [
      ["Rapid X", motion.rapid[0], "mm/min"],
      ["Rapid Y", motion.rapid[1], "mm/min"],
      ["Acceleration X", motion.acceleration[0], "mm/s²"],
      ["Acceleration Y", motion.acceleration[1], "mm/s²"],
    ];
    return (
      <section aria-label="Motion" className="flex flex-col gap-1">
        <h3 className={SECTION_HEADING}>Motion</h3>
        {lines.map(([label, value, unit]) => (
          <div key={value.key} className={PLAIN_LINE}>
            <span className="truncate text-[var(--panel-muted-fg)]">{label}</span>
            <span className="shrink-0 tabular-nums text-[var(--toolbar-icon)]">{`${value.value} ${unit}`}</span>
          </div>
        ))}
      </section>
    );
  }
  return (
    <section aria-label="Motion" className="flex flex-col gap-2">
      <h3 className={SECTION_HEADING}>Motion</h3>
      <Pair row={row} label="Rapid" quantity="Rapid" unit="mm/min" values={motion.rapid} workbenches={workbenches} onReturnFocus={onReturnFocus} />
      <Pair
        row={row}
        label="Acceleration"
        quantity="Acceleration"
        unit="mm/s²"
        values={motion.acceleration}
        workbenches={workbenches}
        onReturnFocus={onReturnFocus}
      />
    </section>
  );
}
