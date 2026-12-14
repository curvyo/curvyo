// The Jog tab's Devices group (`specs/3q0n-machine-setup-and-jog` slice 5, UX notes section 9): the
// keyboard and each gamepad seen in this window, each with its own Arm toggle and state line, and a
// gamepad's mapping. The arm rules are the session's machine; this draws what it says.
import { ChevronDown, ChevronRight, CircleAlert, Gamepad2, Keyboard, Server } from "lucide-react";
import { useId, useState } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { BUTTON_BASE, SECTION_HEADING } from "@/components/ui/looks";
import { ToggleGroup } from "@/components/ui/toggle-group";
import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH, SMALL } from "@/components/workbench/machineStyles";
import type { JogDevices } from "@/hooks/useJogDevices";
import type { DeviceRow } from "@/lib/jogDeviceDriver";
import { type Mapping, deadzoneOf, mappingSummary } from "@/lib/jogDevices";
import { HOOK_NAME, hookAnnouncement, hookLine } from "@/lib/jogHook";

const MESSAGES = { range: "5 to 50" } as const;

interface RowProps {
  row: DeviceRow;
  /** Why Arm is greyed, or `null`. */
  cause: string | null;
  zColumn: boolean;
  devices: JogDevices;
  onReturnFocus: () => void;
}

function DeviceRowLine({ row, cause, zColumn, devices, onReturnFocus }: RowProps) {
  const id = useId();
  const keyboard = row.id === "keyboard";
  const armed = row.view.armed;
  const gone = !row.view.present;
  const why = armed ? null : gone ? "Not found" : cause;
  const Glyph = keyboard ? Keyboard : Gamepad2;
  const [open, setOpen] = useState(false);
  const index = row.id === "keyboard" ? -1 : row.id.gamepad;
  const press = () => {
    if (armed) devices.disarm(row.id);
    else if (why === null) devices.arm(row.id);
  };
  const look = armed
    ? "border-[var(--armed-accent)] bg-[var(--armed-accent)] text-white"
    : "border-[var(--field-border)] bg-transparent text-[var(--toolbar-icon)] not-aria-disabled:hover:bg-[var(--editor-accent-hover)] aria-disabled:opacity-40";
  return (
    <li className="flex flex-col" data-device={row.key}>
      <div className="flex h-10 items-center gap-2">
        <Glyph {...GLYPH} className={gone ? "text-[var(--panel-muted-fg)]" : "text-[var(--toolbar-icon)]"} aria-hidden />
        <div className="flex min-w-0 flex-1 flex-col justify-center">
          <span id={`${id}-name`} className={`truncate text-sm ${gone ? "text-[var(--panel-muted-fg)]" : "text-[var(--toolbar-icon)]"}`}>
            {row.name}
          </span>
          {row.line !== "" ? (
            <span data-device-line className="truncate text-xs text-[var(--panel-muted-fg)]">
              {row.line}
            </span>
          ) : null}
        </div>
        <Tooltip
          side="top"
          content={
            why === null ? null : (
              <>
                <div>{armed ? "Disarm" : "Arm"}</div>
                <div className="text-muted-foreground">{why}</div>
              </>
            )
          }
        >
          <button
            type="button"
            data-arm={row.key}
            aria-pressed={armed}
            aria-disabled={why !== null}
            aria-labelledby={`${id}-word ${id}-name`}
            aria-describedby={why === null ? undefined : `${id}-cause`}
            className={`${BUTTON_BASE} h-7 w-[76px] shrink-0 justify-center gap-1 border px-2 text-xs ${look}`}
            onClick={press}
          >
            <Glyph {...SMALL} aria-hidden />
            <span id={`${id}-word`}>{armed ? "Armed" : "Arm"}</span>
          </button>
        </Tooltip>
        {why === null ? null : (
          <span id={`${id}-cause`} className="sr-only">
            {why}
          </span>
        )}
      </div>
      {!keyboard && row.mapping !== null ? (
        <MappingRow
          id={`${id}-mapping`}
          mapping={row.mapping}
          zColumn={zColumn}
          open={open}
          onOpen={setOpen}
          onChange={(next) => devices.setMapping(index, next)}
          onReturnFocus={onReturnFocus}
        />
      ) : null}
    </li>
  );
}

interface MappingProps {
  id: string;
  mapping: Mapping;
  zColumn: boolean;
  open: boolean;
  onOpen: (open: boolean) => void;
  onChange: (mapping: Mapping) => void;
  onReturnFocus: () => void;
}

