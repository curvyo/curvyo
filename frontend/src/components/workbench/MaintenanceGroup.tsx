import { StatePill } from "@/components/workbench/StatePill";
import { useLinkEntry } from "@/hooks/useLinkEntry";
import { errorLine } from "@/lib/connectorText";
import { Check, Plus, Trash2 } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";

import { InlinePickList, type PickRow } from "@/components/InlinePickList";
import { EntryField } from "@/components/panel/EntryField";
import { Button } from "@/components/ui/button";
import { buttonClass, GLYPH, SECTION_HEADING } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { ARM_TRASH, ARM_ZONE, type DeleteArm } from "@/hooks/useDeleteArm";
import { linkStore } from "@/hooks/useLinkEntry";
import { useServiceView } from "@/hooks/useServiceView";
import type { MachineRow } from "@/lib/machinesView";
import { type Draft, DraftBlock } from "@/components/workbench/MaintenanceDraft";
import { ServiceHistory } from "@/components/workbench/ServiceHistory";
import { checkTask } from "@/lib/serviceCheck";
import {
  type ServiceTasksMessage,
  type ServiceUnit,
  type UnitTask,
  NOT_MEASURED,
  UPDATE_THE_APP,
  counterLine,
  counterText,
  intervalFieldOf,
  intervalText,
  knownUnit,
  lastSeenText,
  pickName,
  tasksOf,
} from "@/lib/serviceState";
import { invoke, isTauri } from "@/platform/host";
import { service_note, service_picks_json, service_units_json } from "@/wasm-bindings/curvyo_editor_wasm.js";

const PLAIN_LINE = "flex h-5 items-baseline justify-between gap-2 text-xs";
const MUTED = "text-xs text-[var(--panel-muted-fg)]";
const FAILED = "Could not reach the connector. Nothing was changed.";

/** The red pill of a due machine or task; its words live in the accessible names. */
export function DuePill({ text }: { text: string }) {
  return (
    <span aria-hidden data-due-pill className="contents">
      <StatePill text={text} failure />
    </span>
  );
}

type Call =
  | { kind: "add"; name: string; unit: ServiceUnit; interval: number }
  | { kind: "edit"; taskId: string; name: string; unit: ServiceUnit; interval: number }
  | { kind: "remove"; taskId: string }
  | { kind: "done"; taskId: string };

type Answer =
  | { kind: "done"; tasks: ServiceTasksMessage }
  | { kind: "ownerRequired" | "unknownTask" | "invalid" | "unsupported" }
  | { kind: "failed" };

/** One press, one answer; the tasks it brings are the page's state at once. */
async function send(profileId: string, address: string, call: Call): Promise<{ ok: boolean; tasks: UnitTask[] }> {
  const answer = await invoke<Answer>("connector_service_command", { profileId, address, call }).catch(
    (): Answer => ({ kind: "failed" }),
  );
  if (answer.kind !== "done") return { ok: false, tasks: [] };
  const { tasks, units } = tasksOf(answer.tasks);
  linkStore.patch(profileId, { service: { tasks, units, unsupported: false, live: true } });
  return { ok: true, tasks };
}

interface Pick {
  name: string;
  unit: ServiceUnit;
  interval: number;
}

/** The family's line under the Maintenance heading (Frage 1dyh B for embroidery); none for most. */
function NoteLine({ family }: { family: string }) {
  const note = service_note(family);
  return note === "" ? null : <p className={MUTED}>{note}</p>;
}

/** A maker's machine without a connector address whose family still names a line (embroidery,
 * UX notes 15.3): the heading and the line only, no task (`plan.md` slice 3, open point 1). */
export function MaintenanceNote({ family }: { family: string }) {
  if (service_note(family) === "") return null;
  return (
    <section aria-label="Maintenance" className="mt-1 flex flex-col gap-1">
      <h3 className={`${SECTION_HEADING} flex h-7 items-center`}>Maintenance</h3>
      {isTauri ? <NoteLine family={family} /> : <p className={MUTED}>Needs the desktop app</p>}
    </section>
  );
}

