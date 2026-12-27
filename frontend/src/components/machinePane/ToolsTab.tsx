// The Machine pane's Tools tab (`specs/cac8` slice 4, `ux-notes.md` 11): the machine's tool table
// as rows an owner adds, edits and deletes (one write each, no History step) and anyone reads
// as the last table seen. The rules, the states and every word live in the session
// (`curvyoctl`-equal rules in `curvyo-connector-core`); this lays the view out.
import { CircleAlert, Info, Plus, Trash2 } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { GLYPH, SECTION_HEADING } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { CncToolGlyph, ICON, MUTED, type ToolKind } from "@/components/workbench/cncTabParts";
import { useDeleteArm, ARM_TRASH, ARM_ZONE } from "@/hooks/useDeleteArm";
import { useWriteAlert } from "@/hooks/useWriteAlert";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import {
  addCommand,
  addRows,
  asConfigWrite,
  countLine,
  failureLine,
  fieldWrite,
  focusAfterDelete,
  isWriting,
  plainValues,
  pocketFailure,
  pocketRows,
  pocketWriting,
  rowFields,
  rowLine,
  type ToolRow,
  type ToolsView,
} from "@/lib/machineToolTable";
import { unitGutter } from "@/lib/unitGutter";

const TIP = "text-xs text-[var(--panel-muted-fg)]";
const PICK_BUTTON =
  "flex h-7 w-[160px] items-center justify-between gap-1 rounded-[5px] border border-[var(--field-border)] bg-[var(--field-bg)] px-2 text-xs text-[var(--toolbar-icon)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]";

const glyph = (kind: ToolKind) => () => <CncToolGlyph kind={kind} />;
const GLYPHS: Record<ToolKind, () => React.JSX.Element> = {
  flat: glyph("flat"),
  ball: glyph("ball"),
  v_bit: glyph("v_bit"),
  drill: glyph("drill"),
};

/** One committed field of a row: Enter, Tab or blur sends one write; the field keeps the typed
 * text while the write is on its way, after a refusal and after another owner was first. */
function ToolField({
  view,
  row,
  field,
  label,
  prefix,
  unit,
  shown,
  width,
  align,
  autoFocus,
  id,
  workbenches,
  onSent,
  onReturnFocus,
}: {
  view: ToolsView;
  row: ToolRow;
  field: string;
  label: string;
  prefix: string;
  unit: string;
  shown: string;
  width: number;
  align: "left" | "right";
  autoFocus: boolean;
  id: string;
  workbenches: WorkbenchesApi;
  onSent: () => void;
  onReturnFocus: () => void;
}) {
  const write = fieldWrite(view, row.number, field);
  const alert = useWriteAlert(write === null ? null : asConfigWrite(write));
  const [refusal, setRefusal] = useState("");
  const lineId = useId();
  const doubt = row.doubts[field];
  const refused = write?.state === "invalid";
  const words = refused ? (write?.text ?? "") : (alert ?? doubt ?? null);
  const writing = write?.state === "writing";
  return (
    <div className="flex flex-col">
      <EntryField
        label={label}
        prefix={prefix}
        shown={shown}
        mixed={false}
        suffix={unit || undefined}
        gutter={unit ? unitGutter(unit) : undefined}
        width={width}
        align={align}
        autoFocus={autoFocus}
        commitOnBlur
        busy={writing}
        keep={write !== null && write.state !== "lost"}
        flagged={refused || doubt !== undefined}
        flaggedBy={words === null ? undefined : lineId}
        messages={{ refused: refusal }}
        onReturnFocus={onReturnFocus}
        onSubmit={(text) => {
          onSent();
          const said = workbenches.machines.toolsEdit(id, { op: "set", number: row.number, field, text });
          if (said !== "") {
            setRefusal(said);
            return "invalid:refused";
          }
          const last = workbenches.machines.toolsView(id)?.write;
          return last?.state === "writing" && last.key === `${row.number}.${field}` ? "pending" : "committed";
        }}
      />
      {words === null ? null : (
        <span
          id={lineId}
          role={refused || alert !== null ? "alert" : undefined}
          className="mt-0.5 text-xs text-[var(--field-invalid)]"
          style={{ width }}
        >
          {words}
        </span>
      )}
    </div>
  );
}