function MappingRow({ id, mapping, zColumn, open, onOpen, onChange, onReturnFocus }: MappingProps) {
  const Chevron = open ? ChevronDown : ChevronRight;
  const row = "flex h-8 items-center gap-2";
  const label = "w-24 shrink-0 text-xs text-[var(--panel-muted-fg)]";
  return (
    <div className="ml-7 flex flex-col">
      <div className="flex h-7 items-center gap-1">
        <button
          type="button"
          aria-expanded={open}
          aria-controls={id}
          className="flex h-7 items-center gap-1 rounded-[2px] px-1 text-xs text-[var(--toolbar-icon)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
          onClick={() => onOpen(!open)}
        >
          <Chevron {...SMALL} aria-hidden />
          Mapping
        </button>
        <span className="truncate text-xs text-[var(--panel-muted-fg)]">{mappingSummary(mapping, zColumn)}</span>
      </div>
      {open ? (
        <div id={id} className="flex flex-col pb-1">
          <div className={row}>
            <span className={label}>X Y from</span>
            <ToggleGroup
              label="X Y from"
              options={[
                { value: "left_stick", label: "Left stick", tooltip: "", icon: null, text: "Left stick", width: 80 },
                { value: "d_pad", label: "D-pad", tooltip: "", icon: null, text: "D-pad", width: 64 },
              ]}
              value={mapping.xy}
              onChange={(xy) => onChange({ ...mapping, xy })}
              itemWidth={72}
              onReturnFocus={() => {}}
            />
          </div>
          {zColumn ? (
            <div className={row}>
              <span className={label}>Z from</span>
              <ToggleGroup
                label="Z from"
                options={[
                  { value: "triggers", label: "Triggers", tooltip: "", icon: null, text: "Triggers", width: 72 },
                  { value: "right_stick", label: "Right stick", tooltip: "", icon: null, text: "Right stick", width: 84 },
                ]}
                value={mapping.z}
                onChange={(z) => onChange({ ...mapping, z })}
                itemWidth={78}
                onReturnFocus={() => {}}
              />
            </div>
          ) : null}
          <div className={row}>
            <span className={label}>Deadzone</span>
            <EntryField
              label="Deadzone"
              shown={String(Math.round(mapping.deadzone * 100))}
              mixed={false}
              suffix="%"
              width={88}
              align="right"
              inputMode="decimal"
              messages={MESSAGES}
              onSubmit={(text) => {
                const deadzone = deadzoneOf(text);
                if (deadzone === null) return "invalid:range";
                if (Math.abs(deadzone - mapping.deadzone) < 1e-9) return "unchanged";
                onChange({ ...mapping, deadzone });
                return "committed";
              }}
              onReturnFocus={onReturnFocus}
              commitOnBlur
            />
          </div>
          <div className={row}>
            <span className={label}>Step button</span>
            <ToggleGroup
              label="Step button"
              options={(["a", "b", "x", "y"] as const).map((value) => ({
                value,
                label: value.toUpperCase(),
                tooltip: "",
                icon: null,
                text: value.toUpperCase(),
              }))}
              value={mapping.step}
              onChange={(step) => onChange({ ...mapping, step })}
              itemWidth={32}
              onReturnFocus={() => {}}
            />
          </div>
        </div>
      ) : null}
    </div>
  );
}

/** The connector's jog device: the connector's name while it is armed, `null` otherwise. Read only. */
function HookRow({ connector }: { connector: string | null }) {
  return (
    <li className="flex h-10 items-center gap-2" data-device="hook">
      <Server {...GLYPH} className="text-[var(--toolbar-icon)]" aria-hidden />
      <div className="flex min-w-0 flex-1 flex-col justify-center">
        <span className="truncate text-sm text-[var(--toolbar-icon)]">{HOOK_NAME}</span>
        <span data-device-line className="truncate text-xs text-[var(--panel-muted-fg)]">
          {hookLine(connector)}
        </span>
      </div>
    </li>
  );
}

interface Props {
  devices: JogDevices;
  /** The connector's name while its own jog device is armed; `null` when it is not. */
  hook: string | null;
  /** The first cause that greys every Arm, or `null`. */
  cause: string | null;
  zColumn: boolean;
  onReturnFocus: () => void;
}

export function DevicesSection({ devices, hook, cause, zColumn, onReturnFocus }: Props) {
  // Said once when the connector's state changes (the render-time update pattern).
  const [wasArmed, setWasArmed] = useState(hook !== null);
  const [said, setSaid] = useState("");
  if ((hook !== null) !== wasArmed) {
    setWasArmed(hook !== null);
    setSaid(hookAnnouncement(hook !== null));
  }
  return (
    <section aria-labelledby="jog-devices-heading" className="mt-3 flex flex-col gap-1">
      <div className="flex h-8 items-center">
        <h3 id="jog-devices-heading" className={SECTION_HEADING}>
          Devices
        </h3>
      </div>
      {devices.lost !== null ? (
        <p role="alert" data-line-failure className="flex items-start gap-1 text-xs text-[var(--destructive)] [overflow-wrap:anywhere]">
          <CircleAlert {...SMALL} className="mt-0.5 shrink-0" aria-hidden />
          <span>{devices.lost}</span>
        </p>
      ) : null}
      {devices.supportsGamepads ? null : (
        <p className="text-xs text-[var(--panel-muted-fg)]">No gamepad support in this window</p>
      )}
      <ul className="m-0 flex list-none flex-col p-0">
        {devices.rows.map((row) => (
          <DeviceRowLine key={row.key} row={row} cause={cause} zColumn={zColumn} devices={devices} onReturnFocus={onReturnFocus} />
        ))}
        {hook === null ? null : <HookRow connector={hook} />}
      </ul>
      <p role="status" className="sr-only">
        {devices.announcement}
      </p>
      <p role="status" data-hook-announcement className="sr-only">
        {said}
      </p>
    </section>
  );
}
