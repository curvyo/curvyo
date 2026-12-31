import { ArrowDownToLine, Crosshair, FilePlus2, MoveVertical, RefreshCw, ToggleRight, TriangleAlert, Wind, X, Zap } from "lucide-react";
import { type ComponentProps, useId, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { EntryField } from "@/components/panel/EntryField";
import { OperationGlyph } from "@/components/panel/OperationGlyphs";
import { PresetStrip } from "@/components/panel/PresetStrip";
import { Button } from "@/components/ui/button";
import { buttonClass, SECTION_HEADING } from "@/components/ui/looks";
import { ToggleButton } from "@/components/ui/toggle-button";
import { Tooltip } from "@/components/ui/tooltip";
import { AddOnsGroup } from "@/components/workbench/AddOnsGroup";
import { HeadsGroup } from "@/components/workbench/HeadsGroup";
import { MaintenanceGroup, MaintenanceNote } from "@/components/workbench/MaintenanceGroup";
import { MachinePaneToggle } from "@/components/workbench/MachinePaneToggle";
import { MotionGroup } from "@/components/workbench/MotionGroup";
import { type DeleteArm } from "@/hooks/useDeleteArm";
import { useAddonsSlot } from "@/hooks/useLinkEntry";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { machineFieldLines, plainLines, plainValue } from "@/lib/machineFieldLines";
import { writeKeepsDraft } from "@/lib/machineConfigLink";
import { WriteAlertLine } from "@/components/workbench/WriteAlertLine";
import { useWriteAlert } from "@/hooks/useWriteAlert";
import type { MachineField, MachineRow } from "@/lib/machinesView";
import type { OperationKind } from "@/lib/operationsView";
import { unitGutter } from "@/lib/unitGutter";
import { WorkAreasGroup } from "@/components/workbench/WorkAreasGroup";
import { ConnectionGroup } from "@/components/workbench/ConnectionGroup";
import { PLAIN_LINE } from "@/components/workbench/machineStyles";

/** The symbol of a machine's on/off setting, as the laser's Machine block had them (`0164`). */
const SWITCH_GLYPHS: Readonly<Record<string, ComponentProps<typeof ToggleButton>["icon"]>> = {
  laser_mode: Zap,
  motorised_z: MoveVertical,
  air_assist: Wind,
  focus_pulse: Crosshair,
  // A CNC machine's Probe (`0161` 21.4).
  probe: ArrowDownToLine,
  // A plotter's tools (`0159` 20.5): the glyph of the kind each enables.
  scoring_wheel: kindIcon("score"),
  debossing_tip: kindIcon("deboss"),
  engraving_tip: kindIcon("engrave_line"),
  wavy_blade: kindIcon("wavy"),
  foil_tool: kindIcon("foil"),
  rotary_blade: kindIcon("cut"),
  knife_blade: kindIcon("cut"),
};

/** The kind glyph of `kind` as a toggle's icon. */
function kindIcon(kind: OperationKind) {
  return function KindIcon({ size }: { size?: number }) {
    return <OperationGlyph kind={kind} size={size} />;
  };
}

/** A maker's laser or CNC machine whose output is GRBL family (the connection exists only then)
 * has the Machine settings pane (`specs/3q0n` UX 0.1); a built-in, a plotter and an embroidery
 * machine have not. */
function hasSettings(row: MachineRow, family: string): boolean {
  return !row.builtin && row.connection !== null && family !== "plotter" && family !== "embroidery";
}

/** A built-in's read-only values as compact plain lines (customer 2026-11-29 keeps every row
 * unfolded; UX review 2026-12 P1 1, 2): Width and Height on one Size line, worded values. */
function PlainLines({ fields }: { fields: MachineField[] }) {
  return (
    <div className="flex flex-col">
      {plainLines(fields).map((line) => (
        <div key={line.key} className={`${PLAIN_LINE} ${line.greyed ? "opacity-40" : ""}`} aria-description={line.greyed}>
          <span className="truncate text-[var(--panel-muted-fg)]">{line.label}</span>
          <span className="shrink-0 tabular-nums text-[var(--toolbar-icon)]">{line.value}</span>
        </div>
      ))}
    </div>
  );
}
/** A pick's closed row: the secondary button look, full width (the Print and cut Sheet's). */
const PICK = buttonClass("secondary", "bar", "w-full justify-between");
const CORNERS = [
  { id: "top_left", name: "Top left" },
  { id: "top_right", name: "Top right" },
  { id: "bottom_left", name: "Bottom left" },
  { id: "bottom_right", name: "Bottom right" },
];
/** Update pages ignores presses for its first 400 ms (UX unify 4.5). */
const FOLLOW_GUARD_MS = 400;

/** The lines under the Output pick: what its dialect cannot write of the machine, in the order of the
 * pick's second line; not live, the button's description. The operator fixes the machine where the
 * setting is (`specs/bkdk` ux-notes 9.2). */
function ConflictLines({ id, lines }: { id: string; lines: string[] }) {
  if (lines.length === 0) return null;
  return (
    <div id={id} className="flex flex-col gap-0.5">
      {lines.map((line) => (
        <p key={line} className="flex items-start gap-1 text-xs text-[var(--toolbar-icon)]">
          <TriangleAlert size={12} aria-hidden className="mt-0.5 shrink-0" />
          {line}
        </p>
      ))}
    </div>
  );
}

/** A field greyed in place at 40 % with its cause, its value kept (`specs/0118` W62). */
function GreyedFieldLine({ field, greyed }: { field: MachineField; greyed: string }) {
  return (
    <Tooltip side="left" content={<><div>{field.label}</div><div className="text-muted-foreground">{greyed}</div></>}>
      <div
        role="group"
        tabIndex={0}
        aria-label={`${field.label}, ${plainValue(field.value)}${field.unit && field.kind !== "switch" ? ` ${field.unit}` : ""}`}
        aria-disabled="true"
        aria-description={greyed}
        className={`${PLAIN_LINE} rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]`}
      >
        <span className="truncate text-[var(--panel-muted-fg)] opacity-40">{field.label}</span>
        <span className="shrink-0 tabular-nums text-[var(--toolbar-icon)] opacity-40">
          {plainValue(field.value)}
          {field.unit && field.kind !== "switch" ? ` ${field.unit}` : ""}
        </span>
      </div>
    </Tooltip>
  );
}

/** A read-only value ("Output HPGL") is a 12 px plain line, as the lines beside it (UX review
 * 2026-12 R4). */
function TextFieldLine({ field }: { field: MachineField }) {
  return (
    <div className={PLAIN_LINE} aria-description={field.locked}>
      <span className="truncate text-[var(--panel-muted-fg)]">{field.label}</span>
      <span className="shrink-0 tabular-nums text-[var(--toolbar-icon)]">
        {plainValue(field.value)}
        {field.unit && field.value ? ` ${field.unit}` : ""}
      </span>
    </div>
  );
}

/** A switch of the machine, with where its value came from. */
function SwitchField({ field, set, onReturnFocus }: { field: MachineField; set: (text: string) => unknown; onReturnFocus: () => void }) {
  return (
    <div className="flex flex-col gap-0.5">
      <ToggleButton
        icon={SWITCH_GLYPHS[field.key] ?? ToggleRight}
        label={field.label}
        pressed={field.value === "on"}
        onPressedChange={(on) => set(on ? "on" : "off")}
        onReturnFocus={onReturnFocus}
      />
      {field.state ? <p className="text-xs text-[var(--panel-muted-fg)]">{field.state === "read" ? "From machine" : "Entered by hand"}</p> : null}
    </div>
  );
}

/** A field that is picked, not typed: a Carriages strip (`0159` UX 22.1, C36), an Output format
 * pick (`0160` UX 24.1, `0161` UX 22.1) or the Origin corner. */
function ChoiceField({
  field,
  set,
  onReturnFocus,
  refusal,
}: {
  field: MachineField;
  set: (text: string) => unknown;
  onReturnFocus: () => void;
  /** The connector's refusal of this pick: its line's id, stated for assistive technology. */
  refusal?: string;
}) {
  if (field.kind === "strip") {
    return (
      <PresetStrip
        label={field.label}
        cells={(field.choices ?? []).map((c) => ({ id: c, label: c, tooltip: `${field.label} ${c}`, content: c }))}
        value={field.value}
        onPress={(id) => set(id)}
        onReturnFocus={onReturnFocus}
        width="w-[228px]"
      />
    );
  }
  if (field.kind === "pick") {
    return <OutputPick field={field} set={set} refusal={refusal} />;
  }
  return (
    <InlinePickList
      label={`Origin: ${CORNERS.find((c) => c.id === field.value)?.name ?? field.value}`}
      className={PICK}
      rows={CORNERS.filter((c) => field.choices?.includes(c.id) ?? true).map((c) => ({ id: c.id, name: c.name, detail: "" }))}
      onPick={(id) => set(id)}
    />
  );
}

/** An inline pick list of formats with, under it, what the chosen one cannot write of the machine
 * (`specs/bkdk` ux-notes 9.2): described by that line, never drawn invalid. */
function OutputPick({ field, set, refusal }: { field: MachineField; set: (text: string) => unknown; refusal?: string }) {
  const conflictsId = useId();
  const rows = field.rows ?? [];
  const chosen = rows.find((r) => r.id === field.value);
  const shown = chosen?.name ?? field.value;
  const conflicts = chosen?.conflicts ?? [];
  const describedBy = [refusal, conflicts.length > 0 ? conflictsId : undefined].filter((id) => id !== undefined).join(" ");
  return (
    <>
      <InlinePickList
        label={`${field.label}: ${shown}`}
        ariaLabel={`${field.label} format: ${shown}`}
        listLabel={`${field.label} format`}
        name={field.label}
        className={PICK}
        describedBy={describedBy === "" ? undefined : describedBy}
        invalid={refusal !== undefined}
        rows={rows}
        onPick={(id) => {
          set(id);
          // The pick can remove the Connection group or the probe fields below it: the focus goes
          // back to the button (`specs/t049` UX 5, CC8).
          requestAnimationFrame(() =>
            document.querySelector<HTMLElement>(`[data-pick-list="${field.label}"]`)?.focus(),
          );
        }}
      />
      <ConflictLines id={conflictsId} lines={conflicts} />
    </>
  );
}

/** One body field: the laser's white field (112 in a pair, else 228), a switch, the corner
 * pick, or a plain line. */
function FieldView({
  row,
  field,
  width,
  workbenches,
  onReturnFocus,
}: {
  row: MachineRow;
  field: MachineField;
  width: 112 | 228;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
}) {
  const [notice, setNotice] = useState<string | null>(null);
  const [fieldError, setFieldError] = useState("");
  const free = field.kind === "entry";
  // A field the connector holds: its refusal stands at the field (`specs/bkdk` ux-notes 2.4).
  const last = workbenches.machines.configWrite?.(row.id) ?? null;
  const write = last && last.key === field.key ? last : null;
  const alert = useWriteAlert(write);
  const alertId = useId();
  const alertLine = <WriteAlertLine id={alertId} text={alert} refusal={write?.state === "invalid"} />;
  /** The commit went to the connector and its answer is awaited: the field keeps the typed text. */
  const pending = () => {
    const now = workbenches.machines.configWrite?.(row.id);
    return now?.key === field.key && now.state === "writing";
  };
  const set = (text: string) => {
    const result = workbenches.machines.set(row.id, field.key, text);
    setNotice(result.notice ?? null);
    return result.error;
  };
  if (field.greyed !== undefined) return <GreyedFieldLine field={field} greyed={field.greyed} />;
  if (field.kind === "text") return <TextFieldLine field={field} />;
  if (field.kind === "switch") return <SwitchField field={field} set={set} onReturnFocus={onReturnFocus} />;
  if (field.kind === "strip" || field.kind === "pick" || field.kind === "corner") {
    return (
      <div className="flex flex-col gap-0.5">
        <ChoiceField field={field} set={set} onReturnFocus={onReturnFocus} refusal={write?.state === "invalid" && alert !== null ? alertId : undefined} />
        {alertLine}
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-0.5">
      <EntryField
        label={field.unit ? `${field.label}, ${field.unit}` : field.label}
        description={field.state ? (field.state === "read" ? "From machine" : "Entered by hand") : undefined}
        prefix={field.label}
        shown={field.value}
        mixed={false}
        suffix={field.unit || undefined}
        gutter={unitGutter(field.unit)}
        width={width}
        onSubmit={(text) => {
          const error = set(text);
          if (error === undefined) return pending() ? "pending" : "committed";
          setFieldError(error || "Enter a number.");
          return "invalid:field";
        }}
        messages={{ field: fieldError }}
        busy={write?.state === "writing"}
        keep={writeKeepsDraft(write)}
        flagged={write?.state === "invalid"}
        flaggedBy={alert === null ? undefined : alertId}
        onReturnFocus={onReturnFocus}
        commitOnBlur
        align={free ? "left" : "right"}
        inputMode={free ? "text" : "decimal"}
      />
      {alertLine}
      {field.state ? <p className="text-xs text-[var(--panel-muted-fg)]">{field.state === "read" ? "From machine" : "Entered by hand"}</p> : null}
      {notice ? <p className="text-[11px] text-[var(--panel-muted-fg)]">{notice}</p> : null}
    </div>
  );
}

/** Frage 434 C (UX unify 4.5): the inline offer after the fields, no focus taken. Edits in a
 * row share it and keep it mounted, so the 400 ms guard starts when it appears, not at each
 * edit. */
function FollowBlock({ sentence, workbenches }: { sentence: string; workbenches: WorkbenchesApi }) {
  const [shownSince] = useState(() => Date.now());
  return (
    <div
      role="group"
      aria-label={sentence}
      className="flex flex-col gap-2 rounded-[8px] p-2"
      style={{ background: "var(--toolbar-bg)" }}
      onKeyDown={(event) => event.key === "Escape" && workbenches.machines.keep()}
    >
      <p role="status" className="text-xs text-[var(--toolbar-icon)]">
        {sentence}
      </p>
      {/* The inline form pair (`docs/ui-elements.md` §17): secondary left, primary right, equal width. */}
      <div className="grid grid-cols-2 gap-2">
        <Button icon={X} size="bar" onClick={() => workbenches.machines.keep()}>
          Keep pages
        </Button>
        <Button
          variant="primary"
          icon={RefreshCw}
          size="bar"
          onClick={() => {
            if (Date.now() - shownSince >= FOLLOW_GUARD_MS) workbenches.machines.follow();
          }}
        >
          Update pages
        </Button>
      </div>
    </div>
  );
}

/**
 * The unfolded body of a maker's machine (UX unify 4.2, 4.3, 4.5): the family's fields with the
 * 4.3 pairs side by side, the laser's Machine size offer under Height, a plotter's or embroidery
 * machine's work areas, the offer to update the pages, then the Connection group.
 */
export function MachineBody({
  row,
  workbenches,
  onReturnFocus,
  follow,
  arm,
  onAddPage,
  family,
  maintenance,
}: {
  row: MachineRow;
  /** The section's family key. */
  family: string;
  /** The family's machines keep maintenance tasks on their connector. */
  maintenance: boolean;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
  follow: { sentence: string } | null;
  /** The Machines tab's one armed trash (`specs/0081`). */
  arm: DeleteArm;
  /** Add page of this machine: in the body, so line 1 keeps room for the name (UX review
   * 2026-12 P2 12). */
  onAddPage: () => void;
}) {
  const addons = useAddonsSlot(row.id);
  return (
    // One 228 px body column (UX review 2026-12 P2 11): pairs 112 + 4 + 112, a work area's Name
    // 196 plus its 28 px trash.
    <div className="flex w-[246px] flex-col gap-2 border-l-2 border-[var(--editor-accent)] py-2 pl-4" data-machine-body>
      <div className="flex items-center">
        <Button icon={FilePlus2} aria-label={`Add page of ${row.name}`} className="w-fit" onClick={onAddPage}>
          Add page
        </Button>
        {hasSettings(row, family) ? (
          <MachinePaneToggle id={row.id} name={row.name} changed={workbenches.machines.settingsChanged(row.id)} />
        ) : null}
      </div>
      {row.builtin ? <PlainLines fields={row.fields} /> : null}
      {row.builtin ? null : machineFieldLines(row.fields).map((line) => (
        <div key={line.fields.map((f) => f.key).join("-")} className="contents">
          {line.fields.length === 2 ? (
            <div className="flex items-start gap-1">
              {line.fields.map((field) => (
                <FieldView key={field.key} row={row} field={field} width={112} workbenches={workbenches} onReturnFocus={onReturnFocus} />
              ))}
            </div>
          ) : (
            <FieldView row={row} field={line.fields[0]} width={228} workbenches={workbenches} onReturnFocus={onReturnFocus} />
          )}
        </div>
      ))}
      {row.heads ? (
        // `specs/qg91-machine-heads` UX 1.1: after the field lines, where a plotter has its work areas.
        <HeadsGroup row={row} heads={row.heads} workbenches={workbenches} onReturnFocus={onReturnFocus} arm={arm} />
      ) : null}
      {row.addons ? (
        // `specs/qg91-machine-heads` UX 14.1: directly after Heads.
        <AddOnsGroup
          row={row}
          pump={row.addons.air_pump}
          addons={addons}
          workbenches={workbenches}
          onReturnFocus={onReturnFocus}
          arm={arm}
        />
      ) : null}
      {row.workAreas ? (
        <WorkAreasGroup row={row} areas={row.workAreas} workbenches={workbenches} onReturnFocus={onReturnFocus} arm={arm} />
      ) : null}
      {row.tools ? (
        // `0159` 20.5: the Tools field after the work areas, one switch per tool (plain lines on a built-in).
        <section aria-label="Tools" className="flex flex-col gap-2">
          <h3 className={SECTION_HEADING}>Tools</h3>
          {row.builtin ? (
            <PlainLines fields={row.tools} />
          ) : (
            row.tools.map((field) => (
              <FieldView key={field.key} row={row} field={field} width={228} workbenches={workbenches} onReturnFocus={onReturnFocus} />
            ))
          )}
        </section>
      ) : null}
      {row.motion ? <MotionGroup row={row} workbenches={workbenches} onReturnFocus={onReturnFocus} /> : null}
      {follow ? <FollowBlock sentence={follow.sentence} workbenches={workbenches} /> : null}
      {row.connection ? (
        <ConnectionGroup
          row={row}
          family={family}
          connection={row.connection}
          workbenches={workbenches}
          onCommit={(address, port, baud) => workbenches.machines.setConnection(row.id, address, port, baud)}
        />
      ) : null}
      {maintenance && !row.builtin && row.connection ? (
        <MaintenanceGroup row={row} family={family} address={row.connection.connector_address.trim()} arm={arm} />
      ) : null}
      {maintenance && !row.builtin && !row.connection ? <MaintenanceNote family={family} /> : null}
    </div>
  );
}