/** The Maintenance section of a maker's machine (`specs/zxzg-machine-maintenance` UX notes 3,
 * 13 to 15). */
export function MaintenanceGroup({
  row,
  family,
  address,
  arm,
}: {
  row: MachineRow;
  family: string;
  address: string;
  arm: DeleteArm;
}) {
  const { view } = useServiceView(row.id, address, address !== "");
  // The connector answers without the profile's machine (`specs/0177` ux-notes 5.4).
  const machineError = useLinkEntry(row.id, address, false, false).machineError;
  const [drafts, setDrafts] = useState<Draft[]>([]);
  const [focusInterval, setFocusInterval] = useState<string | null>(null);
  const [addFailed, setAddFailed] = useState(false);
  const nextKey = useRef(0);
  // A connector that predates units takes Job hours only (MM11): no strip then, and no prepared
  // task of another unit.
  const units =
    view.kind === "live" && view.units ? (JSON.parse(service_units_json(family)) as ServiceUnit[]) : ["job-hours"];
  const picks = (JSON.parse(service_picks_json(family)) as Pick[]).filter((pick) => units.includes(pick.unit));
  const rows: PickRow[] = [
    ...picks.map((pick, index) => ({
      id: `pick:${index}`,
      name: pick.name,
      detail: `${intervalText(pick)} ${intervalFieldOf(pick.unit).suffix}`,
      ariaLabel: pickName(pick),
    })),
    { id: "custom", name: "Custom", detail: "" },
  ];
  const add = async (name: string, unit: ServiceUnit, interval: number) => {
    const done = await send(row.id, address, { kind: "add", name, unit, interval });
    setAddFailed(!done.ok);
    return done.ok ? (done.tasks[done.tasks.length - 1]?.task_id ?? null) : null;
  };
  const pick = async (id: string) => {
    const prepared = picks[Number(id.slice(5))];
    if (id === "custom" || prepared === undefined) {
      setDrafts((all) => [...all, { key: nextKey.current++, name: "", interval: "", unit: units[0] ?? "job-hours" }]);
      return;
    }
    const created = await add(prepared.name, prepared.unit, prepared.interval);
    if (created !== null) setFocusInterval(created);
  };
  const owner = view.kind === "live" && view.owner;
  return (
    <section aria-label="Maintenance" className="mt-1 flex flex-col gap-1">
      {owner ? (
        <InlinePickList
          label="Task"
          rows={rows}
          onPick={(id) => void pick(id)}
          className=""
          lead={<h3 className={`${SECTION_HEADING} flex h-7 flex-1 items-center`}>Maintenance</h3>}
          renderTrigger={({ open, controls, press, onKeyDown, buttonRef }) => (
            <button
              type="button"
              ref={buttonRef}
              aria-label={`Add task to ${row.name}`}
              aria-expanded={open}
              aria-controls={controls}
              className={buttonClass("secondary", "bar")}
              onKeyDown={onKeyDown}
              onClick={press}
            >
              <Plus {...GLYPH} aria-hidden />
              Task
            </button>
          )}
        />
      ) : (
        <h3 className={`${SECTION_HEADING} flex h-7 items-center`}>Maintenance</h3>
      )}
      {view.kind === "live" || view.kind === "offline" ? <NoteLine family={family} /> : null}
      {view.kind === "browser" ? <p className={MUTED}>Needs the desktop app</p> : null}
      {view.kind === "unsupported" ? <p className={MUTED}>Update the connector to keep maintenance tasks</p> : null}
      {view.kind === "unreachable" && !machineError ? <p className={MUTED}>Not reachable</p> : null}
      {machineError ? <p className={MUTED}>{errorLine(machineError).text}</p> : null}
      {view.kind === "offline" ? (
        <>
          <p className={MUTED}>{lastSeenText(view.lastSeen)}</p>
          {view.tasks.map((task) => (
            <div key={task.task_id} className="flex flex-col gap-1">
              <PlainTask task={task} />
              <NotMeasured task={task} />
              <ServiceHistory machineId={row.id} task={task} />
            </div>
          ))}
        </>
      ) : null}
      {view.kind === "live" && !view.owner
        ? view.tasks.map((task) => (
            <div key={task.task_id} className="flex flex-col gap-1">
              <PlainTask task={task} />
              <NotMeasured task={task} />
              <DoneButton row={row} address={address} task={task} />
              <ServiceHistory machineId={row.id} task={task} />
            </div>
          ))
        : null}
      {view.kind === "live" && view.owner ? (
        <div className="flex flex-col gap-2">
          {view.tasks.map((task) => (
            <TaskBlock
              key={task.task_id}
              row={row}
              address={address}
              task={task}
              arm={arm}
              focusInterval={focusInterval === task.task_id}
            />
          ))}
          {drafts.map((draft) => (
            <DraftBlock
              key={draft.key}
              draft={draft}
              units={units}
              change={(next) => setDrafts((all) => all.map((d) => (d.key === draft.key ? next : d)))}
              drop={() => setDrafts((all) => all.filter((d) => d.key !== draft.key))}
              save={async (name, unit, interval) => {
                const created = await add(name, unit, interval);
                if (created !== null) setDrafts((all) => all.filter((d) => d.key !== draft.key));
              }}
            />
          ))}
          {addFailed ? <Failure /> : null}
        </div>
      ) : null}
    </section>
  );
}

