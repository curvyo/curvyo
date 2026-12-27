import { ArrowDownToLine, Crosshair, FilePlus2, MoveVertical, Plus, RefreshCw, ToggleRight, Trash2, TriangleAlert, Wind, X, Zap } from "lucide-react";
import { type ComponentProps, useId, useRef, useState, useSyncExternalStore } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { EntryField } from "@/components/panel/EntryField";
import { OperationGlyph } from "@/components/panel/OperationGlyphs";
import { PresetStrip } from "@/components/panel/PresetStrip";
import { Button } from "@/components/ui/button";
import { buttonClass, GLYPH, SECTION_HEADING } from "@/components/ui/looks";
import { ToggleButton } from "@/components/ui/toggle-button";
import { Tooltip } from "@/components/ui/tooltip";
import { ConnectorConfigRow } from "@/components/workbench/ConnectorConfigRow";
import { ConnectorGroup } from "@/components/workbench/ConnectorGroup";
import { type PickRequest } from "@/hooks/usePickedTest";
import { ConnectorFind } from "@/components/workbench/ConnectorFind";
import { ConnectorProgram } from "@/components/workbench/ConnectorProgram";
import { ConnectorPick } from "@/components/workbench/ConnectorPick";
import { boundRoom, connectorsStore, inCloudGroup } from "@/lib/cloudConnectors";
import { AddOnsGroup } from "@/components/workbench/AddOnsGroup";
import { ConnectorAddons } from "@/components/workbench/ConnectorAddons";
import { HeadsGroup } from "@/components/workbench/HeadsGroup";
import { MaintenanceGroup, MaintenanceNote } from "@/components/workbench/MaintenanceGroup";
import { MachinePaneToggle } from "@/components/workbench/MachinePaneToggle";
import { MotionGroup } from "@/components/workbench/MotionGroup";
import { ARM_TRASH, ARM_ZONE, type DeleteArm } from "@/hooks/useDeleteArm";
import { useAddonsSlot } from "@/hooks/useLinkEntry";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { areaLine, machineFieldLines, plainLines, plainValue } from "@/lib/machineFieldLines";
import { writeKeepsDraft } from "@/lib/machineConfigLink";
import { WriteAlertLine } from "@/components/workbench/WriteAlertLine";
import { useWriteAlert } from "@/hooks/useWriteAlert";
import type { MachineConnection, MachineField, MachineRow, MachineWorkArea } from "@/lib/machinesView";
import type { OperationKind } from "@/lib/operationsView";
import { unitGutter } from "@/lib/unitGutter";
import { canFind } from "@/lib/connectorDiscover";
import { PLATFORM, isTauri } from "@/platform/host";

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

/** One read-only line of a built-in's compact body: label left, value right, 12 px. */
const PLAIN_LINE = "flex h-5 items-baseline justify-between gap-2 text-xs";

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

/** The Connection group of a maker's laser (`0064`, UX unify 4.2): a library write on commit,
 * no undo step; the Connector program group (`0169`), which stands where the Controller port and
 * Baud rate rows stood (the stored values are kept and seed its first form), and the connector's
 * state under it. */
function ConnectionGroup({
  row,
  family,
  connection,
  onCommit,
  workbenches,
}: {
  row: MachineRow;
  family: string;
  connection: MachineConnection;
  workbenches: WorkbenchesApi;
  onCommit: (address: string, port: string, baud: number) => string;
}) {
  const [notice, setNotice] = useState("");
  // The address of a picked "not set up yet" row, handed once to the Connector group.
  const [pick, setPick] = useState<PickRequest | null>(null);
  const picks = useRef(0);
  const addons = useAddonsSlot(row.id);
  // A machine bound to a cloud connector hides its address and program rows; the address keeps
  // its value (ux-notes 22.5).
  useSyncExternalStore(connectorsStore.subscribe, connectorsStore.get, connectorsStore.get);
  const cloudBound = inCloudGroup() && boundRoom(row.id) !== "";
  const { connector_address: address, controller_port: port, baud_rate: baud } = connection;
  const commit = (a: string, p: string, b: number) => {
    setNotice(onCommit(a, p, b));
    return "committed" as const;
  };
  const addressField = (width: number) => (
    <EntryField
      label="Connector address"
      prefix="Connector"
      shown={address}
      mixed={false}
      width={width}
      align="left"
      inputMode="text"
      onSubmit={(text) => commit(text, port, baud)}
      messages={{}}
      onReturnFocus={() => {}}
      commitOnBlur
    />
  );
  return (
    <section aria-label="Connection" className="mt-1 flex flex-col gap-2">
      <h3 className={SECTION_HEADING}>Connection</h3>
      <ConnectorPick profileId={row.id} machine={row.name} />
      {cloudBound ? null : canFind(isTauri, PLATFORM) ? (
        <ConnectorFind
          field={addressField(196)}
          onPick={(next, test) => {
            commit(next, port, baud);
            if (test) setPick({ address: next, id: ++picks.current });
          }}
        />
      ) : (
        addressField(228)
      )}
      {cloudBound ? null : (
      <ConnectorProgram
        profileId={row.id}
        profileName={row.name}
        address={address.trim()}
        stored={{ port, baud }}
        family={family}
        onAddress={(next) => commit(next, port, baud)}
      />
      )}
      {notice ? <p className="text-[11px] text-[var(--panel-muted-fg)]">{notice}</p> : null}
      <ConnectorGroup
        profileId={row.id}
        address={cloudBound && address.trim() === "" ? `cloud:${boundRoom(row.id)}` : address.trim()}
        machine={{ name: row.name, family }}
        pick={pick}
        onPickTaken={() => setPick(null)}
      />
      <ConnectorConfigRow machineId={row.id} workbenches={workbenches} />
      <ConnectorAddons addons={addons} usesHook={row.addons?.air_pump?.drive === "hook"} />
    </section>
  );
}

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
function WorkAreasGroup({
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
