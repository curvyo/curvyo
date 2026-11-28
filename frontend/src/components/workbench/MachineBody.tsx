import { Crosshair, MoveVertical, ToggleRight, Wind, Zap } from "lucide-react";
import { useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { EntryField } from "@/components/panel/EntryField";
import { ToggleButton } from "@/components/ui/toggle-button";
import { Tooltip } from "@/components/ui/tooltip";
import { ConnectorGroup } from "@/components/workbench/ConnectorGroup";
import { MachineSizeOffer } from "@/components/workbench/MachineSizeOffer";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { machineFieldLines } from "@/lib/machineFieldLines";
import type { MachineConnection, MachineField, MachineRow } from "@/lib/machinesView";
import { unitGutter } from "@/lib/unitGutter";

/** The symbol of a machine's on/off setting, as the laser's Machine block had them (`0164`). */
const SWITCH_GLYPHS: Readonly<Record<string, typeof Zap>> = {
  laser_mode: Zap,
  motorised_z: MoveVertical,
  air_assist: Wind,
  focus_pulse: Crosshair,
};

const HEADING = "text-[11px] font-semibold text-[var(--panel-muted-fg)]";
const TEXT_BUTTON =
  "flex h-7 items-center gap-1 rounded border border-[color-mix(in_srgb,var(--toolbar-icon)_40%,transparent)] px-2 text-xs text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:min-h-9";
const CORNERS = [
  { id: "top_left", name: "Top left" },
  { id: "top_right", name: "Top right" },
  { id: "bottom_left", name: "Bottom left" },
  { id: "bottom_right", name: "Bottom right" },
];
/** Update pages ignores presses for its first 400 ms (UX unify 4.5). */
const FOLLOW_GUARD_MS = 400;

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
  const set = (text: string) => {
    const result = workbenches.machines.set(row.id, field.key, text);
    setNotice(result.notice ?? null);
    return result.error;
  };
  if (field.greyed !== undefined) {
    // Greyed in place at 40 % with its cause, its value kept (`specs/0118` W62).
    return (
      <Tooltip side="left" content={<><div>{field.label}</div><div className="text-muted-foreground">{field.greyed}</div></>}>
        <div aria-disabled="true" aria-description={field.greyed} className="flex items-baseline justify-between gap-2 opacity-40">
          <span className="text-xs text-[var(--panel-muted-fg)]">{field.label}</span>
          <span className="text-[13px] tabular-nums text-[var(--toolbar-icon)]">
            {field.kind === "switch" ? (field.value === "on" ? "On" : "Off") : field.value}
            {field.unit && field.kind !== "switch" ? ` ${field.unit}` : ""}
          </span>
        </div>
      </Tooltip>
    );
  }
  if (field.kind === "text") {
    return (
      <div className="flex items-baseline justify-between gap-2">
        <span className="text-xs text-[var(--panel-muted-fg)]">{field.label}</span>
        <span className="text-[13px] tabular-nums text-[var(--toolbar-icon)]">
          {field.value}
          {field.unit && field.value ? ` ${field.unit}` : ""}
        </span>
      </div>
    );
  }
  if (field.kind === "switch") {
    return (
      <ToggleButton
        icon={SWITCH_GLYPHS[field.key] ?? ToggleRight}
        label={field.label}
        pressed={field.value === "on"}
        onPressedChange={(on) => set(on ? "on" : "off")}
        onReturnFocus={onReturnFocus}
      />
    );
  }
  if (field.kind === "corner") {
    return (
      <InlinePickList
        label={`Origin: ${CORNERS.find((c) => c.id === field.value)?.name ?? field.value}`}
        className={TEXT_BUTTON + " w-full justify-between"}
        rows={CORNERS.filter((c) => field.choices?.includes(c.id) ?? true).map((c) => ({ id: c.id, name: c.name, detail: "" }))}
        onPick={(id) => set(id)}
      />
    );
  }
  return (
    <div className="flex flex-col gap-0.5">
      <EntryField
        label={field.unit ? `${field.label}, ${field.unit}` : field.label}
        prefix={field.label}
        shown={field.value}
        mixed={false}
        suffix={field.unit || undefined}
        gutter={unitGutter(field.unit)}
        width={width}
        onSubmit={(text) => {
          const error = set(text);
          if (error === undefined) return "committed";
          setFieldError(error || "Enter a number.");
          return "invalid:field";
        }}
        messages={{ field: fieldError }}
        onReturnFocus={onReturnFocus}
        commitOnBlur
        align={free ? "left" : "right"}
        inputMode={free ? "text" : "decimal"}
      />
      {notice ? <p className="text-[11px] text-[var(--panel-muted-fg)]">{notice}</p> : null}
    </div>
  );
}

