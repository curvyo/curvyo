// The Jog tab's Points section (`specs/3q0n-machine-setup-and-jog` slice 4c, UX notes section 7):
// work zeros G54 to G59 and the temporary offset, the controller's two stored positions, and the
// own points of the machine profile, each with Go to. The rules (legs, travel, locks, bytes) are
// Rust's; this draws what the session says and sends the presses.
import { CircleAlert, Download, Info, LocateFixed, Plus, ChevronDown, ChevronRight } from "lucide-react";
import { useState } from "react";

import { JobReferences } from "@/components/machinePane/JobReferences";
import { AddLine, AxisLine, type AxisPick, Cell, EyeCell, LockGlyph, PointRowLine, Trash } from "@/components/machinePane/PointRow";
import { GLYPHS, LEADS } from "@/components/machinePane/pointGlyphs";
import { Button } from "@/components/ui/button";
import { RenameField } from "@/components/ui/rename-field";
import { SECTION_HEADING } from "@/components/ui/looks";
import { SMALL } from "@/components/workbench/machineStyles";
import { useDeleteArm } from "@/hooks/useDeleteArm";
import type { MachineControlsModel } from "@/hooks/useMachineControls";
import { type MachinePoints, type SetHow } from "@/hooks/useMachinePoints";
import { setOriginCause } from "@/lib/machineControls";
import { pointStoredWords } from "@/lib/outputView";
import {
  HOMING_OFF_NOTE,
  type PointRow,
  addDefaults,
  coordsText,
  foldRows,
  isPositionFailure,
  pointCause,
  readLabel,
} from "@/lib/machinePointsView";

const CAPTION = "flex h-6 items-center px-1 text-[11px] text-[var(--panel-muted-fg)]";