/** The pocket of a row: the trigger names it, the list holds one line per pocket. */
function PocketPick({
  row,
  onPick,
  busy,
}: {
  row: ToolRow;
  onPick: (pocket: number) => void;
  busy: boolean;
}) {
  return (
    <InlinePickList
      label={row.pocketLabel ?? "No pocket"}
      ariaLabel="Pocket"
      listLabel="Pockets"
      name={`pocket-${row.number}`}
      dense
      className={`${PICK_BUTTON} ${busy ? "opacity-60" : ""}`}
      rows={pocketRows(row)}
      onPick={(id) => {
        if (!busy) onPick(Number(id));
      }}
    />
  );
}

function PlainBody({ row }: { row: ToolRow }) {
  const values = plainValues(row);
  return (
    <>
      {values.length === 0 ? null : <h4 className={`flex h-6 items-center ${SECTION_HEADING}`}>Cutting values</h4>}
      {values.map((line) => (
        <p key={line} className={`${TIP} tabular-nums`}>
          {line}
        </p>
      ))}
    </>
  );
}

function ToolRowView({
  view,
  row,
  id,
  workbenches,
  unfolded,
  added,
  arm,
  busyPocket,
  onFold,
  onSent,
  onDelete,
  onPocket,
  onReturnFocus,
}: {
  view: ToolsView;
  row: ToolRow;
  id: string;
  workbenches: WorkbenchesApi;
  unfolded: boolean;
  added: boolean;
  arm: ReturnType<typeof useDeleteArm>;
  busyPocket: boolean;
  onFold: () => void;
  onSent: () => void;
  onDelete: () => void;
  onPocket: (pocket: number) => void;
  onReturnFocus: () => void;
}) {
  const target = `tool-${row.number}`;
  const armed = arm.armed === target;
  const name = `T${row.number} ${row.name}`;
  const deleting = isWriting(view, "delete", String(row.number));
  const armLabel = `Press again to delete ${name}.`;
  const press = () => arm.press(target, armLabel, () => (onDelete(), ""));
  const field = (key: string, label: string, prefix: string, unit: string, shown: string, width: number, align: "left" | "right" = "right") => (
    <ToolField
      key={key}
      view={view}
      row={row}
      field={key}
      label={label}
      prefix={prefix}
      unit={unit}
      shown={shown}
      width={width}
      align={align}
      autoFocus={added && key === "number"}
      id={id}
      workbenches={workbenches}
      onSent={onSent}
      onReturnFocus={onReturnFocus}
    />
  );
  return (
    <li
      {...{ [ARM_ZONE]: target }}
      className={`flex flex-col gap-1 rounded-[5px] px-1 py-1 ${armed ? "bg-[var(--destructive-soft)]" : ""}`}
    >
      <div className="flex min-h-10 items-center gap-1 pointer-coarse:min-h-12">
        <button
          type="button"
          data-tool-row={row.number}
          aria-label={`T${row.number}, ${row.name}`}
          aria-description={rowLine(row)}
          aria-expanded={unfolded}
          className="flex min-w-0 flex-1 items-start gap-2 text-left outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
          onClick={onFold}
          onKeyDown={(event) => {
            if (!view.editable) return;
            if (event.key === "Delete" || (armed && event.key === "Enter")) {
              event.preventDefault();
              press();
            }
          }}
        >
          <span className="w-8 shrink-0 text-sm tabular-nums text-[var(--toolbar-icon)]">{`T${row.number}`}</span>
          <span className="flex min-w-0 flex-1 flex-col">
            <span className="truncate text-sm text-[var(--toolbar-icon)]">{row.name}</span>
            <span className={`${MUTED} truncate`}>{rowLine(row)}</span>
          </span>
        </button>
        {view.editable ? (
          <Tooltip side="left" content={armed ? armLabel : `Delete ${name}`}>
            <button
              type="button"
              tabIndex={-1}
              {...{ [ARM_TRASH]: target }}
              aria-label={armed ? armLabel : `Delete ${name}`}
              aria-busy={deleting || undefined}
              className={ICON}
              onClick={() => !deleting && press()}
            >
              <Trash2 {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        ) : null}
      </div>
      {unfolded ? (
        <div className="flex flex-col gap-1 border-l-2 border-[var(--editor-accent)] pl-3">
          {row.link === "library" ? <p className={TIP}>{`Library tool: ${row.libraryName ?? row.name}`}</p> : null}
          {row.link === "missing" ? <p className={TIP}>Not in your library</p> : null}
          {view.editable ? (
            <div className="flex flex-wrap gap-1">
              {field("number", "Tool number", "T", "", String(row.number), 160)}
              {view.hasChanger ? <PocketPick row={row} onPick={onPocket} busy={busyPocket} /> : null}
              {field("name", "Tool name", "Name", "", row.name, 324, "left")}
              {field("length_mm", "Length, mm", "Length", "mm", row.length === null ? "" : String(row.length), 160)}
              <h4 className={`flex h-6 w-full items-center ${SECTION_HEADING}`}>Cutting values</h4>
              {rowFields(row).map((f) => field(f.key, f.label, f.prefix, f.unit, f.shown, 160))}
            </div>
          ) : (
            <PlainBody row={row} />
          )}
        </div>
      ) : null}
    </li>
  );
}

/** The "+ Tool" button with its list under the bar (`ux-notes.md` 11.6). */
function AddBar({
  view,
  adding,
  onPick,
  children,
}: {
  view: ToolsView;
  adding: boolean;
  onPick: (id: string) => void;
  children: React.ReactNode;
}) {
  const bar = "flex h-11 w-full shrink-0 items-center gap-2 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--panel-bg)] p-2";
  const add = view.add;
  if (add === null) return <div className={bar}>{children}</div>;
  if (add.greyed !== null) {
    return (
      <div className={bar}>
        <Button size="bar" icon={Plus} aria-label="Add tool" aria-disabled aria-description={add.greyed} tooltip={add.greyed}>
          Tool
        </Button>
        {children}
      </div>
    );
  }
  return (
    <InlinePickList
      label="Add tool"
      listLabel="Tools to add"
      className=""
      closeOnOutside
      rows={addRows(add.library).map((r) => ({
        ...r,
        icon: GLYPHS[add.library.find((t) => `lib:${t.id}` === r.id)?.kind ?? "flat"],
      }))}
      onPick={onPick}
      listClassName="mx-2 max-h-[320px] max-w-[320px] overflow-y-auto rounded-[5px] p-1"
      renderTrigger={(trigger) => (
        <div className={bar}>
          <Button
            size="bar"
            icon={Plus}
            busy={adding}
            aria-label="Add tool"
            aria-expanded={trigger.open}
            aria-controls={trigger.controls}
            ref={trigger.buttonRef}
            onClick={trigger.press}
            onKeyDown={trigger.onKeyDown}
          >
            Tool
          </Button>
          {children}
        </div>
      )}
    />
  );
}

export function ToolsTab({
  id,
  view,
  workbenches,
  onReturnFocus,
}: {
  id: string;
  view: ToolsView;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
}) {
  const [unfolded, setUnfolded] = useState<number | null>(null);
  const [added, setAdded] = useState<number | null>(null);
  // The numbers the table had when "+ Tool" was picked: the row that appears is the new one.
  const [before, setBefore] = useState<number[] | null>(null);
  // The words of an edit the session did not make (a refusal before anything was sent).
  const [said, setSaid] = useState<string | null>(null);
  const arm = useDeleteArm();
  const region = useRef<HTMLDivElement>(null);
  const afterDelete = useRef<{ number: number; next: number | null } | null>(null);
  const configWrite = workbenches.machines.configWrite(id);
  const numbers = view.rows.map((r) => r.number);
  const writing = view.write?.state === "writing";
  const rowsKey = numbers.join(",");

  // The row an add made appears unfolded, its Number field selected.
  useEffect(() => {
    if (before === null) return;
    const fresh = numbers.find((n) => !before.includes(n));
    if (fresh !== undefined) {
      setUnfolded(fresh);
      setAdded(fresh);
      setBefore(null);
    } else if (!writing && view.write?.op !== "add") setBefore(null);
    // `numbers` is `rowsKey`.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [rowsKey, writing, before]);

  // After a delete the focus goes to the next row's button, else the previous, else "+ Tool".
  useEffect(() => {
    const done = afterDelete.current;
    if (done === null || numbers.includes(done.number)) return;
    afterDelete.current = null;
    const root = region.current;
    const to = done.next === null ? null : root?.querySelector<HTMLElement>(`[data-tool-row="${done.next}"]`);
    (to ?? root?.querySelector<HTMLElement>('button[aria-label="Add tool"]') ?? root)?.focus();
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [rowsKey]);

  // An unfolded row that left the table folds (deleted elsewhere); the focus in it goes to the region.
  useEffect(() => {
    if (unfolded !== null && !numbers.includes(unfolded)) {
      const focused = region.current?.contains(document.activeElement) && document.activeElement !== region.current;
      setUnfolded(null);
      if (focused && afterDelete.current === null) region.current?.focus();
    }
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [rowsKey]);

  const failure = said ?? pocketFailure(configWrite) ?? failureLine(view);
  const send = (command: object) => {
    const words = workbenches.machines.toolsEdit(id, command);
    setSaid(words === "" ? null : words);
    return words;
  };
  return (
    <div ref={region} role="region" aria-label="Tool table" tabIndex={-1} className="flex min-h-0 flex-1 flex-col overflow-y-auto outline-none">
      <AddBar
        view={view}
        adding={isWriting(view, "add")}
        onPick={(pick) => {
          setBefore(numbers);
          if (send(addCommand(pick)) !== "") setBefore(null);
        }}
      >
        <span className="ml-auto min-w-0 truncate text-[11px] text-[var(--panel-muted-fg)]">{countLine(view)}</span>
      </AddBar>
      {view.line === null ? null : (
        <p className={`${TIP} flex items-start gap-1 px-3 pt-2`}>
          {view.state === "newer" ? <Info size={12} className="mt-0.5 shrink-0" aria-hidden /> : null}
          {view.line}
        </p>
      )}
      {failure === null ? null : (
        <p role="alert" className="flex items-start gap-1 px-3 pt-2 text-xs text-[var(--destructive)]">
          <CircleAlert size={14} className="mt-px shrink-0" aria-hidden />
          {failure}
        </p>
      )}
      {view.rows.length === 0 ? null : (
        <ul aria-label="Tool table" className="flex flex-col px-2 py-1">
          {view.rows.map((row) => (
            <ToolRowView
              key={row.number}
              view={view}
              row={row}
              id={id}
              workbenches={workbenches}
              unfolded={unfolded === row.number}
              added={added === row.number}
              arm={arm}
              busyPocket={pocketWriting(configWrite)}
              onFold={() => {
                setAdded(null);
                setUnfolded(unfolded === row.number ? null : row.number);
              }}
              onSent={() => setSaid(null)}
              onDelete={() => {
                afterDelete.current = { number: row.number, next: focusAfterDelete(view.rows, row.number) };
                if (send({ op: "delete", number: row.number }) !== "") afterDelete.current = null;
              }}
              onPocket={(pocket) => {
                const words = workbenches.machines.toolsPocket(id, row.number, pocket);
                setSaid(words === "" ? null : words);
              }}
              onReturnFocus={onReturnFocus}
            />
          ))}
        </ul>
      )}
      <div role="status" aria-live="polite" className="sr-only">
        {arm.status}
      </div>
    </div>
  );
}
