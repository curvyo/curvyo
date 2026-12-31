// One row of the Jog tab's points list and its two inline lines (`specs/3q0n-machine-setup-and-jog`
// slice 4c, UX 7.4 to 7.8): the lead cell, the name, the coordinates, and the Go to, Set and third
// cells in fixed columns; the axis line of Set work zero here; the add line of an own point.
import { Check, Lock, X } from "lucide-react";
import { type ReactNode, useState } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { ARM_TRASH, ARM_ZONE } from "@/hooks/useDeleteArm";
import { FIELD_LABEL, iconButtonClass, renameFieldClass } from "@/components/ui/looks";
import { GLYPHS, LEADS } from "@/components/machinePane/pointGlyphs";
import { addCause, parseMm } from "@/lib/machinePointsView";

const CELL = iconButtonClass("plain", 24);

/** A 24 px action cell: greyed with its cause as the tooltip, never hiding the cell. */
export function Cell(props: { label: string; cause: string | null; onPress: () => void; children: ReactNode; extra?: Record<string, string> }) {
  const grey = props.cause !== null;
  return (
    <Tooltip side="left" content={grey ? `${props.label} · ${props.cause}` : props.label}>
      <button
        type="button"
        aria-label={props.label}
        aria-disabled={grey ? true : undefined}
        aria-description={props.cause ?? undefined}
        onClick={() => {
          if (!grey) props.onPress();
        }}
        className={`${CELL} ${grey ? "opacity-40" : ""}`}
        {...props.extra}
      >
        {props.children}
      </button>
    </Tooltip>
  );
}

/** The eye of a point: pressed shows its cross on the canvas (LP14); the name stays "Show <name>". */
export function EyeCell(props: { name: string; shown: boolean; onToggle: (on: boolean) => void }) {
  return (
    <Cell label={`Show ${props.name}`} cause={null} onPress={() => props.onToggle(!props.shown)} extra={{ "aria-pressed": String(props.shown) }}>
      {props.shown ? GLYPHS.eye : GLYPHS.eyeOff}
    </Cell>
  );
}

/** The lock glyph that replaces a Set cell while its row is locked (UX 7.11). */
export function LockGlyph({ words }: { words: string }) {
  return (
    <Tooltip side="left" content={words}>
      <span role="img" aria-label={words} className="flex size-6 items-center justify-center text-[var(--panel-muted-fg)]">
        <Lock size={14} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
      </span>
    </Tooltip>
  );
}

export interface RowProps {
  id: string;
  lead: ReactNode;
  name: ReactNode;
  code?: string;
  coords: string;
  moving: boolean;
  /** The "Going to" words that replace the coordinates while this row moves. */
  movingText: string;
  armed?: boolean;
  /** The eye of an own point (`specs/0140-laser-positioning` LP14): a fixed column before Go to,
   * empty in the other groups so the actions stay aligned. */
  eye?: ReactNode;
  go: ReactNode;
  set: ReactNode;
  third: ReactNode;
  bold?: boolean;
}

export function PointRowLine(p: RowProps) {
  return (
    <div
      role="row"
      aria-busy={p.moving || undefined}
      {...{ [ARM_ZONE]: p.id }}
      className={`flex min-h-8 items-center gap-1.5 rounded-[5px] px-1 ${p.armed ? "bg-[var(--destructive-soft)]" : p.moving ? "bg-[var(--value-fill)]" : ""}`}
    >
      <span role="gridcell" className="flex size-5 shrink-0 items-center justify-center text-[var(--toolbar-icon)]">
        {p.lead}
      </span>
      <span role="gridcell" className={`min-w-0 truncate text-sm text-[var(--toolbar-icon)] ${p.bold ? "font-semibold" : ""}`}>
        {p.name}
        {p.code === undefined ? null : <span className="ml-1.5 text-[11px] font-normal text-[var(--panel-muted-fg)]">{p.code}</span>}
      </span>
      <span className="flex-1" />
      <span role="gridcell" className="shrink-0 text-xs tabular-nums text-[var(--panel-muted-fg)]">
        {p.moving ? <span className="text-[var(--toolbar-icon)]">{p.movingText}</span> : p.coords}
      </span>
      <span role="gridcell" className="flex w-6 shrink-0 justify-center">{p.eye}</span>
      <span role="gridcell" className="flex w-6 shrink-0 justify-center">{p.go}</span>
      <span role="gridcell" className="flex w-6 shrink-0 justify-center">{p.set}</span>
      <span role="gridcell" className="flex w-6 shrink-0 justify-center">{p.third}</span>
    </div>
  );
}

/** The armed trash: a filled destructive square with a white glyph (UX 7.8). */
export function Trash(props: { id: string; name: string; armed: boolean; onPress: () => void }) {
  return (
    <Tooltip side="left" content={props.armed ? `Press again to delete ${props.name}` : `Delete ${props.name}`}>
      <button
        type="button"
        {...{ [ARM_TRASH]: props.id }}
        aria-label={props.armed ? `Press again to delete ${props.name}` : `Delete ${props.name}`}
        onClick={props.onPress}
        className={props.armed ? "flex size-6 items-center justify-center rounded-[5px] bg-[var(--destructive)] text-white" : CELL}
      >
        {GLYPHS.trash}
      </button>
    </Tooltip>
  );
}

/** What the axis line sends: the picked axes and the typed work coordinates. */
export interface AxisPick {
  axes: { x: boolean; y: boolean; z: boolean };
  values: { x: number; y: number; z: number };
}

