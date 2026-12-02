import { useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent as ReactPointerEvent } from "react";
import { ChevronDown, ChevronUp, Plus, Trash2, TriangleAlert, X } from "lucide-react";

import { LibrarySyncToggle } from "@/components/LibrarySyncToggle";
import { CutTestDetail } from "@/components/panel/CutTestDetail";
import { OperationGlyph } from "@/components/panel/OperationGlyphs";
import { SettingsValueField } from "@/components/panel/SettingsNumberFields";
import { FormField } from "@/components/panel/NewMaterialForm";
import { Button } from "@/components/ui/button";
import { FORM_BORDER, FORM_BOX, FORM_INPUT, SECTION_HEADING } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { ARM_TRASH, ARM_ZONE, useDeleteArm } from "@/hooks/useDeleteArm";
import { useMaterialDrag } from "@/hooks/useMaterialDrag";
import type { CutterMaterialRow, CutterSetRow, WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { LibrarySyncApi } from "@/lib/devicesApi";
import { librarySyncOn } from "@/lib/librarySyncView";
import { moveTarget } from "@/lib/materialRows";
import type { OperationKind } from "@/lib/operationsView";
import { familyTrack } from "@/lib/settingsTrack";

const GLYPH = { size: 16, strokeWidth: 1.5, absoluteStrokeWidth: true } as const;
const CONTROL =
  "flex h-6 w-6 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]";
const MUTED = "text-[11px] text-[var(--panel-muted-fg)]";
const FIELD =
  "h-7 w-[228px] rounded border border-[var(--field-border)] bg-[var(--field-bg,white)] px-2 text-sm text-[var(--toolbar-icon)]";

/** The armed text, its name cut so it keeps 70 characters (`ux-notes.md` 21.5). */
function armText(row: CutterMaterialRow): string {
  const tests = row.tests?.length ?? 0;
  const tail = tests > 0 ? `. Its ${tests} ${tests === 1 ? "test goes" : "tests go"} with it.` : ".";
  const head = "Press again to delete ";
  const room = 70 - head.length - tail.length;
  const name = row.name.length > room ? `${row.name.slice(0, room - 1)}…` : row.name;
  return `${head}${name}${tail}`;
}

interface CutterMaterialsTabProps {
  workbenches: WorkbenchesApi;
  library?: LibrarySyncApi;
  onReturnFocus: () => void;
}

/**
 * The Materials tab of a plotter page (`specs/0159-cutting-plotter` `ux-notes.md` 21.1, the laser
 * tab's look): New material with Name and Thickness, then the page machine's materials in the
 * maker's order, one unfolded at a time; an HPGL machine's material shows its sets per tool, a
 * Design Space machine's its Design Space setting; a selected test cut's detail heads it. The
 * session holds every rule and range.
 */
export function CutterMaterialsTab({ workbenches, library, onReturnFocus }: CutterMaterialsTabProps) {
  const api = workbenches.cutterMaterials;
  const { view } = api;
  const [unfolded, setUnfolded] = useState<string | null>(null);
  const [form, setForm] = useState<{ name: string; thickness: string } | null>(null);
  const [formError, setFormError] = useState("");
  const [renaming, setRenaming] = useState<string | null>(null);
  const arm = useDeleteArm();
  const own = view.rows.filter((r) => !r.damaged);
  const listRef = useRef<HTMLUListElement>(null);
  const drag = useMaterialDrag(listRef, (from, to) => {
    const row = own[from];
    if (row) api.move(row.id, to);
  });

  const add = () => {
    const result = api.add(form?.name ?? "", form?.thickness ?? "");
    if (result.startsWith("invalid:")) {
      setFormError(result.slice("invalid:".length));
      return;
    }
    setForm(null);
    setFormError("");
    if (result) setUnfolded(result);
  };

  return (
    <section aria-label="Materials" className="flex flex-col gap-2">
      {api.test ? <CutTestDetail key={api.test.testId} test={api.test} onMark={api.markTest} onSave={api.saveTest} /> : null}
      {form !== null ? (
        // The laser New material form's look (UX review 2026-12 P2 16).
        <div role="group" aria-label="New material" className={FORM_BOX} style={FORM_BORDER}>
          <span className={SECTION_HEADING}>New material</span>
          <FormField label="Name" invalid={false} width={228}>
            <input
              autoFocus
              aria-label="Name"
              maxLength={60}
              value={form.name}
              onChange={(e) => setForm({ ...form, name: e.target.value })}
              onKeyDown={(e) => {
                if (e.key === "Enter") add();
                if (e.key === "Escape") setForm(null);
              }}
              className={FORM_INPUT}
            />
          </FormField>
          <FormField label="Thickness" unit="mm" invalid={false} width={112}>
            <input
              aria-label="Thickness, millimetres"
              inputMode="decimal"
              value={form.thickness}
              onChange={(e) => setForm({ ...form, thickness: e.target.value })}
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
        <Button icon={Plus} onClick={() => setForm({ name: view.nextName ?? "Material 1", thickness: "" })} className="min-w-[244px]">
          New material
        </Button>
      )}
      <ul ref={listRef} role="list" aria-label="Materials" className="flex flex-col">
        {view.rows.map((row) => {
          const index = own.indexOf(row);
          return (
            <MaterialRow
              key={row.id}
              row={row}
              ownIndex={index}
              ownCount={own.length}
              hpgl={view.hpgl === true}
              pressure={view.pressure !== false}
              maxSpeed={view.maxSpeed ?? 0}
              unfolded={unfolded === row.id}
              renaming={renaming === row.id}
              armed={arm.armed === `cutter:${row.id}`}
              library={library}
              dropping={drag.from !== null && drag.dropAt === index && drag.dropAt !== drag.from ? (drag.dropAt < drag.from ? "top" : "bottom") : null}
              onPress={() => setUnfolded(unfolded === row.id || row.damaged ? null : row.id)}
              onRename={() => !row.damaged && setRenaming(row.id)}
              onRenamed={(name) => {
                if (name !== null) api.rename(row.id, name);
                setRenaming(null);
              }}
              onMoveKey={(key) => {
                const to = moveTarget(own.length, index, key);
                if (to !== null) api.move(row.id, to);
              }}
              onDragStart={(event) => drag.start(index, row.name, event)}
              onTrash={() =>
                arm.press(`cutter:${row.id}`, armText(row), () => {
                  api.remove(row.id);
                  return `${row.name} deleted.`;
                })
              }
              onEdit={(key, text) => api.edit(row.id, key, text)}
              onAddSet={(tool) => api.addSet(row.id, tool)}
              onRemoveSet={(tool) => api.removeSet(row.id, tool)}
              onReturnFocus={onReturnFocus}
            />
          );
        })}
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

interface MaterialRowProps {
  row: CutterMaterialRow;
  ownIndex: number;
  ownCount: number;
  hpgl: boolean;
  /** Whether a set shows Pressure (not on a CutcutGo page). */
  pressure?: boolean;
  maxSpeed: number;
  unfolded: boolean;
  renaming: boolean;
  armed: boolean;
  library?: LibrarySyncApi;
  dropping: "top" | "bottom" | null;
  onPress: () => void;
  onRename: () => void;
  onRenamed: (name: string | null) => void;
  onMoveKey: (key: string) => void;
  onDragStart: (event: ReactPointerEvent<HTMLElement>) => void;
  onTrash: () => void;
  onEdit: (key: string, text: string) => string;
  onAddSet: (tool: string) => boolean;
  onRemoveSet: (tool: string) => boolean;
  onReturnFocus: () => void;
}

/** One row (`ux-notes.md` 21.1, `0112` 7.3): the name, the sync toggle, Up and Down, the armed trash; line 2. */
function MaterialRow(props: MaterialRowProps) {
  const { row, unfolded, renaming, armed, library, ownIndex, ownCount } = props;
  const own = !row.damaged;
  const onNameKey = (e: ReactKeyboardEvent) => {
    if (e.key === "F2") props.onRename();
    if (own && e.altKey && ["ArrowUp", "ArrowDown", "Home", "End"].includes(e.key)) {
      e.preventDefault();
      props.onMoveKey(e.key);
    }
  };
  return (
    <li
      data-cutter-material-id={row.id}
      {...(own ? { "data-material-index": ownIndex } : {})}
      aria-selected={unfolded}
      {...{ [ARM_ZONE]: `cutter:${row.id}` }}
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
                data-row-name
                aria-expanded={row.damaged ? undefined : unfolded}
                onClick={props.onPress}
                onDoubleClick={props.onRename}
                onKeyDown={onNameKey}
                className={`min-w-0 flex-1 truncate text-left text-sm focus-visible:outline-none ${row.damaged ? "text-[var(--panel-muted-fg)]" : "text-[var(--toolbar-icon)]"}`}
              >
                {row.name}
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
          <Tooltip side="left" content={armed ? "Press again to delete" : "Delete"}>
            <button
              type="button"
              {...{ [ARM_TRASH]: `cutter:${row.id}` }}
              aria-label={armed ? armText(row) : `Delete ${row.name}`}
              onClick={props.onTrash}
              className={armed ? "flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded-[5px] bg-[var(--destructive)] text-white" : CONTROL}
            >
              <Trash2 {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        </div>
        <div className={`flex h-[14px] items-center truncate leading-[14px] ${MUTED}`} title={row.line2}>
          <span className="truncate">{row.line2}</span>
        </div>
      </div>
      {unfolded && own ? <MaterialBody {...props} /> : null}
    </li>
  );
}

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

/** The unfolded body (`ux-notes.md` 21.1): Thickness, then the sets and "+ Set" with the tests on
 * an HPGL machine, or the Design Space setting on a Design Space machine. */
function MaterialBody(props: MaterialRowProps) {
  const { row, hpgl, onEdit, onReturnFocus } = props;
  const [picking, setPicking] = useState(false);
  const [settingError, setSettingError] = useState("");
  const thickness = row.thickness ? Number(row.thickness) : null;
  return (
    <div className="flex w-[228px] flex-col gap-2 py-2 pl-2">
      <SettingsValueField
        label="Thickness"
        name="Thickness, millimetres"
        value={thickness}
        track={familyTrack("thickness_mm", {}, "cutter")}
        unit="mm"
        unitWords="millimetres"
        width={112}
        onCommit={(text) => onEdit("thickness_mm", text)}
        onReturnFocus={onReturnFocus}
      />
      {hpgl ? (
        <>
          {(row.sets ?? []).map((set) => (
            <SetBlock key={set.tool} {...props} set={set} />
          ))}
          {(row.freeTools ?? []).length > 0 ? (
            picking ? (
              <div role="radiogroup" aria-label="Tool" className="flex flex-col">
                {(row.freeTools ?? []).map((tool) => (
                  <button
                    key={tool.tool}
                    type="button"
                    role="radio"
                    aria-checked={false}
                    onClick={() => {
                      props.onAddSet(tool.tool);
                      setPicking(false);
                    }}
                    className="flex h-7 items-center gap-2 rounded px-1 text-left text-sm text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"
                  >
                    <OperationGlyph kind={tool.kind as OperationKind} size={16} />
                    {tool.label}
                  </button>
                ))}
                <Button icon={X} onClick={() => setPicking(false)}>Cancel</Button>
              </div>
            ) : (
              <Button icon={Plus} onClick={() => setPicking(true)} className="w-[228px]">
                Set
              </Button>
            )
          ) : null}
          {(row.tests ?? []).length > 0 ? (
            <>
              <p className="text-[11px] font-semibold text-[var(--panel-muted-fg)]">Tests ({row.tests?.length})</p>
              {(row.tests ?? []).map((test) => (
                <p key={test.id} className="text-xs text-[var(--toolbar-icon)]">
                  {test.id} · {test.line}
                </p>
              ))}
            </>
          ) : null}
        </>
      ) : (
        <>
          <input
            aria-label="Design Space setting"
            placeholder="Design Space"
            maxLength={60}
            key={row.setting ?? ""}
            defaultValue={row.setting ?? ""}
            onBlur={(e) => setSettingError(onEdit("design_space_setting", e.target.value))}
            onKeyDown={(e) => {
              if (e.key === "Enter") setSettingError(onEdit("design_space_setting", e.currentTarget.value));
            }}
            className={FIELD}
          />
          {settingError ? <p className="text-xs text-[var(--destructive)]">{settingError}</p> : null}
        </>
      )}
    </div>
  );
}

/** One set block (`ux-notes.md` 21.1): the tool's glyph and word, its source and armed trash, then
 * Pressure and Passes, and Speed. */
function SetBlock({ set, maxSpeed, pressure, onEdit, onRemoveSet, onReturnFocus }: { set: CutterSetRow } & MaterialRowProps) {
  const field = (key: "pressure" | "passes" | "speed", label: string, unit: string, unitWords: string, width: 112 | 228) => (
    <SettingsValueField
      label={label}
      name={`${set.label} ${label}, ${unitWords}`}
      value={set[key]}
      track={familyTrack(key, { maxSpeed }, "cut")}
      unit={unit}
      unitWords={unitWords}
      width={width}
      onCommit={(text) => onEdit(`${set.tool}.${key}`, text)}
      onReturnFocus={onReturnFocus}
    />
  );
  return (
    <div className="flex flex-col gap-1">
      <div className="flex h-6 items-center gap-1">
        <OperationGlyph kind={set.kind as OperationKind} size={16} />
        <span className="flex-1 text-xs font-semibold text-[var(--toolbar-icon)]">{set.label}</span>
        <span className={MUTED}>{set.source}</span>
        <Tooltip side="left" content="Delete set">
          <button type="button" aria-label={`Delete ${set.label} set`} onClick={() => onRemoveSet(set.tool)} className={CONTROL}>
            <Trash2 {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
      </div>
      <div className="flex gap-1">
        {pressure === false ? null : field("pressure", "Pressure", "%", "percent", 112)}
        {field("passes", "Passes", "×", "passes", 112)}
      </div>
      {field("speed", "Speed", "mm/s", `millimetres per second, at most ${maxSpeed}`, 228)}
    </div>
  );
}