function clock(ms: number): string {
  return new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

interface Props {
  points: MachinePoints;
  model: MachineControlsModel;
}

export function PointsSection({ points, model }: Props) {
  const { view } = points;
  const arm = useDeleteArm();
  const [axisLine, setAxisLine] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [renaming, setRenaming] = useState<number | null>(null);
  const [folded, setFolded] = useState(true);
  const [storedName, setStoredName] = useState<string | null>(null);
  if (view === null) return null;
  const entry = model.entry;
  const going = points.going?.name ?? null;
  const cause = (action: Parameters<typeof pointCause>[2], answered: boolean, stored = false) =>
    pointCause(entry, view, action, { going, answered, stored });
  const readCause = cause("read", true);
  const sendSet = (key: string, how: SetHow) => {
    setAxisLine(null);
    void points.set(key, how);
  };
  const sendAxes = (key: string, pick: AxisPick) => {
    const named = (["x", "y", "z"] as const).filter((a) => pick.axes[a]);
    const typed = named.some((a) => pick.values[a] !== 0);
    sendSet(
      key,
      typed || key !== "G92"
        ? {
            do: "values",
            ...Object.fromEntries(named.map((a) => [a, pick.values[a]])),
          }
        : { do: "here", axes: pick.axes },
    );
  };
  const goTo = (row: { ref: { row: string } | { own: number }; name: string; hasZ: boolean }) => {
    arm.disarm();
    setAxisLine(null);
    void points.go(row, false);
  };
  const lowerArrived = (ref: { row: string } | { own: number }, name: string) => {
    void points.go({ ref, name, hasZ: true }, true);
  };
  const isMoving = (name: string) => points.going?.name === name;
  const movingText = (zUp: boolean) => (points.going?.lowering === true ? "Lowering Z" : zUp ? "Going to · Z up" : "Going to");

  const goCell = (key: string, ref: { row: string } | { own: number }, name: string, answered: boolean, hasZ: boolean) => {
    const lowering = view.mill && hasZ && points.arrived !== null && JSON.stringify(points.arrived.ref) === JSON.stringify(ref);
    if (lowering) {
      return (
        <Cell label={`Lower Z at ${name}`} cause={cause("go", true)} onPress={() => lowerArrived(ref, name)}>
          {GLYPHS.lower}
        </Cell>
      );
    }
    return (
      <Cell label={`Go to ${name}`} cause={cause("go", answered)} onPress={() => goTo({ ref, name, hasZ: hasZ && view.mill })} extra={{ "data-go": key }}>
        {GLYPHS.go}
      </Cell>
    );
  };

  const zeroRow = (row: PointRow) => {
    const locked = row.lock !== null;
    const activeLocked = view.active_lock !== null;
    return (
      <div key={row.key}>
        <PointRowLine
          id={row.key}
          lead={
            activeLocked ? (
              <span aria-hidden className={`size-4 rounded-full border ${row.active ? "border-[var(--editor-accent)]" : "border-[var(--panel-muted-fg)]"}`} />
            ) : (
              <button
                type="button"
                role="radio"
                aria-checked={row.active}
                aria-label={`Make ${row.name} ${row.key} active`}
                aria-disabled={cause("make-active", true) === null ? undefined : true}
                onClick={() => {
                  if (!row.active && cause("make-active", true) === null) sendSet(row.key, { do: "activate" });
                }}
                className="flex size-5 items-center justify-center"
              >
                <span className={`flex size-4 items-center justify-center rounded-full border ${row.active ? "border-[var(--editor-accent)]" : "border-[var(--toolbar-icon)]"}`}>
                  {row.active ? <span className="size-2 rounded-full bg-[var(--editor-accent)]" /> : null}
                </span>
              </button>
            )
          }
          name={row.name}
          code={row.key}
          bold={row.active}
          coords={row.answered || row.coords.some((c) => c !== null) ? `${coordsText(row.coords, view.z)}${row.active ? "  active" : ""}` : "—"}
          moving={isMoving(row.name)}
          movingText={movingText(points.going?.zUp === true)}
          go={goCell(row.key, { row: row.key }, row.name, row.answered, true)}
          set={
            locked ? (
              <LockGlyph words={row.lock ?? ""} />
            ) : (
              <Cell label={`Set ${row.name} here`} cause={cause("set", true)} onPress={() => setAxisLine(axisLine === row.key ? null : row.key)}>
                {GLYPHS.set}
              </Cell>
            )
          }
          third={null}
        />
        {axisLine === row.key ? <AxisLine name={row.name} z={view.z} onSend={(pick) => sendAxes(row.key, pick)} onCancel={() => setAxisLine(null)} /> : null}
      </div>
    );
  };

  const tempRow = (row: PointRow) => (
    <div key={row.key}>
      <PointRowLine
        id={row.key}
        lead={LEADS.temp}
        name="Temporary offset"
        code={row.key}
        coords={coordsText(row.coords, view.z)}
        moving={false}
        movingText=""
        go={null}
        set={
          row.lock !== null ? (
            <LockGlyph words={row.lock} />
          ) : (
            <Cell label="Set the temporary offset here" cause={cause("set", true)} onPress={() => setAxisLine(axisLine === row.key ? null : row.key)}>
              {GLYPHS.set}
            </Cell>
          )
        }
        third={
          row.lock !== null ? null : (
            <Cell label="Clear the temporary offset" cause={cause("clear", true)} onPress={() => sendSet("G92", { do: "clear" })}>
              {GLYPHS.clear}
            </Cell>
          )
        }
      />
      {axisLine === row.key ? <AxisLine name="the temporary offset" z={view.z} onSend={(pick) => sendAxes("G92", pick)} onCancel={() => setAxisLine(null)} /> : null}
    </div>
  );

  const storedRow = (row: PointRow) => (
    <PointRowLine
      key={row.key}
      id={row.key}
      lead={LEADS.stored}
      name={row.name}
      code={row.key}
      coords={row.answered || row.coords.some((c) => c !== null) ? coordsText(row.coords, view.z) : "—"}
      moving={isMoving(row.name)}
      movingText={movingText(points.going?.zUp === true)}
      go={goCell(row.key, { row: row.key }, row.name, row.answered, true)}
      set={
        row.lock !== null ? (
          <LockGlyph words={row.lock} />
        ) : (
          <Cell label={`Set ${row.name} here`} cause={cause("set", true, true)} onPress={() => sendSet(row.key, { do: "here", axes: { x: true, y: true, z: true } })}>
            {GLYPHS.set}
          </Cell>
        )
      }
      third={null}
    />
  );

  // Store position (`specs/0140-laser-positioning` criterion 10, LP13): the head's machine position as
  // "Point <n>" of this list; one press, the cause is the one of Set origin here.
  const storePosition = () => {
    const at = points.head;
    if (at === null || view.own_full || setOriginCause(entry) !== null) return;
    const name = addDefaults(view.own.length, at).name;
    const error = points.own({ kind: "add", point: { name, x: at[0], y: at[1], ...(view.z ? { z: at[2] } : {}) } });
    setStoredName(error === null ? name : null);
  };
  const fold = foldRows(view.rows);
  const temp = view.rows.find((r) => r.group === "temp");
  const stored = view.rows.filter((r) => r.group === "stored");
  const notRead = !view.read;
  return (
    <section aria-labelledby="jog-points-heading" className="mt-3 flex flex-col gap-1">
      <div className="flex h-8 items-center gap-1">
        <h3 id="jog-points-heading" className={SECTION_HEADING}>
          Points
        </h3>
        <span className="ml-2 text-[11px] text-[var(--panel-muted-fg)]">{readLabel(view, clock)}</span>
        <span className="flex-1" />
        <Cell label="Read points from the machine" cause={readCause} onPress={() => void points.read()}>
          <Download size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
        </Cell>
        <Cell
          label="Store position"
          cause={view.own_full ? "100 points at most" : setOriginCause(entry)}
          onPress={() => storePosition()}
        >
          <LocateFixed size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
        </Cell>
        <Button
          size="bar"
          icon={Plus}
          aria-disabled={adding || view.own_full ? true : undefined}
          aria-description={adding ? "Adding a point" : view.own_full ? "100 points at most" : undefined}
          tooltip={adding ? "Adding a point" : view.own_full ? "100 points at most" : "Add point"}
          onClick={() => {
            if (!adding && !view.own_full) setAdding(true);
          }}
        >
          Add point
        </Button>
      </div>
      {view.homing_off ? (
        <p className="flex items-start gap-1 text-xs text-[var(--panel-muted-fg)]">
          <Info {...SMALL} className="mt-0.5 shrink-0" />
          <span>{HOMING_OFF_NOTE}</span>
        </p>
      ) : null}
      {points.failure !== null && !isPositionFailure(points.failure) ? (
        <p role="alert" className="flex items-start gap-1 text-xs text-[var(--destructive)] [overflow-wrap:anywhere]">
          <CircleAlert {...SMALL} className="mt-0.5 shrink-0" />
          <span>{points.failure}</span>
        </p>
      ) : null}
      <p role="status" className="sr-only">
        {points.going !== null ? `Going to ${points.going.name}` : (storedName !== null ? pointStoredWords(storedName) : arm.status)}
      </p>
      <div role="grid" aria-label="Points" className="flex flex-col">
        <JobReferences model={model} />
        <div role="rowgroup" aria-label="Work zeros">
          <div role="row" className={CAPTION}>
            <span role="columnheader">Work zeros {"·"} offsets in machine coordinates</span>
            {view.active_lock !== null ? <span className="ml-1" role="img" aria-label={view.active_lock}>{"\u{1F512}"}</span> : null}
          </div>
          {notRead ? <p className="px-1 text-xs text-[var(--panel-muted-fg)]">Not read yet.</p> : null}
          {notRead ? null : fold.shown.map(zeroRow)}
          {notRead || fold.folded.length === 0 ? null : (
            <>
              <button
                type="button"
                aria-expanded={!folded}
                onClick={() => setFolded(!folded)}
                className="flex h-8 items-center gap-1.5 px-1 text-sm text-[var(--panel-muted-fg)]"
              >
                {folded ? <ChevronRight size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden /> : <ChevronDown size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />}
                {fold.label}
              </button>
              {folded ? null : fold.folded.map(zeroRow)}
            </>
          )}
          {notRead || temp === undefined ? null : tempRow(temp)}
        </div>
        <div role="rowgroup" aria-label="Controller positions">
          <div role="row" className={CAPTION}>
            <span role="columnheader">Controller positions {"·"} machine coordinates</span>
          </div>
          {notRead ? <p className="px-1 text-xs text-[var(--panel-muted-fg)]">Not read yet.</p> : stored.map(storedRow)}
        </div>
        <div role="rowgroup" aria-label="Own points">
          <div role="row" className={CAPTION}>
            <span role="columnheader">Profile points {"·"} machine coordinates</span>
          </div>
          {view.own.map((own) => {
            const id = `own:${own.index}`;
            const ref = { own: own.index };
            const hasZ = own.coords[2] !== null;
            const armed = arm.armed === id;
            return (
              <PointRowLine
                key={id}
                id={id}
                lead={LEADS.own}
                name={
                  renaming === own.index ? (
                    <RenameField
                      autoFocus
                      aria-label={`Rename ${own.name}`}
                      defaultValue={own.name}
                      maxLength={64}
                      className="w-[140px]"
                      onFocus={(event) => event.currentTarget.select()}
                      onKeyDown={(event) => {
                        if (event.key === "Escape") setRenaming(null);
                        if (event.key === "Enter") {
                          const error = points.own({ kind: "rename", index: own.index, name: event.currentTarget.value });
                          if (error === null) setRenaming(null);
                        }
                      }}
                      onBlur={(event) => {
                        const error = points.own({ kind: "rename", index: own.index, name: event.currentTarget.value });
                        if (error === null || event.currentTarget.value.trim() === "") setRenaming(null);
                      }}
                    />
                  ) : (
                    <span onDoubleClick={() => setRenaming(own.index)} onKeyDown={(event) => event.key === "F2" && setRenaming(own.index)} tabIndex={0}>
                      {own.name}
                    </span>
                  )
                }
                coords={coordsText(own.coords, view.z)}
                moving={isMoving(own.name)}
                movingText={movingText(points.going?.zUp === true)}
                armed={armed}
                eye={<EyeCell name={own.name} shown={own.shown} onToggle={(on) => points.shown(own.index, on)} />}
                go={goCell(id, ref, own.name, true, hasZ)}
                set={
                  <Cell
                    label={`Set ${own.name} here`}
                    cause={points.head === null ? "No position yet" : cause("set", true, true)}
                    onPress={() => {
                      const at = points.head;
                      if (at === null) return;
                      points.own({ kind: "move", index: own.index, at: { x: at[0], y: at[1], ...(view.z ? { z: at[2] } : {}) } });
                    }}
                  >
                    {GLYPHS.set}
                  </Cell>
                }
                third={<Trash id={id} name={own.name} armed={armed} onPress={() => arm.press(id, `Press again to delete ${own.name}`, () => {
                  points.own({ kind: "delete", index: own.index });
                  return `${own.name} deleted`;
                })} />}
              />
            );
          })}
          {adding ? (
            <AddLine
              start={addDefaults(view.own.length, points.head)}
              z={view.z}
              onKeep={(point) => {
                const error = points.own({ kind: "add", point });
                if (error === null) setAdding(false);
                return error;
              }}
              onCancel={() => setAdding(false)}
            />
          ) : null}
        </div>
      </div>
    </section>
  );
}