/** The axis line of Set work zero here (UX 7.6): opens with every axis pressed. */
export function AxisLine(props: { name: string; z: boolean; onSend: (pick: AxisPick) => void; onCancel: () => void }) {
  const [axes, setAxes] = useState({ x: true, y: true, z: props.z });
  const [text, setText] = useState({ x: "0.000", y: "0.000", z: "0.000" });
  const letters = (props.z ? ["x", "y", "z"] : ["x", "y"]) as ("x" | "y" | "z")[];
  const picked = letters.filter((a) => axes[a]);
  const numbers = picked.map((a) => parseMm(text[a]));
  const cause = picked.length === 0 ? "No axis picked" : numbers.some((n) => n === null) ? "A value is not a number" : null;
  const send = () => {
    if (cause !== null) return;
    props.onSend({ axes, values: { x: parseMm(text.x) ?? 0, y: parseMm(text.y) ?? 0, z: parseMm(text.z) ?? 0 } });
  };
  return (
    <div
      role="group"
      aria-label={`Set ${props.name} here`}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          props.onCancel();
        }
      }}
      className="ml-5 flex flex-wrap items-center gap-1 py-1"
    >
      {letters.map((a, i) => (
        <span key={a} className="flex items-center gap-1">
          <button
            type="button"
            autoFocus={i === 0}
            aria-pressed={axes[a]}
            aria-label={`${a.toUpperCase()} axis`}
            onClick={() => setAxes({ ...axes, [a]: !axes[a] })}
            className={`h-6 w-8 rounded-[5px] border text-xs ${axes[a] ? "border-[var(--editor-accent)] bg-[var(--value-fill)]" : "border-transparent"}`}
          >
            {a.toUpperCase()}
          </button>
          <input
            type="text"
            inputMode="decimal"
            aria-label={`${a.toUpperCase()} work coordinate`}
            value={text[a]}
            onChange={(event) => setText({ ...text, [a]: event.target.value })}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                send();
              }
            }}
            className={renameFieldClass(parseMm(text[a]) === null, "h-6 w-[88px] text-right text-xs")}
          />
          <span className="text-xs text-[var(--panel-muted-fg)]">mm</span>
        </span>
      ))}
      <Cell label={`Set ${props.name}`} cause={cause} onPress={send}>
        <Check size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
      </Cell>
      <Cell label="Cancel" cause={null} onPress={props.onCancel}>
        <X size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
      </Cell>
    </div>
  );
}

/** The add line of an own point (UX 7.7): name, X, Y and Z prefilled with the head's place. With
 * `twoLine` (a pane under 440px, `specs/0140-laser-positioning` LP12) the name fills line 1 and
 * the fields, named inside their left edge, and the two cells sit on line 2 under it. */
export function AddLine(props: {
  start: { name: string; x: string; y: string; z: string };
  z: boolean;
  twoLine?: boolean;
  onKeep: (point: { name: string; x: number; y: number; z?: number }) => string | null;
  onCancel: () => void;
}) {
  const [name, setName] = useState(props.start.name);
  const [x, setX] = useState(props.start.x);
  const [y, setY] = useState(props.start.y);
  const [z, setZ] = useState(props.start.z);
  const [refusal, setRefusal] = useState<string | null>(null);
  const cause = addCause(name, x, y);
  const keep = () => {
    if (cause !== null) return;
    const zn = props.z ? parseMm(z) : null;
    const error = props.onKeep({ name: name.trim(), x: parseMm(x) ?? 0, y: parseMm(y) ?? 0, ...(zn === null ? {} : { z: zn }) });
    setRefusal(error);
  };
  const two = props.twoLine === true;
  const field = (label: string, value: string, set: (v: string) => void) => {
    const input = (
      <input
        type="text"
        inputMode="decimal"
        aria-label={label}
        value={value}
        onChange={(event) => set(event.target.value)}
        className={renameFieldClass(value.trim() !== "" && parseMm(value) === null, `h-6 w-[88px] text-right text-xs ${two ? "pl-5" : ""}`)}
      />
    );
    if (!two) return input;
    return (
      <span className="relative shrink-0">
        <span aria-hidden className={FIELD_LABEL}>
          {label}
        </span>
        {input}
      </span>
    );
  };
  const nameField = (
    <input
      type="text"
      autoFocus
      maxLength={64}
      aria-label="Name"
      value={name}
      onFocus={(event) => event.currentTarget.select()}
      onChange={(event) => setName(event.target.value)}
      className={renameFieldClass(false, two ? "h-6 flex-1 text-sm" : "h-6 w-[140px] text-sm")}
    />
  );
  const lead = <span className="flex size-5 shrink-0 items-center justify-center text-[var(--toolbar-icon)]">{LEADS.own}</span>;
  const rest = (
    <>
      {field("X", x, setX)}
      {field("Y", y, setY)}
      {props.z ? field("Z", z, setZ) : null}
      <Cell label="Add point" cause={cause} onPress={keep}>
        <Check size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
      </Cell>
      <Cell label="Cancel" cause={null} onPress={props.onCancel}>
        <X size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
      </Cell>
    </>
  );
  return (
    <div
      role="group"
      aria-label="Add point"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          props.onCancel();
        } else if (event.key === "Enter") {
          event.preventDefault();
          keep();
        }
      }}
      className={two ? "flex flex-col gap-1 py-1" : "flex flex-wrap items-center gap-1 py-1"}
    >
      {two ? (
        <>
          <span className="flex items-center gap-1">
            {lead}
            {nameField}
          </span>
          <span className="flex items-center gap-1 pl-6">{rest}</span>
        </>
      ) : (
        <>
          {lead}
          {nameField}
          {rest}
        </>
      )}
      {refusal === null ? null : <span className="w-full text-xs text-[var(--destructive)]">{refusal}</span>}
    </div>
  );
}

