import { Plus, Trash2 } from "lucide-react";
import { useState } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { GLYPH, SECTION_HEADING } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { ARM_TRASH, ARM_ZONE, type DeleteArm } from "@/hooks/useDeleteArm";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { MachineHeads, MachineRow } from "@/lib/machinesView";
import { unitGutter } from "@/lib/unitGutter";

/** One typed field of a head: committed through `set_machine_value`, the session's chip under it
 * on a refusal. An empty Max feed shows the machine's value as a derived placeholder. */
function HeadField({
  row,
  fieldKey,
  label,
  prefix,
  unit,
  shown,
  width,
  placeholder,
  description,
  autoFocus,
  workbenches,
  onReturnFocus,
}: {
  row: MachineRow;
  fieldKey: string;
  label: string;
  prefix: string;
  unit: string;
  shown: string;
  width: 196 | 228;
  placeholder?: string;
  description?: string;
  autoFocus?: boolean;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
}) {
  const [error, setError] = useState("");
  return (
    <EntryField
      label={label}
      prefix={prefix}
      shown={shown}
      mixed={false}
      suffix={unit || undefined}
      gutter={unit ? unitGutter(unit) : undefined}
      width={width}
      placeholder={placeholder}
      derivedPlaceholder={placeholder !== undefined}
      description={description}
      autoFocus={autoFocus}
      onSubmit={(text) => {
        const result = workbenches.machines.set(row.id, fieldKey, text);
        if (result.error === undefined) return "committed";
        setError(result.error || "Enter a number.");
        return "invalid:field";
      }}
      messages={{ field: error }}
      onReturnFocus={onReturnFocus}
      commitOnBlur
      align={unit ? "right" : "left"}
      inputMode={unit ? "decimal" : "text"}
    />
  );
}

/** The grouped digits of a number text ("24000" as "24,000"), the text itself when it is none. */
function grouped(text: string): string {
  const n = Number(text);
  return Number.isFinite(n) && text !== "" ? n.toLocaleString("en-US") : text;
}

/**
 * The Heads section of a maker's laser (`specs/qg91-machine-heads` UX notes 1): "+ Head" in the
 * heading line, and per head its Name with the armed trash, its Power, its Max feed and its Spot
 * size, in the work areas' look. Every edit is one undo step; the last head has a trash too, because no heads
 * is today's behaviour.
 */
export function HeadsGroup({
  row,
  heads,
  workbenches,
  onReturnFocus,
  arm,
}: {
  row: MachineRow;
  heads: MachineHeads;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
  /** The Machines tab's one armed trash (`specs/0081`). */
  arm: DeleteArm;
}) {
  // After Add head the new row's Name takes the focus when it mounts, its text selected.
  const [focusAt, setFocusAt] = useState<number | null>(null);
  const keyOf = (index: number) => `head:${row.id}:${index}`;
  return (
    <section aria-label="Heads" className="flex flex-col gap-2">
      <div className="flex items-center justify-between">
        <h3 className={SECTION_HEADING}>Heads</h3>
        <Button
          icon={Plus}
          size="bar"
          aria-label={`Add head to ${row.name}`}
          onClick={() => {
            if (workbenches.machines.addHead(row.id)) setFocusAt(heads.rows.length);
          }}
        >
          Head
        </Button>
      </div>
      {heads.rows.map((head, index) => {
        const armed = arm.armed === keyOf(index);
        return (
          <div
            key={head.id}
            {...{ [ARM_ZONE]: keyOf(index) }}
            className={`flex flex-col gap-1 rounded-[5px] ${armed ? "bg-[var(--destructive-soft)]" : ""}`}
          >
            <div className="flex items-start gap-1">
              <HeadField
                row={row}
                fieldKey={`head.${index}.name`}
                label="Name"
                prefix="Name"
                unit=""
                shown={head.name}
                width={196}
                autoFocus={focusAt === index}
                workbenches={workbenches}
                onReturnFocus={onReturnFocus}
              />
              <Tooltip side="left" content={armed ? "Press again to delete" : "Delete"}>
                <button
                  type="button"
                  {...{ [ARM_TRASH]: keyOf(index) }}
                  aria-label={armed ? `Press again to delete ${head.name}.` : `Delete ${head.name}`}
                  className={`flex size-7 shrink-0 items-center justify-center rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:size-9 ${armed ? "bg-[var(--destructive)] text-white" : "text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"}`}
                tabIndex={-1}
                  onClick={() =>
                    arm.press(keyOf(index), `Press again to delete ${head.name}.`, () => {
                      workbenches.machines.set(row.id, `head.${index}.delete`, "");
                      return `${head.name} deleted.`;
                    })
                  }
                >
                  <Trash2 {...GLYPH} aria-hidden />
                </button>
              </Tooltip>
            </div>
            <HeadField
              row={row}
              fieldKey={`head.${index}.power`}
              label="Power, watts"
              prefix="Power"
              unit="W"
              shown={head.power}
              width={228}
              workbenches={workbenches}
              onReturnFocus={onReturnFocus}
            />
            {/* A readout of the power test's stored results, shown to everyone; absent when none are stored. */}
            {index === 0 && heads.results !== undefined ? (
              <p className="text-xs text-[var(--panel-muted-fg)]">{heads.results}</p>
            ) : null}
            <HeadField
              row={row}
              fieldKey={`head.${index}.feed`}
              label="Max feed, millimetres per minute"
              prefix="Max feed"
              unit="mm/min"
              shown={head.max_feed}
              width={228}
              placeholder={grouped(heads.machine_feed)}
              description={head.max_feed === "" ? `Machine's value, ${grouped(heads.machine_feed)}` : undefined}
              workbenches={workbenches}
              onReturnFocus={onReturnFocus}
            />
            {/* Line 4 (`specs/qg91-machine-heads` HU19): empty shows nothing, a spot is never guessed. */}
            <HeadField
              row={row}
              fieldKey={`head.${index}.spot`}
              label="Spot size, millimetres"
              prefix="Spot size"
              unit="mm"
              shown={head.spot ?? ""}
              width={228}
              workbenches={workbenches}
              onReturnFocus={onReturnFocus}
            />
          </div>
        );
      })}
    </section>
  );
}
