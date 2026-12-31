/**
 * The named work areas of a plotter or an embroidery machine in its Machines tab body (lead
 * decision 2026-11-28).
 */
import { Plus, Trash2 } from "lucide-react";
import { useState } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { GLYPH, SECTION_HEADING } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { PLAIN_LINE } from "@/components/workbench/machineStyles";
import { ARM_TRASH, ARM_ZONE, type DeleteArm } from "@/hooks/useDeleteArm";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { areaLine } from "@/lib/machineFieldLines";
import type { MachineRow, MachineWorkArea } from "@/lib/machinesView";
import { unitGutter } from "@/lib/unitGutter";

/** One Machines-tab text field of a work area: committed through `set_machine_value`, the
 * session's message under it on a refusal. */
function AreaField({
  row,
  fieldKey,
  label,
  unit,
  shown,
  width,
  workbenches,
  onReturnFocus,
}: {
  row: MachineRow;
  fieldKey: string;
  label: string;
  unit: string;
  shown: string;
  width: 112 | 196 | 228;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
}) {
  const [error, setError] = useState("");
  return (
    <EntryField
      label={unit ? `${label}, ${unit}` : label}
      prefix={label}
      shown={shown}
      mixed={false}
      suffix={unit || undefined}
      gutter={unit ? unitGutter(unit) : undefined}
      width={width}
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

/** The named work areas of a plotter or embroidery machine (lead decision 2026-11-28): per area
 * its Name, Width and Height and the armed trash (the last area stays), then "+ Work area". Each
 * edit is one undo step. */
export function WorkAreasGroup({
  row,
  areas,
  workbenches,
  onReturnFocus,
  arm,
}: {
  row: MachineRow;
  areas: MachineWorkArea[];
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
  /** The Machines tab's one armed trash (`specs/0081`). */
  arm: DeleteArm;
}) {
  const keyOf = (index: number) => `area:${row.id}:${index}`;
  return (
    <section aria-label="Work areas" className="flex flex-col gap-2">
      <div className="flex items-center justify-between">
        <h3 className={SECTION_HEADING}>Work areas</h3>
        {row.builtin ? null : (
          <Button icon={Plus} size="bar" onClick={() => workbenches.machines.set(row.id, "area_add", "")}>
            Work area
          </Button>
        )}
      </div>
      {row.builtin
        ? areas.map((area) => {
            const line = areaLine(area);
            return (
              <div key={area.name} className={PLAIN_LINE}>
                <span className="truncate text-[var(--panel-muted-fg)]">{line.name}</span>
                {line.size ? <span className="shrink-0 tabular-nums text-[var(--toolbar-icon)]">{line.size}</span> : null}
              </div>
            );
          })
        : areas.map((area, index) => {
        const armed = arm.armed === keyOf(index);
        return (
        <div
          key={`${index}-${area.name}`}
          {...{ [ARM_ZONE]: keyOf(index) }}
          className={`flex flex-col gap-1 rounded-[5px] ${armed ? "bg-[var(--destructive-soft)]" : ""}`}
        >
          <div className="flex items-start gap-1">
            <AreaField row={row} fieldKey={`area.${index}.name`} label="Name" unit="" shown={area.name} width={areas.length > 1 ? 196 : 228} workbenches={workbenches} onReturnFocus={onReturnFocus} />
            {areas.length > 1 ? (
              <Tooltip side="left" content={armed ? "Press again to delete" : "Delete"}>
              <button
                type="button"
                {...{ [ARM_TRASH]: keyOf(index) }}
                aria-label={armed ? `Press again to delete ${area.name}` : `Delete ${area.name}`}
                className={`flex size-7 shrink-0 items-center justify-center rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:size-9 ${armed ? "bg-[var(--destructive)] text-white" : "text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"}`}
                tabIndex={-1}
                onClick={() =>
                  arm.press(keyOf(index), `Press again to delete ${area.name}.`, () => {
                    workbenches.machines.set(row.id, `area.${index}.delete`, "");
                    return `${area.name} deleted.`;
                  })
                }
              >
                <Trash2 {...GLYPH} aria-hidden />
              </button>
              </Tooltip>
            ) : null}
          </div>
          <div className="flex items-start gap-1">
            <AreaField row={row} fieldKey={`area.${index}.width`} label="Width" unit="mm" shown={area.width} width={112} workbenches={workbenches} onReturnFocus={onReturnFocus} />
            <AreaField row={row} fieldKey={`area.${index}.height`} label="Height" unit="mm" shown={area.height} width={112} workbenches={workbenches} onReturnFocus={onReturnFocus} />
          </div>
        </div>
        );
      })}
    </section>
  );
}
