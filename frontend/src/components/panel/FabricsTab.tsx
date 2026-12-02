import { useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent as ReactPointerEvent } from "react";
import { ChevronDown, ChevronUp, Copy, Layers, Plus, Trash2, TriangleAlert, X } from "lucide-react";

import { LibrarySyncToggle } from "@/components/LibrarySyncToggle";
import { PresetStrip } from "@/components/panel/PresetStrip";
import { SettingsValueField } from "@/components/panel/SettingsNumberFields";
import { FormField } from "@/components/panel/NewMaterialForm";
import { Button } from "@/components/ui/button";
import { FORM_BORDER, FORM_BOX, FORM_INPUT, SECTION_HEADING } from "@/components/ui/looks";
import { ToggleButton } from "@/components/ui/toggle-button";
import { Tooltip } from "@/components/ui/tooltip";
import { ARM_TRASH, ARM_ZONE, useDeleteArm } from "@/hooks/useDeleteArm";
import { useMaterialDrag } from "@/hooks/useMaterialDrag";
import type { FabricRow, WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { LibrarySyncApi } from "@/lib/devicesApi";
import { librarySyncOn } from "@/lib/librarySyncView";
import { moveTarget } from "@/lib/materialRows";
import { familyTrack } from "@/lib/settingsTrack";

const GLYPH = { size: 16, strokeWidth: 1.5, absoluteStrokeWidth: true } as const;
const CONTROL =
  "flex h-6 w-6 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]";
const MUTED = "text-[11px] text-[var(--panel-muted-fg)]";
const HEADING = "text-[11px] font-semibold text-[var(--panel-muted-fg)]";
const STABILISERS = [
  { id: "none", label: "None" },
  { id: "tear_away", label: "Tear-away" },
  { id: "cut_away", label: "Cut-away" },
  { id: "wash_away", label: "Wash-away" },
].map((c) => ({ ...c, tooltip: c.label, content: c.label }));

/** The armed text, its name cut so it keeps 70 characters (`ux-notes.md` 22.1). */
function armText(name: string): string {
  const head = "Press again to delete ";
  const tail = ". Pages keep its values.";
  const room = 70 - head.length - tail.length;
  const cut = name.length > room ? `${name.slice(0, room - 1)}…` : name;
  return `${head}${cut}${tail}`;
}

interface FabricsTabProps {
  workbenches: WorkbenchesApi;
  library?: LibrarySyncApi;
  onReturnFocus: () => void;
}

/**
 * The Fabrics tab of an embroidery page (`specs/0160-embroidery` `ux-notes.md` 22, the Materials
 * tab's look): New fabric with its Name form, then the built-ins and the maker's own fabrics, one
 * unfolded at a time; built-ins read as plain lines, own fabrics as fields. The session holds every
 * rule and range.
 */
export function FabricsTab({ workbenches, library, onReturnFocus }: FabricsTabProps) {
  const { view } = workbenches.fabrics;
  const [unfolded, setUnfolded] = useState<string | null>(null);
  const [form, setForm] = useState<string | null>(null);
  const [formError, setFormError] = useState("");
  const [renaming, setRenaming] = useState<string | null>(null);
  const arm = useDeleteArm();
  const ownRows = view.rows.filter((r) => !r.builtin && !r.damaged);
  const own = ownRows.length;
  const listRef = useRef<HTMLUListElement>(null);
  // The own fabrics move among themselves; built-ins stay first (`ux-notes.md` 22.1, L3).
  const drag = useMaterialDrag(listRef, (from, to) => {
    const row = ownRows[from];
    if (row) workbenches.fabrics.move(row.id, to);
  });
  const moveKey = (row: FabricRow, key: string) => {
    const at = ownRows.findIndex((r) => r.id === row.id);
    const to = moveTarget(own, at, key);
    if (to !== null) workbenches.fabrics.move(row.id, to);
  };

  const add = () => {
    const result = workbenches.fabrics.add(form ?? "");
    if (result.startsWith("invalid:")) {
      setFormError(result.slice("invalid:".length));
      return;
    }
    setForm(null);
    setFormError("");
    if (result) setUnfolded(result);
  };

  return (
    <section aria-label="Fabrics" className="flex flex-col gap-2">
      {form !== null ? (
        // The laser New material form's look (UX review 2026-12 P2 16).
        <div role="group" aria-label="New fabric" className={FORM_BOX} style={FORM_BORDER}>
          <span className={SECTION_HEADING}>New fabric</span>
          <FormField label="Name" invalid={false} width={228}>
            <input
              autoFocus
              aria-label="Name"
              maxLength={60}
              value={form}
              onChange={(e) => setForm(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") add();
                if (e.key === "Escape") setForm(null);
              }}
              className={FORM_INPUT}
            />
          </FormField>
          {formError ? <p className="text-xs text-[var(--destructive)]">{formError}</p> : null}
          <div className="flex gap-1">
            <Button icon={X} className="min-w-[112px]" onClick={() => setForm(null)}>Cancel</Button>
            <Button variant="primary" icon={Plus} className="min-w-[112px]" onClick={add}>Add</Button>
          </div>
        </div>
      ) : (
        <Button icon={Plus} onClick={() => setForm(`Fabric ${own + 1}`)} className="min-w-[244px]">
          New fabric
        </Button>
      )}
      <ul ref={listRef} role="list" aria-label="Fabrics" className="flex flex-col">
        {view.rows.map((row) => (
          <FabricRowView
            key={row.id}
            row={row}
            ownIndex={ownRows.indexOf(row)}
            ownCount={own}
            dropping={drag.from !== null && drag.dropAt === ownRows.indexOf(row) && drag.dropAt !== drag.from ? (drag.dropAt < drag.from ? "top" : "bottom") : null}
            onMoveKey={(key) => moveKey(row, key)}
            onDragStart={(event) => drag.start(ownRows.indexOf(row), row.name, event)}
            unfolded={unfolded === row.id}
            renaming={renaming === row.id}
            armed={arm.armed === `fabric:${row.id}`}
            library={library}
            onPress={() => setUnfolded(unfolded === row.id || row.damaged ? null : row.id)}
            onRename={() => !row.builtin && !row.damaged && setRenaming(row.id)}
            onRenamed={(name) => {
              if (name !== null) workbenches.fabrics.rename(row.id, name);
              setRenaming(null);
            }}
            onDuplicate={() => {
              const id = workbenches.fabrics.duplicate(row.id);
              if (id) {
                setUnfolded(id);
                setRenaming(id);
              }
            }}
            onTrash={() =>
              arm.press(`fabric:${row.id}`, armText(row.name), () => {
                workbenches.fabrics.remove(row.id);
                return `${row.name} deleted.`;
              })
            }
            onEdit={(key, text) => workbenches.fabrics.edit(row.id, key, text)}
            onReturnFocus={onReturnFocus}
          />
        ))}
      </ul>
      {drag.ghost ? (
        <div
          aria-hidden
          data-reorder-ghost=""
          className="pointer-events-none fixed z-50 flex h-10 items-center rounded-[8px] bg-[var(--value-fill)] px-2 text-sm text-[var(--toolbar-icon)] shadow"
          style={{ left: drag.ghost.left, top: drag.ghost.at, width: drag.ghost.width, opacity: 0.6 }}
        >
          {drag.ghost.label}
        </div>
      ) : null}
      <div role="status" aria-atomic="true" className="sr-only">
        {arm.status}
      </div>
    </section>
  );
}

interface FabricRowProps {
  row: FabricRow;
  /** The row's index among the own fabrics, -1 for a built-in or damaged row. */
  ownIndex: number;
  ownCount: number;
  dropping: "top" | "bottom" | null;
  onMoveKey: (key: string) => void;
  onDragStart: (event: ReactPointerEvent<HTMLElement>) => void;
  unfolded: boolean;
  renaming: boolean;
  armed: boolean;
  library?: LibrarySyncApi;
  onPress: () => void;
  onRename: () => void;
  onRenamed: (name: string | null) => void;
  onDuplicate: () => void;
  onTrash: () => void;
  onEdit: (key: string, text: string) => string;
  onReturnFocus: () => void;
}

/** One row (`ux-notes.md` 22.1): the name, Duplicate, on own rows the sync toggle, the armed trash and Up and Down; line 2. */
function FabricRowView(props: FabricRowProps) {
  const { row, unfolded, renaming, armed, library, ownIndex, ownCount } = props;
  const own = !row.builtin && !row.damaged;
  const onNameKey = (e: ReactKeyboardEvent) => {
    if (e.key === "F2") props.onRename();
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "d" && !row.damaged) {
      e.preventDefault();
      props.onDuplicate();
    }
    if (own && e.altKey && ["ArrowUp", "ArrowDown", "Home", "End"].includes(e.key)) {
      e.preventDefault();
      props.onMoveKey(e.key);
    }
  };
  return (
    <li
      data-fabric-id={row.id}
      {...(own ? { "data-material-index": ownIndex } : {})}
      aria-selected={unfolded}
      {...{ [ARM_ZONE]: `fabric:${row.id}` }}
      className={`relative flex flex-col rounded-[5px] px-1 ${unfolded ? "bg-[var(--value-fill)]" : ""} ${armed ? "bg-[var(--destructive-soft)]" : ""}`}
    >
      {props.dropping ? (
        <span
          aria-hidden
          data-insertion={props.dropping}
          className="pointer-events-none absolute left-0 right-0 h-[2px] bg-[var(--editor-accent)]"
          style={props.dropping === "top" ? { top: 0 } : { bottom: 0 }}
        />
      ) : null}
      <div className="flex h-10 flex-col pointer-coarse:h-12">
        <div
          className="flex h-[26px] shrink-0 items-center gap-1"
          onPointerDown={(event) => {
            if (own && !renaming && (event.target as HTMLElement).closest("button:not([data-row-name]), input") === null) {
              props.onDragStart(event);
            }
          }}
        >
          {row.damaged ? <TriangleAlert {...GLYPH} aria-hidden className="shrink-0 text-[var(--toolbar-icon)]" /> : null}
          {renaming ? (
            <input
              autoFocus
              aria-label={`Name of ${row.name}`}
              defaultValue={row.name}
              maxLength={60}
              onBlur={(e) => props.onRenamed(e.target.value.trim() ? e.target.value : null)}
              onKeyDown={(e) => {
                if (e.key === "Enter") props.onRenamed(e.currentTarget.value.trim() ? e.currentTarget.value : null);
                if (e.key === "Escape") props.onRenamed(null);
              }}
              className="h-6 min-w-0 flex-1 rounded border border-[var(--field-border)] px-1 text-sm"
            />
          ) : (
            <Tooltip side="left" content={row.name}>
              <button
                type="button"
                aria-expanded={row.damaged ? undefined : unfolded}
                onClick={props.onPress}
                data-row-name
                onDoubleClick={props.onRename}
                onKeyDown={onNameKey}
                className={`min-w-0 flex-1 truncate text-left text-sm focus-visible:outline-none ${row.damaged ? "text-[var(--panel-muted-fg)]" : "text-[var(--toolbar-icon)]"}`}
              >
                {row.name}
              </button>
            </Tooltip>
          )}
          {row.damaged ? null : (
            <Tooltip side="left" content="Duplicate">
              <button type="button" aria-label={`Duplicate ${row.name}`} onClick={props.onDuplicate} className={CONTROL}>
                <Copy {...GLYPH} aria-hidden />
              </button>
            </Tooltip>
          )}
          {own && library ? (
            <LibrarySyncToggle
              name={row.name}
              on={librarySyncOn(library.view, "materials", row.id)}
              view={library.view}
              onToggle={() => library.switch("material", row.id, !librarySyncOn(library.view, "materials", row.id))}
              slot="flex h-6 w-6"
            />
          ) : null}
          {own && ownCount > 1 ? (
            <>
              {ownIndex > 0 ? <MoveButton name={row.name} up onMove={props.onMoveKey} /> : <span className="h-6 w-6 shrink-0" aria-hidden />}
              {ownIndex < ownCount - 1 ? <MoveButton name={row.name} up={false} onMove={props.onMoveKey} /> : <span className="h-6 w-6 shrink-0" aria-hidden />}
            </>
          ) : null}
          {own ? (
            <Tooltip side="left" content={armed ? "Press again to delete" : "Delete"}>
              <button
                type="button"
                {...{ [ARM_TRASH]: `fabric:${row.id}` }}
                aria-label={armed ? armText(row.name) : `Delete ${row.name}`}
                onClick={props.onTrash}
                className={armed ? "flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded-[5px] bg-[var(--destructive)] text-white" : CONTROL}
              >
                <Trash2 {...GLYPH} aria-hidden />
              </button>
            </Tooltip>
          ) : null}
        </div>
        <div className={`flex h-[14px] items-center truncate leading-[14px] ${MUTED}`} title={row.line2}>
          <span className="truncate">{row.line2}</span>
        </div>
      </div>
      {unfolded && !row.damaged ? (
        row.builtin ? <BuiltinBody row={row} /> : <OwnBody row={row} onEdit={props.onEdit} onReturnFocus={props.onReturnFocus} />
      ) : null}
    </li>
  );
}

