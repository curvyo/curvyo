// One row of the Tools tab (`specs/cac8` slice 4, `ux-notes.md` 11.3, 11.4): folded it reads as
// two lines, unfolded an owner edits it and anyone else reads its values.
import { LoaderCircle, Trash2 } from "lucide-react";

import { GLYPH, SECTION_HEADING } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { ARMED_ICON, ICON, MUTED } from "@/components/workbench/cncTabParts";
import { ARM_TRASH, ARM_ZONE, type useDeleteArm } from "@/hooks/useDeleteArm";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import {
  isWriting,
  rowFields,
  type ToolRow,
  type ToolsView,
} from "@/lib/machineToolTable";

import { PocketPick, TIP, ToolField } from "./ToolFields";

function PlainBody({ row, hasChanger }: { row: ToolRow; hasChanger: boolean }) {
  const values = row.plainValues;
  return (
    <>
      {hasChanger ? (
        <p className={`${TIP} tabular-nums`}>{row.pocketLabel}</p>
      ) : null}
      {row.lengthLine === null ? null : (
        <p className={`${TIP} tabular-nums`}>{row.lengthLine}</p>
      )}
      {values.length === 0 ? null : (
        <h4 className={`flex h-6 items-center ${SECTION_HEADING}`}>
          Cutting values
        </h4>
      )}
      {values.map((line) => (
        <p key={line} className={`${TIP} tabular-nums`}>
          {line}
        </p>
      ))}
    </>
  );
}

export function ToolRowView({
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
  onRename,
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
  onRename: (to: number) => void;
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
  const field = (
    key: string,
    label: string,
    prefix: string,
    unit: string,
    shown: string,
    width: number,
    align: "left" | "right" = "right",
  ) => (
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
      onRename={onRename}
      onReturnFocus={onReturnFocus}
    />
  );
  return (
    <li
      {...{ [ARM_ZONE]: target }}
      className={`flex flex-col gap-1 rounded-[5px] px-1 py-1 ${armed ? "bg-[var(--destructive-soft)]" : ""}`}
    >
      <div className="flex min-h-10 items-center gap-1 pointer-coarse:min-h-11">
        <button
          type="button"
          data-tool-row={row.number}
          aria-label={`T${row.number}, ${row.name}`}
          aria-description={row.description}
          aria-expanded={unfolded}
          className="flex min-w-0 flex-1 items-start gap-2 text-left outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
          onClick={onFold}
          onKeyDown={(event) => {
            if (!view.editable || deleting) return;
            if (event.key === "Delete" || (armed && event.key === "Enter")) {
              event.preventDefault();
              press();
            }
          }}
        >
          <span className="w-8 shrink-0 text-sm tabular-nums text-[var(--toolbar-icon)]">{`T${row.number}`}</span>
          <span className="flex min-w-0 flex-1 flex-col">
            <span className="truncate text-sm text-[var(--toolbar-icon)]">
              {row.name}
            </span>
            <span className={`${MUTED} truncate`}>{row.line2}</span>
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
              className={armed ? ARMED_ICON : ICON}
              onClick={() => !deleting && press()}
            >
              {deleting ? (
                <LoaderCircle
                  {...GLYPH}
                  aria-hidden
                  className="motion-safe:animate-spin"
                />
              ) : (
                <Trash2 {...GLYPH} aria-hidden />
              )}
            </button>
          </Tooltip>
        ) : null}
      </div>
      {unfolded ? (
        <div className="flex flex-col gap-1 border-l-2 border-[var(--editor-accent)] pl-3">
          {row.linkLine === null ? null : <p className={TIP}>{row.linkLine}</p>}
          {view.editable ? (
            <div className="flex flex-wrap gap-1">
              {field("number", "Tool number", "T", "", String(row.number), 160)}
              {view.hasChanger ? (
                <PocketPick row={row} onPick={onPocket} busy={busyPocket} />
              ) : null}
              {field("name", "Tool name", "Name", "", row.name, 324, "left")}
              {field(
                "length_mm",
                "Length, mm",
                "Length",
                "mm",
                row.length === null ? "" : String(row.length),
                160,
              )}
              <h4 className={`flex h-6 w-full items-center ${SECTION_HEADING}`}>
                Cutting values
              </h4>
              {rowFields(row).map((f) =>
                field(f.key, f.label, f.prefix, f.unit, f.shown, 160),
              )}
            </div>
          ) : (
            <PlainBody row={row} hasChanger={view.hasChanger} />
          )}
        </div>
      ) : null}
    </li>
  );
}