/** The Connection group of a maker's laser (`0064`, UX unify 4.2): a library write on commit,
 * no undo step; the connector's state under it. */
function ConnectionGroup({
  row,
  connection,
  onCommit,
}: {
  row: MachineRow;
  connection: MachineConnection;
  onCommit: (address: string, port: string, baud: number) => string;
}) {
  const [notice, setNotice] = useState("");
  const { connector_address: address, controller_port: port, baud_rate: baud } = connection;
  const commit = (a: string, p: string, b: number) => {
    setNotice(onCommit(a, p, b));
    return "committed" as const;
  };
  return (
    <section aria-label="Connection" className="mt-1 flex flex-col gap-2">
      <h3 className={HEADING}>Connection</h3>
      <EntryField
        label="Connector address"
        prefix="Connector"
        shown={address}
        mixed={false}
        width={228}
        align="left"
        inputMode="text"
        onSubmit={(text) => commit(text, port, baud)}
        messages={{}}
        onReturnFocus={() => {}}
        commitOnBlur
      />
      <EntryField
        label="Controller port"
        prefix="Port"
        shown={port}
        mixed={false}
        width={228}
        align="left"
        inputMode="text"
        onSubmit={(text) => commit(address, text, baud)}
        messages={{}}
        onReturnFocus={() => {}}
        commitOnBlur
      />
      <EntryField
        label="Baud rate"
        prefix="Baud rate"
        shown={String(baud)}
        mixed={false}
        width={228}
        inputMode="decimal"
        onSubmit={(text) => {
          const value = Number(text.replace(/,/g, ""));
          return Number.isFinite(value) ? commit(address, port, value) : "invalid:field";
        }}
        messages={{ field: "Enter a number." }}
        onReturnFocus={() => {}}
        commitOnBlur
      />
      {notice ? <p className="text-[11px] text-[var(--panel-muted-fg)]">{notice}</p> : null}
      <ConnectorGroup profileId={row.id} address={address.trim()} />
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
      className="flex flex-col gap-2 rounded-md p-2"
      style={{ background: "var(--toolbar-bg)" }}
      onKeyDown={(event) => event.key === "Escape" && workbenches.machines.keep()}
    >
      <p role="status" className="text-xs text-[var(--toolbar-icon)]">
        {sentence}
      </p>
      <div className="grid grid-cols-2 gap-2">
        <button type="button" className={TEXT_BUTTON + " justify-center"} onClick={() => workbenches.machines.keep()}>
          Keep pages
        </button>
        <button
          type="button"
          className="flex h-7 items-center justify-center rounded bg-[var(--toolbar-icon-active-bg)] px-2 text-xs text-[var(--toolbar-icon-active-fg)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:min-h-9"
          onClick={() => {
            if (Date.now() - shownSince >= FOLLOW_GUARD_MS) workbenches.machines.follow();
          }}
        >
          Update pages
        </button>
      </div>
    </div>
  );
}

/**
 * The unfolded body of a maker's machine (UX unify 4.2, 4.3, 4.5): the family's fields with the
 * 4.3 pairs side by side, the laser's Machine size offer under Height, the offer to update the
 * pages, then the Connection group.
 */
export function MachineBody({
  row,
  workbenches,
  onReturnFocus,
  follow,
}: {
  row: MachineRow;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
  follow: { sentence: string } | null;
}) {
  const number = (key: string) => Number(row.fields.find((f) => f.key === key)?.value ?? "0");
  return (
    <div className="flex flex-col gap-2 border-l-2 border-[var(--editor-accent)] py-2 pl-4" data-machine-body>
      {machineFieldLines(row.fields).map((line) => (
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
          {line.fields.some((f) => f.key === "height") && row.connection ? (
            <MachineSizeOffer
              profileId={row.id}
              address={row.connection.connector_address.trim()}
              unit="mm"
              api={workbenches.machines.sizeApi(row.id)}
              width={number("width")}
              height={number("height")}
              onFocusProfile={() => {}}
              onUsed={() => {}}
            />
          ) : null}
        </div>
      ))}
      {follow ? <FollowBlock sentence={follow.sentence} workbenches={workbenches} /> : null}
      {row.connection ? (
        <ConnectionGroup
          row={row}
          connection={row.connection}
          onCommit={(address, port, baud) => workbenches.machines.setConnection(row.id, address, port, baud)}
        />
      ) : null}
    </div>
  );
}
