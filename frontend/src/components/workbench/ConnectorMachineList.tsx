/**
 * The machines of one connector in the Machines tab's Connectors section (`specs/0177` ux-notes
 * 2.4, 2.6, 3): each with its kind and state pill, renamed and removed in place, or taken into the
 * maker's own machines. One Tab stop, the arrows move.
 */
import { BookmarkPlus, CircleAlert, LoaderCircle, Lock, Trash2 } from "lucide-react";
import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";

import { MachineRenameField } from "@/components/workbench/MachineRenameField";
import { StatePill } from "@/components/workbench/StatePill";
import { ARMED_DESTRUCTIVE_BUTTON, GLYPH, ICON_BUTTON, SMALL } from "@/components/workbench/machineStyles";
import { machineRows } from "@/components/workbench/connectorRows";
import { SMALL_GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { ARM_TRASH, ARM_ZONE, type DeleteArm } from "@/hooks/useDeleteArm";
import type { MachineListEdit } from "@/hooks/useMachineListEdit";
import type { ListControls } from "@/lib/connectorListRows";
import type { ListedMachine } from "@/lib/connectorSetup";
import type { MachineRowView } from "@/lib/machineRows";
import { focusAfterLoss } from "@/lib/pickFocus";
import { connector_machine_name_fault } from "@/wasm-bindings/curvyo_editor_wasm.js";

const FIXED_TIP = "Fixed to this machine at the connector";

interface Props {
  connector: string;
  /** Tells the armed trash of this list from every other one of the tab. */
  listKey: string;
  machines: readonly ListedMachine[];
  controls: ListControls;
  /** For each machine, whether "Add to my machines" shows. */
  addable: readonly boolean[];
  onAddMine: (machine: ListedMachine) => void;
  edit: MachineListEdit;
  arm: DeleteArm;
  /** The machine whose row takes the focus once it is there (a new one), and that it did. */
  focus: string | null;
  onFocused: () => void;
  /** The last row left: the focus goes on to the Machine button. */
  onEmpty: () => void;
}

const keyOf = (machine: ListedMachine) => machine.id || machine.name;

export function ConnectorMachineList({ connector, listKey, machines, controls, addable, onAddMine, edit, arm, focus, onFocused, onEmpty }: Props) {
  const [rover, setRover] = useState(0);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [said, setSaid] = useState("");
  const list = useRef<HTMLUListElement>(null);
  const at = Math.min(rover, Math.max(0, machines.length - 1));
  const keys = machines.map(keyOf);
  const focusRow = (index: number) => list.current?.querySelectorAll<HTMLElement>(":scope > li")[index]?.focus();

  // A focused row that leaves hands the focus on, and so does a button that leaves its row.
  const focused = useRef<string | null>(null);
  const before = useRef<string[]>([]);
  useLayoutEffect(() => {
    const had = focused.current;
    if (had !== null && document.activeElement === document.body && renaming === null) {
      const to = keys.includes(had) ? had : focusAfterLoss(before.current, keys, had);
      if (to === null) onEmpty();
      else focusRow(keys.indexOf(to));
      focused.current = to;
    }
    before.current = keys;
  });
  useEffect(() => {
    if (focus === null || !keys.includes(focus)) return;
    setRover(keys.indexOf(focus));
    focusRow(keys.indexOf(focus));
    onFocused();
  });
  // A job that starts on an armed row takes the press back.
  const greyed = machines.findIndex((m, i) => arm.armed === armKey(listKey, m) && controls.rows[i]?.cause !== undefined);
  useEffect(() => {
    if (greyed >= 0) arm.disarm();
  }, [greyed, arm]);

  if (machines.length === 0) return null;
  const shown = machines.map((m) => (edit.pending?.act === "rename" && edit.pending.id === m.id ? { ...m, name: edit.pending.name ?? m.name } : m));
  const rows = machineRows(shown);
  const pressTrash = (index: number) => {
    const machine = machines[index];
    const { slot, cause } = controls.rows[index];
    if (slot !== "trash" || edit.pending !== null) return;
    if (cause !== undefined) {
      setSaid("");
      requestAnimationFrame(() => setSaid(cause));
      return;
    }
    edit.clear();
    arm.press(armKey(listKey, machine), removeName(machine.name, true), () => {
      edit.remove(machine);
      return "";
    });
  };
  const onKeyDown = (event: KeyboardEvent<HTMLUListElement>) => {
    // Enter on a button of the row presses that button.
    const onRow = (event.target as HTMLElement).tagName === "LI";
    const to =
      event.key === "ArrowUp" ? Math.max(0, at - 1)
      : event.key === "ArrowDown" ? Math.min(rows.length - 1, at + 1)
      : event.key === "Home" ? 0
      : event.key === "End" ? rows.length - 1
      : null;
    if (to !== null) {
      setRover(to);
      focusRow(to);
    } else if (event.key === "F2") {
      if (controls.rows[at]?.rename) setRenaming(keys[at]);
    } else if (event.key === "Delete" || (event.key === "Enter" && onRow && arm.armed === armKey(listKey, machines[at]))) {
      pressTrash(at);
    } else {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  };
  return (
    <>
      <ul ref={list} role="list" aria-label={`Machines of ${connector}`} className="flex w-[228px] flex-col gap-1" onKeyDown={onKeyDown}>
        {rows.map((row, index) => {
          const machine = machines[index];
          const act = controls.rows[index];
          const key = armKey(listKey, machine);
          const armed = arm.armed === key;
          const isRenaming = renaming === keys[index];
          const busy = edit.pending !== null && edit.pending.id === machine.id ? edit.pending.act : null;
          const failure = edit.failure?.id === machine.id ? edit.failure.text : null;
          return (
            <li
              key={keys[index]}
              {...{ [ARM_ZONE]: key }}
              tabIndex={index === at ? 0 : -1}
              aria-label={row.label}
              aria-busy={busy !== null || undefined}
              aria-description={act.cause}
              onFocus={() => {
                focused.current = keys[index];
                setRover(index);
              }}
              onBlur={() => (focused.current = null)}
              className={`flex flex-col rounded-[6px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${armed ? "bg-[var(--destructive-soft)]" : ""}`}
            >
              <div className="flex min-h-10 items-center gap-1 px-1 pointer-coarse:min-h-11">
                <span className="flex min-w-0 flex-1 flex-col">
                  {isRenaming ? (
                    <MachineRenameField
                      name={machine.name}
                      fault={(text) => connector_machine_name_fault(text, JSON.stringify(machines.filter((m) => m !== machine).map((m) => m.name)))}
                      onRename={(name) => edit.rename(machine, name)}
                      onClose={(back) => {
                        setRenaming(null);
                        if (back) requestAnimationFrame(() => focusRow(index));
                      }}
                    />
                  ) : (
                    <Tooltip side="left" content={row.name}>
                      <span
                        className="truncate text-sm"
                        onDoubleClick={() => {
                          if (act.rename && edit.pending === null) setRenaming(keys[index]);
                        }}
                      >
                        {row.name}
                      </span>
                    </Tooltip>
                  )}
                  <span className="flex items-center gap-1.5 text-xs text-[var(--panel-muted-fg)]">
                    {row.line}
                    {row.pill ? <StatePill text={row.pill.text} failure={row.pill.failure} full={row.pill.full} /> : null}
                  </span>
                </span>
                {addable[index] && !isRenaming ? (
                  <Tooltip side="left" content="Add to my machines">
                    <button
                      type="button"
                      aria-label={`Add ${row.name} to my machines`}
                      data-add-mine={machine.id}
                      tabIndex={index === at ? 0 : -1}
                      className={ICON_BUTTON}
                      onClick={() => onAddMine(machine)}
                    >
                      <BookmarkPlus {...GLYPH} />
                    </button>
                  </Tooltip>
                ) : null}
                <RowSlot row={row} act={act} armed={armed} busy={busy === "remove"} trashKey={key} onPress={() => pressTrash(index)} />
              </div>
              {failure === null ? null : <RowFailure text={failure} />}
            </li>
          );
        })}
      </ul>
      <div role="status" className="sr-only">
        {said}
      </div>
    </>
  );
}

const armKey = (listKey: string, machine: ListedMachine) => `connector-machine:${listKey}:${keyOf(machine)}`;

/** What the trash of `name` is called. */
function removeName(name: string, armed: boolean): string {
  return armed ? `Press again to remove ${name}. Its job list and job log go too.` : `Remove ${name}`;
}

/** The row's right slot: the trash, the lock of a fixed machine, or nothing. */
function RowSlot({ row, act, armed, busy, trashKey, onPress }: {
  row: MachineRowView;
  act: ListControls["rows"][number];
  armed: boolean;
  busy: boolean;
  trashKey: string;
  onPress: () => void;
}) {
  if (act.slot === "empty") return null;
  if (act.slot === "lock") {
    return (
      <span className="flex size-7 shrink-0 items-center justify-center pointer-coarse:size-9">
        <Tooltip side="left" content={FIXED_TIP}>
          <span role="img" aria-label={FIXED_TIP}>
            <Lock {...SMALL_GLYPH} aria-hidden />
          </span>
        </Tooltip>
      </span>
    );
  }
  const greyed = act.cause !== undefined;
  const name = armed ? "Press again to remove" : "Remove";
  return (
    <Tooltip
      side="left"
      content={
        <>
          <div>{name}</div>
          {greyed ? <div className="text-muted-foreground">{act.cause}</div> : null}
        </>
      }
    >
      <button
        type="button"
        tabIndex={-1}
        {...{ [ARM_TRASH]: trashKey }}
        aria-label={removeName(row.name, armed)}
        aria-disabled={greyed || busy || undefined}
        aria-busy={busy || undefined}
        aria-description={act.cause}
        className={armed ? ARMED_DESTRUCTIVE_BUTTON : `${ICON_BUTTON} aria-disabled:opacity-40 aria-disabled:hover:bg-transparent`}
        onClick={onPress}
      >
        {busy ? <LoaderCircle {...GLYPH} className="animate-spin" /> : <Trash2 {...GLYPH} />}
      </button>
    </Tooltip>
  );
}

/** Why the last act on a row was not taken, said once. */
export function RowFailure({ text }: { text: string }) {
  return (
    <>
      <p aria-hidden className="flex items-start gap-1 px-1 pb-1 text-xs text-[var(--destructive)] [overflow-wrap:anywhere]">
        <CircleAlert {...SMALL} className="mt-0.5 shrink-0" />
        <span className="line-clamp-3">{text}</span>
      </p>
      <p role="alert" className="sr-only">
        {text}
      </p>
    </>
  );
}
