import { Plus, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { EntryField } from "@/components/panel/EntryField";
import { PresetStrip } from "@/components/panel/PresetStrip";
import { buttonClass, GLYPH, SECTION_HEADING } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { ARM_TRASH, ARM_ZONE, type DeleteArm } from "@/hooks/useDeleteArm";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { type AddonsSlot, airPumpIds } from "@/lib/addonsView";
import type { MachineAirPump, MachineRow } from "@/lib/machinesView";
import { unitGutter } from "@/lib/unitGutter";

const PLAIN_LINE = "flex h-5 items-baseline justify-between gap-2 text-xs";

/** One typed field of the Air pump, committed through `set_machine_value`; the chip under it. */
function PumpField({
  row,
  fieldKey,
  label,
  prefix,
  unit,
  shown,
  width,
  workbenches,
  onReturnFocus,
}: {
  row: MachineRow;
  fieldKey: string;
  label: string;
  prefix: string;
  unit: string;
  shown: string;
  width: 112 | 228;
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
      onSubmit={(text) => {
        const result = workbenches.machines.set(row.id, fieldKey, text);
        if (result.error === undefined) return "committed";
        setError(result.error || "Enter a whole number.");
        return "invalid:field";
      }}
      messages={{ field: error }}
      onReturnFocus={onReturnFocus}
      commitOnBlur
      align="right"
      inputMode="decimal"
    />
  );
}

/** The Hook line (`ux-notes.md` 14.2, HU23): a strip of the announced air pumps, the stored id kept
 * as a last pressed cell when it is not announced; a plain line while none is announced. */
function HookLine({
  row,
  pump,
  addons,
  workbenches,
  onReturnFocus,
}: {
  row: MachineRow;
  pump: MachineAirPump;
  addons: AddonsSlot;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
}) {
  const announced = airPumpIds(addons);
  if (announced.length === 0) {
    const note = addons.unsupported ? "Update the connector for add-ons" : "Connect to choose";
    return (
      <p className={PLAIN_LINE} style={{ width: 228 }}>
        <span className="text-[var(--panel-muted-fg)]">Hook</span>
        <span>
          {pump.hook ? <span>{pump.hook} · </span> : null}
          <span className="text-[var(--panel-muted-fg)]">{note}</span>
        </span>
      </p>
    );
  }
  const ids = announced.includes(pump.hook) || pump.hook === "" ? announced : [...announced, pump.hook];
  return (
    <PresetStrip
      label="Hook"
      cells={ids.map((id) => ({ id, content: id, label: id, tooltip: "" }))}
      value={pump.hook || null}
      onPress={(id) => {
        if (id !== pump.hook) workbenches.machines.set(row.id, "addon.hook", id);
      }}
      onReturnFocus={onReturnFocus}
      width="w-[228px]"
    />
  );
}

/**
 * The Add-ons section of a maker's laser (`specs/qg91-machine-heads` criteria 34, 35; `ux-notes.md`
 * 14.1, 14.2): "+ Add-on" with its one row "Air pump" while the machine has none, else the Air
 * pump block: the word and the armed trash, the Drive strip, Default flow, and Output or Hook.
 * Every edit is one undo step; Air assist stays as built among the field lines.
 */
export function AddOnsGroup({
  row,
  pump,
  addons,
  workbenches,
  onReturnFocus,
  arm,
}: {
  row: MachineRow;
  pump: MachineAirPump | null;
  /** What the machine's connector announced (`ux-notes.md` 14.2). */
  addons: AddonsSlot;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
  arm: DeleteArm;
}) {
  const key = `addon:${row.id}`;
  const driveRef = useRef<HTMLDivElement>(null);
  const focusDrive = useRef(false);
  // A pick of "Air pump" moves the focus to the Drive strip once it is drawn (ux-notes 14.1).
  useEffect(() => {
    if (pump === null || !focusDrive.current) return;
    focusDrive.current = false;
    requestAnimationFrame(() => {
      const radios = driveRef.current?.querySelectorAll<HTMLElement>('[role="radio"]');
      (driveRef.current?.querySelector<HTMLElement>('[role="radio"][aria-checked="true"]') ?? radios?.[0])?.focus();
    });
  }, [pump]);
  const armed = arm.armed === key;
  const heading = <h3 className={`${SECTION_HEADING} flex h-7 flex-1 items-center`}>Add-ons</h3>;
  return (
    <section aria-label="Add-ons" className="flex flex-col gap-2">
      {pump === null ? (
        <InlinePickList
          label="Add-on"
          rows={[{ id: "air-pump", name: "Air pump", detail: "" }]}
          onPick={() => {
            focusDrive.current = true;
            const first = airPumpIds(addons)[0] ?? "";
            workbenches.machines.set(row.id, "addon_add", first);
          }}
          className=""
          lead={heading}
          renderTrigger={({ open, controls, press, onKeyDown, buttonRef }) => (
            <button
              type="button"
              ref={buttonRef}
              aria-label={`Add add-on to ${row.name}`}
              aria-expanded={open}
              aria-controls={controls}
              className={buttonClass("secondary", "bar")}
              onKeyDown={onKeyDown}
              onClick={press}
            >
              <Plus {...GLYPH} aria-hidden />
              Add-on
            </button>
          )}
        />
      ) : (
        <>
          {heading}
          <div
            {...{ [ARM_ZONE]: key }}
            className={`flex flex-col gap-1 rounded-[5px] ${armed ? "bg-[var(--destructive-soft)]" : ""}`}
          >
            <div className="flex h-7 items-center gap-1">
              <span className="w-[196px] text-sm">Air pump</span>
              <Tooltip side="left" content={armed ? "Press again to delete" : "Delete"}>
                <button
                  type="button"
                  {...{ [ARM_TRASH]: key }}
                  aria-label={armed ? "Press again to delete air pump." : "Delete air pump"}
                  className={`flex size-7 shrink-0 items-center justify-center rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:size-9 ${armed ? "bg-[var(--destructive)] text-white" : "text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"}`}
                tabIndex={-1}
                  onClick={() =>
                    arm.press(key, "Press again to delete air pump.", () => {
                      workbenches.machines.set(row.id, "addon.delete", "");
                      return "Air pump deleted.";
                    })
                  }
                >
                  <Trash2 {...GLYPH} aria-hidden />
                </button>
              </Tooltip>
            </div>
            <div ref={driveRef}>
            <PresetStrip
              label="Drive"
              cells={[
                { id: "controller", content: "Controller (analog)", label: "Controller (analog)", tooltip: "" },
                { id: "hook", content: "Connector hook", label: "Connector hook", tooltip: "" },
              ]}
              value={pump.drive}
              onPress={(id) => {
                if (id !== pump.drive) workbenches.machines.set(row.id, "addon.drive", id);
              }}
              onReturnFocus={onReturnFocus}
              width="w-[228px]"
              fixedRows={{ breakAfter: ["controller"] }}
            />
            </div>
            <PumpField
              row={row}
              fieldKey="addon.flow"
              label="Default flow, percent"
              prefix="Default flow"
              unit="%"
              shown={pump.default_flow}
              width={228}
              workbenches={workbenches}
              onReturnFocus={onReturnFocus}
            />
            {pump.drive === "controller" ? (
              <PumpField
                row={row}
                fieldKey="addon.output"
                label="Output"
                prefix="Output"
                unit=""
                shown={pump.output}
                width={112}
                workbenches={workbenches}
                onReturnFocus={onReturnFocus}
              />
            ) : (
              <HookLine row={row} pump={pump} addons={addons} workbenches={workbenches} onReturnFocus={onReturnFocus} />
            )}
          </div>
        </>
      )}
    </section>
  );
}