/** A member's or an offline task: name left, counter right (UX notes 3.4); "Update the app" for a
 * unit this app does not know (13.5). */
function PlainTask({ task }: { task: UnitTask }) {
  const known = knownUnit(task.unit);
  return (
    <div className={PLAIN_LINE}>
      <span className="truncate text-[var(--panel-muted-fg)]">{task.name}</span>
      <span
        className={`flex shrink-0 items-center gap-1 tabular-nums ${known ? "text-[var(--toolbar-icon)]" : "text-[var(--panel-muted-fg)]"}`}
      >
        {task.due ? <DuePill text="Due" /> : null}
        {counterText(task)}
      </span>
    </div>
  );
}

/** The muted line of a Cut metres task whose last job could not be measured (UX notes 15.4). */
function NotMeasured({ task }: { task: UnitTask }) {
  return task.unmeasured === true ? <p className={MUTED}>{NOT_MEASURED}</p> : null;
}

/** A failed call: the connector was not reached and nothing changed (UX notes 3.3). */
function Failure() {
  return (
    <p role="alert" className="text-xs text-[var(--field-invalid)]">
      {FAILED}
    </p>
  );
}

/** Mark done: one press, no arming, no notice; the busy symbol after 150 ms. With `onResult` the
 * caller shows a failure under its block; without, the failure shows under the button. */
function DoneButton({
  row,
  address,
  task,
  onResult,
}: {
  row: MachineRow;
  address: string;
  task: UnitTask;
  onResult?: (ok: boolean) => void;
}) {
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const lineId = useId();
  return (
    <>
      <Button
        icon={Check}
        busy={busy}
        aria-label={`Mark ${task.name} done`}
        aria-describedby={lineId}
        className="w-[112px]"
        onClick={() => {
          setFailed(false);
          timer.current = window.setTimeout(() => setBusy(true), 150);
          void send(row.id, address, { kind: "done", taskId: task.task_id }).then((done) => {
            window.clearTimeout(timer.current);
            setBusy(false);
            setFailed(!done.ok);
            onResult?.(done.ok);
          });
        }}
      >
        Mark done
      </Button>
      <span id={lineId} className="sr-only">
        {`${task.due ? "Due, " : ""}${counterLine(task)}`}
      </span>
      {failed && onResult === undefined ? <Failure /> : null}
    </>
  );
}