/** Up or Down of an own fabric (the Materials tab's arrows). */
function MoveButton({ name, up, onMove }: { name: string; up: boolean; onMove: (key: string) => void }) {
  const Icon = up ? ChevronUp : ChevronDown;
  return (
    <Tooltip side="left" content={up ? "Move up" : "Move down"}>
      <button type="button" aria-label={`Move ${name} ${up ? "up" : "down"}`} onClick={() => onMove(up ? "ArrowUp" : "ArrowDown")} className={CONTROL}>
        <Icon size={16} aria-hidden />
      </button>
    </Tooltip>
  );
}

/** A built-in fabric's values as plain lines (`ux-notes.md` 22.2). */
function BuiltinBody({ row }: { row: FabricRow }) {
  return (
    <dl className="flex flex-col gap-1 py-2 pl-2">
      {(row.lines ?? []).map(([label, value]) => (
        <div key={label} className="flex items-baseline justify-between">
          <dt className="text-xs text-[var(--panel-muted-fg)]">{label}</dt>
          <dd className="text-[13px] tabular-nums text-[var(--toolbar-icon)]">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

const FIELDS = [
  { key: "fill_density_mm", label: "Fill density" },
  { key: "satin_density_mm", label: "Satin density" },
  { key: "pull_comp_mm", label: "Pull compensation" },
] as const;

/** An own fabric's fields (`ux-notes.md` 22.2): each change one step "Edit fabric". */
function OwnBody({ row, onEdit, onReturnFocus }: { row: FabricRow; onEdit: (key: string, text: string) => string; onReturnFocus: () => void }) {
  const values = row.values ?? {};
  const number = (key: string) => (typeof values[key] === "number" ? (values[key] as number) : null);
  const field = (f: (typeof FIELDS)[number]) => (
    <SettingsValueField
      key={f.key}
      label={f.label}
      name={`${f.label}, millimetres`}
      value={number(f.key)}
      track={familyTrack(f.key, {}, "fabric")}
      unit="mm"
      unitWords="millimetres"
      width={112}
      onCommit={(text) => onEdit(f.key, text)}
      onReturnFocus={onReturnFocus}
    />
  );
  const toggle = (key: string, label: string) => (
    <ToggleButton
      icon={Layers}
      label={label}
      pressed={values[key] === true}
      onPressedChange={(on) => onEdit(key, on ? "true" : "false")}
      onReturnFocus={onReturnFocus}
    />
  );
  return (
    <div className="flex w-[228px] flex-col gap-2 py-2 pl-2">
      <div className="flex gap-1">
        {field(FIELDS[0])}
        {field(FIELDS[1])}
      </div>
      {field(FIELDS[2])}
      {toggle("fill_underlay", "Fill underlay")}
      <p className={HEADING}>Satin underlay</p>
      {toggle("centre_walk", "Centre walk")}
      {toggle("contour", "Contour")}
      {toggle("zigzag", "Zigzag")}
      <PresetStrip
        label="Stabiliser"
        cells={STABILISERS}
        value={typeof values.stabiliser === "string" ? values.stabiliser : ""}
        onPress={(id) => onEdit("stabiliser", id)}
        onReturnFocus={onReturnFocus}
        width="w-[228px]"
        fixedRows={{ breakAfter: ["tear_away"] }}
      />
      {toggle("topping", "Topping")}
    </div>
  );
}
