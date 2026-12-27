// The entry parts of one tool row (`specs/cac8` slice 4, `ux-notes.md` 11.4, 11.5): a committed
// field and the pocket pick. Every word comes from the session.
import { LoaderCircle } from "lucide-react";
import { useId, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { EntryField } from "@/components/panel/EntryField";
import { GLYPH } from "@/components/ui/looks";
import { useWriteAlert } from "@/hooks/useWriteAlert";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import {
  asConfigWrite,
  fieldWrite,
  pocketRows,
  type ToolRow,
  type ToolsView,
} from "@/lib/machineToolTable";
import { unitGutter } from "@/lib/unitGutter";

export const TIP = "text-xs text-[var(--panel-muted-fg)]";
const PICK_BUTTON =
  "flex h-7 w-[160px] items-center justify-between gap-1 rounded-[5px] border border-[var(--field-border)] bg-[var(--field-bg)] px-2 text-xs text-[var(--toolbar-icon)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]";

/** One committed field of a row: Enter, Tab or blur sends one write; the field keeps the typed
 * text while the write is on its way, after a refusal and after another owner was first. */
export function ToolField({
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
  onRename,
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
  onRename: (to: number) => void;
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
          const said = workbenches.machines.toolsEdit(id, {
            op: "set",
            number: row.number,
            field,
            text,
          });
          if (said !== "") {
            setRefusal(said);
            return "invalid:refused";
          }
          if (field === "number") onRename(Number(text.trim()));
          const last = workbenches.machines.toolsView(id)?.write;
          return last?.state === "writing" &&
            last.key === `${row.number}.${field}`
            ? "pending"
            : "committed";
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
export function PocketPick({
  row,
  onPick,
  busy,
}: {
  row: ToolRow;
  onPick: (pocket: number) => void;
  busy: boolean;
}) {
  return (
    <div className="relative">
      {busy ? (
        <LoaderCircle
          {...GLYPH}
          aria-hidden
          className="pointer-events-none absolute right-6 top-1.5 motion-safe:animate-spin"
        />
      ) : null}
      <InlinePickList
        label={row.pocketLabel ?? ""}
        ariaLabel="Pocket"
        listLabel="Pockets"
        name={`pocket-${row.number}`}
        dense
        busy={busy}
        className={`${PICK_BUTTON} ${busy ? "opacity-60" : ""}`}
        rows={pocketRows(row)}
        onPick={(id) => {
          if (!busy) onPick(Number(id));
        }}
      />
    </div>
  );
}
