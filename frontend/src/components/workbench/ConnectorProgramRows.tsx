import { ChevronDown, ChevronRight, House, Network, RadioTower } from "lucide-react";
import { type ReactNode, useId, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { EntryField } from "@/components/panel/EntryField";
import { ToggleButton } from "@/components/ui/toggle-button";
import { ToggleGroup, type ToggleOption } from "@/components/ui/toggle-group";
import {
  APPLIES_AT_NEXT_START,
  type Form,
  type Issue,
  NOBODY,
  type UsedBy,
  LOG_LEVELS,
  type LogLevel,
  KIND_NAMES,
  type MachineKind,
  nameValid,
  advancedChanged,
  formatCount,
  hostValid,
  parseCount,
  parsePort,
  rangeText,
  splitHostPaste,
} from "@/lib/connectorLaunch";
import { connector_form_parts } from "@/wasm-bindings/curvyo_editor_wasm.js";

export const TEXT_BUTTON =
  "flex h-7 items-center gap-1 rounded border border-[color-mix(in_srgb,var(--toolbar-icon)_40%,transparent)] px-2 text-xs text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:min-h-9";

/** Whether the Advanced fold is open: kept for the app session, not stored (UX notes section 8). */
let advancedOpen = false;

interface NumberRowProps {
  label: string;
  value: number;
  width: 132 | 228;
  issue: Issue;
  min: number;
  max: number;
  unit?: string;
  thousands?: boolean;
  onValue: (value: number) => void;
  onRefused: (issue: Issue, refused: boolean) => void;
  /** The connector refused this row's value (`specs/crx6` UX notes 3). */
  flagged?: boolean;
  flaggedBy?: string;
}

/** A whole-number field: a refused value stays in place with its range, the old value stays
 * committed, and Start waits for a fix (criteria 8 and 23). */
function NumberRow({ label, value, width, issue, min, max, unit, thousands, onValue, onRefused, flagged, flaggedBy }: NumberRowProps) {
  return (
    <EntryField
      flagged={flagged}
      flaggedBy={flaggedBy}
      label={unit ? `${label}, ${unit === "s" ? "seconds" : unit}` : label}
      prefix={label}
      shown={thousands ? formatCount(value) : String(value)}
      mixed={false}
      suffix={unit}
      width={width}
      inputMode="decimal"
      commitOnBlur
      onSubmit={(text) => {
        const parsed = parseCount(text);
        if (parsed === null || parsed < min || parsed > max) {
          onRefused(issue, true);
          return "invalid:field";
        }
        onRefused(issue, false);
        if (parsed === value) return "unchanged";
        onValue(parsed);
        return "committed";
      }}
      onClose={() => onRefused(issue, false)}
      messages={{ field: rangeText(issue) }}
      onReturnFocus={() => {}}
    />
  );
}

const HOST_MESSAGES = { field: "Enter a host name or IP address", zone: "Zone ids are not supported" };

/** The Host and Port rows of a network machine, where Baud rate stands for a serial port
 * (`specs/0173` UX notes 2.2). A pasted `host:port` changes both in one commit (NW4). */
export function NetworkRows({ form, onForm, onRefused, usedBy = NOBODY }: Pick<RowsProps, "form" | "onForm" | "onRefused" | "usedBy">) {
  const [refusal, setRefusal] = useState("");
  /** Another machine's address is refused in the field that completes it. */
  const taken = (host: string, port: string) => {
    const used = usedBy.network(host, port);
    setRefusal(used);
    onRefused("used", used !== "");
    return used !== "";
  };
  const close = (issue: Issue) => {
    onRefused(issue, false);
    onRefused("used", false);
  };
  return (
    <div className="flex flex-col gap-1">
      <EntryField
        label="Network machine host"
        prefix="Host"
        shown={form.host}
        mixed={false}
        width={228}
        align="left"
        inputMode="text"
        commitOnBlur
        onSubmit={(text) => {
          const split = splitHostPaste(text);
          if ("error" in split) {
            onRefused("hostInvalid", true);
            return "invalid:zone";
          }
          if (split.host !== "" && !hostValid(split.host)) {
            onRefused("hostInvalid", true);
            return "invalid:field";
          }
          const networkPort = split.port ?? form.networkPort;
          onRefused("hostInvalid", false);
          if (taken(split.host, networkPort)) return "invalid:used";
          if (split.host === form.host && networkPort === form.networkPort) return "unchanged";
          onForm({ ...form, host: split.host, networkPort });
          return "committed";
        }}
        onClose={() => close("hostInvalid")}
        messages={{ ...HOST_MESSAGES, used: refusal }}
        onReturnFocus={() => {}}
      />
      <EntryField
        label="Network machine port"
        prefix="Port"
        shown={form.networkPort}
        mixed={false}
        width={112}
        align="right"
        inputMode="decimal"
        commitOnBlur
        onSubmit={(text) => {
          const plain = text.trim();
          if (plain !== "" && parsePort(plain) === null) {
            onRefused("networkPort", true);
            return "invalid:field";
          }
          onRefused("networkPort", false);
          if (taken(form.host, plain)) return "invalid:used";
          if (plain === form.networkPort) return "unchanged";
          onForm({ ...form, networkPort: plain });
          return "committed";
        }}
        onClose={() => close("networkPort")}
        messages={{ field: rangeText("networkPort"), used: refusal }}
        onReturnFocus={() => {}}
      />
    </div>
  );
}

/** The machine kind row (`specs/crx6` UX notes 2.1): Laser or Mill, Left and Right move and select. */
export function MachineKindRow({ form, onForm }: { form: Form; onForm: (next: Form) => void }) {
  return (
    <ToggleGroup
      label="Machine kind"
      options={KIND_OPTIONS}
      value={form.machineKind}
      onChange={(machineKind) => onForm({ ...form, machineKind })}
      itemWidth={112}
      onReturnFocus={() => {}}
    />
  );
}

const KIND_OPTIONS: readonly ToggleOption<MachineKind>[] = (["beam", "mill"] as const).map((kind) => ({
  value: kind,
  label: KIND_NAMES[kind],
  tooltip: "",
  icon: null,
  text: KIND_NAMES[kind],
}));

/** The Baud rate row of a serial port. */
export function BaudRow({ form, onForm, onRefused, flagged, failureId }: Pick<RowsProps, "form" | "onForm" | "onRefused" | "flagged" | "failureId">) {
  return (
    <NumberRow
      label="Baud rate"
      value={form.baud}
      width={228}
      issue="baud"
      flagged={flagged === "baud"}
      flaggedBy={failureId}
      min={1}
      max={4_000_000}
      thousands
      onValue={(baud) => onForm({ ...form, baud })}
      onRefused={onRefused}
    />
  );
}

/** The connector's Name row. */
function NameRow({ form, onForm, onRefused, flagged, failureId }: Pick<RowsProps, "form" | "onForm" | "onRefused" | "flagged" | "failureId">) {
  return (
    <EntryField
      flagged={flagged === "name"}
      flaggedBy={failureId}
      label="Connector name"
      prefix="Name"
      shown={form.name}
      mixed={false}
      width={228}
      align="left"
      inputMode="text"
      commitOnBlur
      onSubmit={(text) => {
        if (!nameValid(text)) {
          onRefused("name", true);
          return "invalid:field";
        }
        onRefused("name", false);
        if (text === form.name) return "unchanged";
        onForm({ ...form, name: text });
        return "committed";
      }}
      onClose={() => onRefused("name", false)}
      messages={{ field: rangeText("name") }}
      onReturnFocus={() => {}}
    />
  );
}

interface RowsProps {
  form: Form;
  onForm: (next: Form) => void;
  onListenPort: (port: number) => void;
  onRefused: (issue: Issue, refused: boolean) => void;
  /** The Controller row of this form (a pick with Detect ports, or the browser's pair). */
  serial: ReactNode;
  /** The Machine kind row, the first of the machine's rows. */
  kind?: ReactNode;
  /** The Machine pick, between the connector's rows and the machine's (`specs/0177` ux-notes
   * 5.3); Log level then joins the connector's rows. */
  pick?: ReactNode;
  /** No machine is bound: the machine's rows are absent. */
  unbound?: boolean;
  /** The row the connector refused after an Apply. */
  flagged?: Issue | null;
  /** The id of the failure line the flagged row points at. */
  failureId?: string;
  /** Another computer's connector: Listen port, Reachable and Announce are not shown (UX notes X4). */
  remote?: boolean;
  /** The file differs from what the running connector started with in Listen port, Reachable or
   * Announce, which only a start brings (`specs/0177` criterion 59). */
  nextStart?: boolean;
  /** Who drives a device already. */
  usedBy?: UsedBy;
  /** A fixed machine: the connection and the baud rate are text rows above, not rows here (`specs/crx6` slice 2). */
  frozen?: boolean;
}

/** The rows of the form in their two parts (`specs/0177` ux-notes 6.1): the connector's Name,
 * Listen port, Reachable and, beside a Machine pick, Log level; then the pick and the machine's
 * kind, controller, Baud rate, Require Home and the Advanced fold. */
export function ProgramRows({ form, onForm, onListenPort, onRefused, serial, kind, pick, unbound = false, remote = false, frozen = false, flagged = null, failureId, nextStart = false, usedBy }: RowsProps) {
  const [open, setOpen] = useState(advancedOpen);
  const regionId = useId();
  const parts = JSON.parse(connector_form_parts(!remote, pick !== undefined, unbound)) as { name: boolean; logLevel: boolean; machine: boolean };
  // Log level is told by its own row where it stands above.
  const changed = advancedChanged(form).filter((row) => row !== "Log level" || !parts.logLevel);
  const fake = form.controller === "fake";
  const network = form.controller === "network";
  const logLevel = (
    <InlinePickList
      label={`Log level: ${LOG_LEVELS.find((l) => l.id === form.logLevel)?.name ?? "Info"}`}
      className={`${TEXT_BUTTON} w-[228px] justify-between`}
      rows={LOG_LEVELS.map((l) => ({ id: l.id, name: l.name, detail: "" }))}
      onPick={(id) => onForm({ ...form, logLevel: id as LogLevel })}
    />
  );
  return (
    <div className="flex flex-col gap-1">
      {parts.name && !frozen ? <NameRow form={form} onForm={onForm} onRefused={onRefused} flagged={flagged} failureId={failureId} /> : null}
      {pick === undefined ? kind : null}
      {remote ? null : (
      <div className="flex items-start gap-1">
        <NumberRow
          label="Listen port"
          value={form.listenPort}
          width={132}
          issue="listenPort"
          min={1}
          max={65_535}
          onValue={onListenPort}
          onRefused={onRefused}
        />
        <ToggleButton
          look="icon"
          icon={Network}
          label="Reachable from other computers"
          tooltip="Reachable from other computers"
          pressed={form.reachable}
          onPressedChange={(reachable) => onForm({ ...form, reachable })}
        />
        {form.reachable ? (
          <ToggleButton
            look="icon"
            icon={RadioTower}
            label="Announce on the local network"
            tooltip="Announce on the local network"
            pressed={form.advertise}
            onPressedChange={(advertise) => onForm({ ...form, advertise })}
          />
        ) : null}
      </div>
      )}
      {remote ? null : (
        <p role="status" className={`text-xs text-[var(--panel-muted-fg)] ${nextStart ? "" : "-mb-1"}`}>
          {nextStart ? APPLIES_AT_NEXT_START : null}
        </p>
      )}
      {parts.logLevel ? logLevel : null}
      {pick}
      {!parts.machine ? null : (
      <>
      {pick === undefined ? null : kind}
      {frozen ? null : serial}
      {network && !frozen ? <NetworkRows form={form} onForm={onForm} onRefused={onRefused} usedBy={usedBy} /> : null}
      {fake || network || frozen ? null : (
        <BaudRow form={form} onForm={onForm} onRefused={onRefused} flagged={flagged} failureId={failureId} />
      )}
      <ToggleButton
        icon={House}
        label="Require Home before a job"
        pressed={form.requireHome}
        onPressedChange={(requireHome) => onForm({ ...form, requireHome })}
      />
      <button
        type="button"
        aria-expanded={open}
        aria-controls={regionId}
        aria-description={changed.length > 0 && !open ? `Changed: ${changed.join(", ")}` : undefined}
        className="flex h-7 items-center gap-1 text-[11px] font-semibold text-[var(--panel-muted-fg)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:min-h-9"
        onClick={() => {
          advancedOpen = !open;
          setOpen(!open);
        }}
      >
        {open ? <ChevronDown size={14} strokeWidth={1.5} absoluteStrokeWidth aria-hidden /> : <ChevronRight size={14} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />}
        Advanced
        {changed.length > 0 && !open ? (
          <span aria-hidden className="size-1.5 rounded-full bg-[var(--editor-accent)] ring-1 ring-[var(--panel-bg)]" />
        ) : null}
      </button>
      {open ? (
        <div id={regionId} className="flex flex-col gap-1">
          {fake ? null : (
            <NumberRow
              label="Homing timeout"
              value={form.homingTimeout}
              width={228}
              issue="homingTimeout"
              flagged={flagged === "homingTimeout"}
              flaggedBy={failureId}
              min={10}
              max={3600}
              unit="s"
              onValue={(homingTimeout) => onForm({ ...form, homingTimeout })}
              onRefused={onRefused}
            />
          )}
          {parts.logLevel ? null : logLevel}
        </div>
      ) : null}
      </>
      )}
    </div>
  );
}