/** The owner's block of a saved task: Name and trash, Interval and Mark done, the counter line. */
function TaskBlock({
  row,
  address,
  task,
  arm,
  focusInterval,
}: {
  row: MachineRow;
  address: string;
  task: UnitTask;
  arm: DeleteArm;
  focusInterval: boolean;
}) {
  const key = `service:${row.id}:${task.task_id}`;
  const armed = arm.armed === key;
  const [nameError, setNameError] = useState("");
  const [intervalError, setIntervalError] = useState("");
  const [failed, setFailed] = useState(false);
  const result = (ok: boolean) => setFailed(!ok);
  const interval = intervalText(task);
  const field = intervalFieldOf(task.unit);
  const known = knownUnit(task.unit);
  const edit = (name: string, typed: string, field: "name" | "interval") => {
    const checked = checkTask(name, typed, task.unit);
    if (field === "name" && checked.nameError !== undefined) {
      setNameError(checked.nameError);
      return "invalid:name";
    }
    if (field === "interval" && checked.intervalError !== undefined) {
      setIntervalError(checked.intervalError);
      return "invalid:interval";
    }
    if (checked.name === undefined || checked.interval === undefined) return "unchanged";
    if (checked.name === task.name && checked.interval === task.interval) return "unchanged";
    const call: Call = { kind: "edit", taskId: task.task_id, name: checked.name, unit: task.unit, interval: checked.interval };
    void send(row.id, address, call).then((done) => result(done.ok));
    return "committed";
  };
  return (
    <div {...{ [ARM_ZONE]: key }} className={`flex flex-col gap-1 rounded-[5px] ${armed ? "bg-[var(--destructive-soft)]" : ""}`}>
      <div className="flex items-start gap-1">
        {known ? (
          <EntryField
            label="Name"
            prefix="Name"
            shown={task.name}
            mixed={false}
            width={196}
            align="left"
            onSubmit={(text) => edit(text, interval, "name")}
            messages={{ name: nameError }}
            onReturnFocus={() => {}}
            commitOnBlur
          />
        ) : (
          // A newer connector's unit: the app cannot edit it (UX notes 13.5).
          <span className="flex h-7 w-[196px] items-center truncate text-sm text-[var(--toolbar-icon)]">{task.name}</span>
        )}
        <Tooltip side="left" content={armed ? "Press again to delete" : "Delete"}>
          <button
            type="button"
            {...{ [ARM_TRASH]: key }}
            aria-label={armed ? `Press again to delete ${task.name}.` : `Delete ${task.name}`}
            className={`flex size-7 shrink-0 items-center justify-center rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:size-9 ${armed ? "bg-[var(--destructive)] text-white" : "text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"}`}
            tabIndex={-1}
            onClick={() =>
              arm.press(key, `Press again to delete ${task.name}.`, () => {
                void send(row.id, address, { kind: "remove", taskId: task.task_id }).then((done) => result(done.ok));
                return `${task.name} deleted.`;
              })
            }
          >
            <Trash2 {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
      </div>
      <div className="flex items-start gap-1">
        {known ? (
          <EntryField
            // A prepared pick's block mounts before it is marked: the key remounts the field so it
            // takes the focus (UX notes 3.2).
            key={focusInterval ? "focus" : "rest"}
            label={field.label}
            prefix={field.prefix}
            suffix={field.suffix}
            shown={interval}
            mixed={false}
            width={112}
            inputMode="decimal"
            messageFromLeft
            autoFocus={focusInterval}
            onSubmit={(text) => edit(task.name, text, "interval")}
            messages={{ interval: intervalError }}
            onReturnFocus={() => {}}
            commitOnBlur
          />
        ) : null}
        <DoneButton row={row} address={address} task={task} onResult={result} />
      </div>
      {known ? (
        <p className="flex items-center gap-1 text-xs tabular-nums text-[var(--toolbar-icon)]">
          {task.due ? <DuePill text="Due" /> : null}
          <span className={task.due ? "text-[var(--field-invalid)]" : ""}>{counterText(task)}</span>
          <span className="truncate text-[var(--panel-muted-fg)]">{counterLine(task).slice(counterText(task).length)}</span>
        </p>
      ) : (
        <p className={MUTED}>{UPDATE_THE_APP}</p>
      )}
      <NotMeasured task={task} />
      <ServiceHistory machineId={row.id} task={task} />
      {failed ? <Failure /> : null}
    </div>
  );
}

