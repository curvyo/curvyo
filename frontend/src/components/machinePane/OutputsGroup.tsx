// The Outputs group of the Settings tab (`specs/bkdk-canonical-machine-interface` slice 2,
// `ux-notes.md` 7, 11.5): one row per output of the connector's config with its target, its timing and
// the hand switch (a hook and, from slice 2b, a pin); an owner adds, edits and deletes rows (one write each, no History
// step). The rules live in the session (`curvyo-editor-wasm` `config_link/outputs`).
import { CircleAlert, LoaderCircle, Pencil, Plus, Trash2, X, Check } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { SECTION_HEADING } from "@/components/ui/looks";
import { ToggleGroup } from "@/components/ui/toggle-group";
import { Tooltip } from "@/components/ui/tooltip";
import { useArmOn } from "@/hooks/useArm";
import { type DeleteArm, useDeleteArm } from "@/hooks/useDeleteArm";
import {
  type OutputForm,
  type OutputRow,
  type OutputsView,
  entryOf,
  focusAfterDelete,
  formOf,
  greyedTip,
  hookStrip,
  levelRefusal,
  newForm,
  notSwitched,
  outputDetail,
  outputName,
  outputsCount,
  outputsFailure,
  switchValue,
} from "@/lib/outputsView";

const MUTED = "text-xs text-[var(--panel-muted-fg)]";
const EDGE = "border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)]";
const CELL_BASE = `h-6 border ${EDGE} text-xs aria-pressed:bg-[var(--editor-accent)] aria-pressed:text-white aria-disabled:opacity-40 hover:bg-[color-mix(in_srgb,var(--toolbar-icon)_10%,transparent)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]`;
const CELL = `${CELL_BASE} w-8`;
/** The hand-control slot of a row: one width for the switch and the level field, so Edit and Delete stand in fixed columns. */
const SLOT = "flex w-32 shrink-0 items-center justify-end gap-1";

/** What the group calls on the session and the connector. */
export interface OutputsApi {
  /** One edit; the empty string when made, else the words. */
  edit: (command: object) => string;
  /** The hand switch: the empty string when sent, else the refusal. */
  setOutput: (output: number, value: number) => Promise<string>;
}

function ValueControl({ row, api }: { row: OutputRow; api: OutputsApi }) {
  const [busy, setBusy] = useState<number | null>(null);
  // The failure of a press holds the value the row had; a push that changes it ends the failure
  // (ux-notes 7.4).
  const [failed, setFailed] = useState<{ text: string; at: number | null } | null>(null);
  const [typed, setTyped] = useState<string | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const name = outputName(row);
  const failure = failed !== null && failed.at === row.value ? failed.text : null;
  if (row.control === "none") return <span className={SLOT} />;
  const greyed = row.greyed ?? null;
  const press = async (value: number) => {
    if (greyed !== null || busy !== null) return;
    setBusy(value);
    setFailed(null);
    const answer = await api.setOutput(row.output, value);
    setBusy(null);
    setTyped(null);
    if (answer !== "") setFailed({ text: notSwitched(answer), at: row.value });
  };
  const commit = () => {
    if (typed === null || greyed !== null) return;
    const words = levelRefusal(typed);
    setRefusal(words);
    if (words === null) void press(Number(typed));
  };
  const shownFailure = failure ?? (row.failure ? notSwitched(row.failure) : null);
  const unknown = row.value === null ? row.shown : undefined;
  return (
    <>
      {row.control === "switch" ? (
        <div role="group" aria-label={name} aria-description={unknown} className={SLOT}>
          {[0, 100].map((value) => (
            <Tooltip key={value} side="left" content={greyedTip(`${name} ${value === 0 ? "Off" : "On"}`, greyed)}>
              <button
                type="button"
                className={CELL}
                aria-pressed={row.value === value || (value === 100 && row.value !== null && row.value > 0)}
                aria-disabled={greyed !== null || undefined}
                aria-description={greyed ?? undefined}
                aria-busy={busy === value || undefined}
                onClick={() => void press(switchValue(value === 100))}
              >
                {busy === value ? <LoaderCircle size={12} className="mx-auto animate-spin" aria-hidden /> : value === 0 ? "Off" : "On"}
              </button>
            </Tooltip>
          ))}
        </div>
      ) : (
        <div className="flex w-32 shrink-0 flex-col items-end">
          <span className="flex items-center gap-1">
            <Tooltip side="left" content={greyedTip(`${name} level`, greyed)}>
              <input
                aria-label={`${name} level, percent`}
                aria-description={greyed !== null && unknown !== undefined ? `${greyed}. ${unknown}` : (greyed ?? unknown)}
                aria-disabled={greyed !== null || undefined}
                aria-busy={busy !== null || undefined}
                aria-invalid={refusal !== null || undefined}
                readOnly={greyed !== null || busy !== null}
                inputMode="numeric"
                className={`h-6 w-[88px] border bg-transparent px-1 text-right text-xs focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] aria-disabled:opacity-40 ${refusal === null ? EDGE : "border-[var(--field-invalid)]"}`}
                value={typed ?? (row.value === null ? "" : String(row.value))}
                onChange={(e) => {
                  setTyped(e.target.value);
                  setRefusal(null);
                }}
                onBlur={commit}
                onKeyDown={(e) => {
                  if (e.key === "Escape" && typed !== null) {
                    // the first Escape reverts the field, the next one is the line's
                    e.stopPropagation();
                    setTyped(null);
                    setRefusal(null);
                  }
                  if (e.key === "Enter") commit();
                }}
              />
            </Tooltip>
            <span className={MUTED}>%</span>
            <span className="size-3 shrink-0">{busy === null ? null : <LoaderCircle size={12} className="animate-spin" aria-hidden />}</span>
          </span>
          {refusal === null ? null : <span className="text-xs text-[var(--field-invalid)]">{refusal}</span>}
        </div>
      )}
      {shownFailure === null ? null : (
        <p role="alert" className="order-last basis-full text-xs text-[var(--destructive)]">
          <CircleAlert size={14} aria-hidden className="mr-1 inline" />
          {shownFailure}
        </p>
      )}
    </>
  );
}

/** A line of the edit line for a value that cannot change (the air pump's row): label and text,
 * no Tab stop (ux-notes 7.5). */
function FixedLine({ label, text }: { label: string; text: string }) {
  return (
    <div className="flex items-center gap-2 text-xs">
      <span className="w-24">{label}</span>
      <span className={MUTED}>{text}</span>
    </div>
  );
}

/** A text item of an edit line's strip (`docs/design-system.md`, `ToggleGroup`): its word is its name. */
function option<T extends string>(value: T, text: string, width?: number, greyed?: string) {
  return { value, label: text, tooltip: "", icon: null, text, width: width ?? 8 * text.length + 20, greyed };
}

function OutputLine({
  title,
  form,
  row,
  view,
  api,
  onClose,
  onSent,
}: {
  title: string;
  form: OutputForm;
  row: OutputRow | null;
  view: OutputsView;
  api: OutputsApi;
  /** A line that ended as stored passes the number it stored, a cancelled one nothing. */
  onClose: (stored?: number) => void;
  onSent: () => void;
}) {
  const [draft, setDraft] = useState(form);
  const [refusal, setRefusal] = useState("");
  // The line stays open from the press until the connector's answer: it closes when the write
  // ended as stored and tells its own failure otherwise (ux-notes 7.5).
  const [sent, setSent] = useState<string | null>(null);
  const sawWrite = useRef(false);
  const air = row?.air === true;
  const writing = sent !== null && view.write?.state === "writing";
  const answered = sent !== null && !writing ? view.write ?? null : null;
  const signature = JSON.stringify(view.rows);
  useEffect(() => {
    if (sent === null) return;
    if (view.write !== undefined) sawWrite.current = true;
    if (view.write === undefined && (sawWrite.current || signature !== sent)) onClose(Number(draft.number));
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [sent, view.write, signature, onClose]);
  const set = (patch: Partial<OutputForm>) => setDraft({ ...draft, ...patch });
  const hooks = hookStrip(view, form.hook, draft.hook);
  const needsHook = draft.target === "hook" && draft.hook === "";
  const tickName = row === null ? "Add output" : `Save ${outputName(row)}`;
  const write = () => {
    if (writing || needsHook) return;
    const entry = entryOf(draft);
    const words = api.edit(row === null ? { op: "add", entry } : { op: "edit", output: row.output, entry });
    if (words === "") {
      sawWrite.current = false;
      setRefusal("");
      setSent(signature);
      onSent();
    } else setRefusal(words);
  };
  const keep = () => {};
  const strip = <T extends string>(label: string, pairs: readonly (readonly [T, string, string?])[], value: T, pick: (value: T) => void) => (
    <div className="flex items-center gap-2 text-xs">
      <span className="w-24">{label}</span>
      <ToggleGroup label={label} options={pairs.map(([id, text, greyed]) => option(id, text, undefined, greyed))} value={value} onChange={(next) => !writing && !(pairs.find(([id]) => id === next)?.[2] !== undefined && next !== value) && pick(next)} itemWidth={64} itemHeight={24} onReturnFocus={keep} />
    </div>
  );
  const field = `h-6 border ${EDGE} bg-transparent px-1 text-xs focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]`;
  const failure = answered === null ? null : outputsFailure(view, "Not saved");
  return (
    <li>
      <div
        role="group"
        aria-label={title}
        className={`my-1 flex flex-col gap-1 rounded-[5px] border ${EDGE} p-2`}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            // the first Escape reverts the field that holds a change, the next one closes the line
            const field = e.target instanceof HTMLInputElement ? (e.target.dataset.field as keyof OutputForm | undefined) : undefined;
            if (field !== undefined && draft[field] !== form[field]) set({ [field]: form[field] });
            else onClose();
          }
          if (e.key === "Enter" && e.target instanceof HTMLInputElement) write();
        }}
      >
        <label className="flex items-center gap-2 text-xs">
          <span className="w-24">Name</span>
          <input autoFocus data-field="name" className={`${field} w-40`} maxLength={24} readOnly={writing} aria-readonly={writing || undefined} value={draft.name} onChange={(e) => set({ name: e.target.value })} />
        </label>
        {air ? (
          <>
            <FixedLine label="Number" text={draft.number} />
            <FixedLine label="Kind" text={draft.kind === "analog" ? "Analog" : "Digital"} />
            <FixedLine label="Target" text={draft.target === "hook" ? "Hook" : "Pin"} />
            {draft.target === "hook" ? <FixedLine label="Hook" text={draft.hook} /> : <FixedLine label="Pin" text={`Pin ${draft.pin}`} />}
          </>
        ) : (
          <>
            <label className="flex items-center gap-2 text-xs">
              <span className="w-24">Number</span>
              <input data-field="number" className={`${field} w-[88px] text-right`} readOnly={writing} aria-readonly={writing || undefined} value={draft.number} onChange={(e) => set({ number: e.target.value })} />
            </label>
            {strip("Kind", [["digital", "Digital"], ["analog", "Analog"]], draft.kind, (kind) => set({ kind }))}
            {strip("Target", [["hook", "Hook"], ["pin", "Pin", view.pin_greyed]], draft.target, (target) => set({ target }))}
          </>
        )}
        {draft.target === "hook" ? (
          <>
            {air ? null : (
              <div className="flex items-center gap-2 text-xs">
                <span className="w-24">Hook</span>
                {hooks.length === 0 ? (
                  <span className={MUTED}>None free on {view.connector}</span>
                ) : (
                  <ToggleGroup label="Hook" options={hooks.map((id) => option(id, id))} value={draft.hook === "" ? null : (draft.hook as string)} onChange={(hook) => !writing && set({ hook })} itemWidth={64} itemHeight={24} onReturnFocus={keep} />
                )}
              </div>
            )}
            <div className="flex items-center gap-2 text-xs">
              <span className="w-24">Safe</span>
              {draft.kind === "digital" ? (
                <ToggleGroup label="Safe" options={[option("Off", "Off", 32), option("On", "On", 32)]} value={Number(draft.safe) > 0 ? "On" : "Off"} onChange={(word) => !writing && set({ safe: word === "On" ? "100" : "0" })} itemWidth={32} itemHeight={24} onReturnFocus={keep} />
              ) : (
                <>
                  <input aria-label="Safe, percent" data-field="safe" className={`${field} w-[88px] text-right`} readOnly={writing} aria-readonly={writing || undefined} value={draft.safe} onChange={(e) => set({ safe: e.target.value })} />
                  <span className={MUTED}>%</span>
                </>
              )}
            </div>
          </>
        ) : air ? null : (
          <label className="flex items-center gap-2 text-xs">
            <span className="w-24">Pin</span>
            <input aria-label="Pin number" data-field="pin" className={`${field} w-[88px] text-right`} readOnly={writing} aria-readonly={writing || undefined} value={draft.pin} onChange={(e) => set({ pin: e.target.value })} />
          </label>
        )}
        <div className="flex items-center gap-2 text-xs">
          <span className="w-24">Timing</span>
          <span className={MUTED}>{draft.target === "hook" ? "Between moves" : "With the motion"}</span>
        </div>
        {refusal === "" && failure === null ? null : (
          <p role="alert" className={`flex items-start gap-1 text-xs ${refusal === "" && view.write?.state !== "invalid" ? "text-[var(--destructive)]" : "text-[var(--field-invalid)]"}`}>
            {refusal === "" && view.write?.state !== "invalid" ? <CircleAlert size={12} aria-hidden className="mt-0.5 shrink-0" /> : null}
            {refusal === "" ? failure : refusal}
          </p>
        )}
        <div className="flex gap-1">
          <Tooltip side="left" content={needsHook ? greyedTip(tickName, "Needs a hook") : tickName}>
            <IconButton
              icon={writing ? LoaderCircle : Check}
              size={24}
              aria-label={tickName}
              aria-description={needsHook ? "Needs a hook" : undefined}
              aria-disabled={needsHook || writing || undefined}
              aria-busy={writing || undefined}
              onClick={write}
            />
          </Tooltip>
          <Tooltip side="left" content="Cancel">
            <IconButton icon={X} size={24} aria-label="Cancel" onClick={() => onClose()} />
          </Tooltip>
        </div>
      </div>
    </li>
  );
}

function OutputItem({
  row,
  view,
  api,
  editing,
  onEdit,
  onSent,
  onDeleted,
  deleteArm,
}: {
  deleteArm: DeleteArm;
  row: OutputRow;
  view: OutputsView;
  api: OutputsApi;
  editing: boolean;
  onEdit: (on: boolean | number) => void;
  onSent: (verb: string) => void;
  /** A delete the session took: the group moves the focus when the row has left. */
  onDeleted: () => void;
}) {
  const name = outputName(row);
  const arm = useArmOn(deleteArm, `delete-output-${row.output}`, `Press again to delete ${name}.`);
  const [refusal, setRefusal] = useState("");
  const editGreyed = view.edit_greyed ?? null;
  const remove = () =>
    editGreyed === null &&
    arm.press(() => {
      const words = api.edit({ op: "delete", output: row.output });
      setRefusal(words);
      if (words === "") {
        onDeleted();
        onSent("Not deleted");
      }
      return words;
    });
  if (editing) return <OutputLine title={`Edit ${name}`} form={formOf(row)} row={row} view={view} api={api} onClose={(stored) => onEdit(stored ?? false)} onSent={() => onSent("Not saved")} />;
  return (
    <li aria-label={`${name}, ${row.output}`} aria-description={outputDetail(row)} className={`flex flex-wrap items-center gap-1 rounded-[5px] px-1 py-1 ${arm.armed ? "bg-[var(--destructive-soft)]" : ""}`} {...arm.zone}>
      <div className="min-w-0 flex-1">
        <div className="flex items-baseline gap-1.5 text-sm text-[var(--toolbar-icon)]">
          {name}
          <span className="text-[11px] text-[var(--panel-muted-fg)]">{row.output}</span>
        </div>
        <div className={`${MUTED} truncate`}>{outputDetail(row)}</div>
      </div>
      {view.owner ? <ValueControl row={row} api={api} /> : <span className={`${row.value === null ? MUTED : "text-xs"} ${SLOT}`}>{row.control === "none" ? "" : row.shown}</span>}
      {view.owner ? (
        <>
          <Tooltip side="left" content={editGreyed === null ? `Edit ${name}` : greyedTip(`Edit ${name}`, editGreyed)}>
            <IconButton
              icon={Pencil}
              size={24}
              data-output-edit={row.output}
              aria-label={`Edit ${name}`}
              aria-disabled={editGreyed !== null || undefined}
              aria-description={editGreyed ?? undefined}
              onClick={() => editGreyed === null && onEdit(true)}
              onKeyDown={(event) => {
                // Delete on the row arms its trash, Enter then confirms (`docs/design-system.md`, "Inline delete confirm").
                if (row.air || editGreyed !== null || (event.key !== "Delete" && !(arm.armed && event.key === "Enter"))) return;
                event.preventDefault();
                remove();
              }}
            />
          </Tooltip>
          {row.air ? (
            <span className="w-6" />
          ) : (
            <Tooltip side="left" content={editGreyed !== null ? greyedTip(`Delete ${name}`, editGreyed) : arm.armed ? `Press again to delete ${name}.` : `Delete ${name}`}>
              <IconButton
                icon={Trash2}
                size={24}
                aria-label={arm.armed ? `Press again to delete ${name}.` : `Delete ${name}`}
                aria-disabled={editGreyed !== null || undefined}
                aria-description={editGreyed ?? undefined}
                {...(arm.armed ? arm.control : {})}
                tabIndex={-1}
                look={arm.armed ? "armed" : "plain"}
                onClick={remove}
              />
            </Tooltip>
          )}
        </>
      ) : null}
      {refusal === "" ? null : (
        <p role="alert" className="order-last basis-full text-xs text-[var(--destructive)]">
          <CircleAlert size={14} aria-hidden className="mr-1 inline" />
          {`Not deleted: ${refusal}`}
        </p>
      )}
    </li>
  );
}

/** The Outputs group; `index` is the group's place for its heading id. */
export function OutputsGroup({ view, api, index, verb, setVerb }: { view: OutputsView; api: OutputsApi; index: number; verb: string; setVerb: (verb: string) => void }) {
  const [editing, setEditing] = useState<number | "add" | null>(null);
  const deleteArm = useDeleteArm();
  const headingId = `group-outputs-${index}`;
  // A line that is open tells its own failure.
  // A line cancelled after its failure was read takes the failure with it (a stale refusal of
  // values that are no longer on screen); a write still on its way tells a later failure here.
  const [dismissed, setDismissed] = useState(false);
  const failure = editing === null && !dismissed ? outputsFailure(view, verb) : null;
  const addGreyed = view.add_greyed ?? (editing === "add" ? "Adding an output" : null);
  const section = useRef<HTMLElement>(null);
  // The control to focus once the line is gone (`ux-notes.md` 7.10): a row's Edit, else Add output.
  const want = useRef<number | "add" | null>(null);
  const afterDelete = useRef<{ output: number; next: number | null } | null>(null);
  const lastFocus = useRef<Element | null>(null);
  const closeLine = (stored?: number) => {
    setDismissed(view.write !== undefined && view.write.state !== "writing");
    want.current = stored ?? (editing === "add" || editing === null ? "add" : editing);
    setEditing(null);
  };
  useEffect(() => {
    const root = section.current;
    const edit = (n: number) => root?.querySelector<HTMLElement>(`[data-output-edit="${n}"]`);
    const addButton = root?.querySelector<HTMLElement>("button[data-output-add]");
    const done = afterDelete.current;
    if (done !== null && !view.rows.some((r) => r.output === done.output)) {
      afterDelete.current = null;
      (done.next === null ? addButton : (edit(done.next) ?? addButton))?.focus();
    } else if (want.current !== null && editing === null) {
      const to = want.current === "add" ? addButton : edit(want.current) ?? addButton;
      want.current = null;
      to?.focus();
    }
  });
  // A control that had the focus and left the page (a cause that turned the group read-only): the
  // Settings tab's body takes it (`ux-notes.md` 7.10).
  useEffect(() => {
    const last = lastFocus.current;
    if (last === null || last.isConnected) return;
    lastFocus.current = null;
    if (document.activeElement === null || document.activeElement === document.body) {
      section.current?.closest<HTMLElement>("[data-settings-body]")?.focus();
    }
  });
  // The group itself leaves (the link went): a focus inside it goes to the Settings tab's body.
  useLayoutEffect(() => {
    const node = section.current;
    return () => {
      if (node?.contains(document.activeElement)) node.closest<HTMLElement>("[data-settings-body]")?.focus();
    };
  }, []);
  const sent = (verb: string) => {
    setDismissed(false);
    setVerb(verb);
  };
  return (
    <section ref={section} aria-labelledby={headingId} className={`mt-2 border-t ${EDGE} pt-2`} onFocus={(event) => (lastFocus.current = event.target)}>
      <h3 id={headingId} className={`${SECTION_HEADING} sticky top-0 z-10 flex h-7 items-center gap-1.5 border-b ${EDGE} bg-[var(--panel-bg)]`}>
        Outputs
        <span className="text-[11px] font-normal text-[var(--panel-muted-fg)]">{outputsCount(view)}</span>
      </h3>
      {view.owner ? (
        <div className="py-1">
          <Button
            variant="secondary"
            size="bar"
            icon={Plus}
            data-output-add=""
            aria-label={`Add output to ${view.connector}`}
            aria-disabled={addGreyed !== null || undefined}
            tooltip={addGreyed === null ? undefined : greyedTip(`Add output to ${view.connector}`, addGreyed)}
            aria-description={addGreyed ?? undefined}
            onClick={() => addGreyed === null && setEditing("add")}
          >
            Add output
          </Button>
        </div>
      ) : null}
      <ul aria-labelledby={headingId}>
        {view.rows.map((row) => (
          <OutputItem key={row.output} deleteArm={deleteArm} row={row} view={view} api={api} editing={editing === row.output} onEdit={(on) => (on === true ? setEditing(row.output) : closeLine(on === false ? undefined : on))} onSent={sent} onDeleted={() => (afterDelete.current = { output: row.output, next: focusAfterDelete(view.rows, row.output) })} />
        ))}
        {editing === "add" ? <OutputLine title="Add output" form={newForm(view)} row={null} view={view} api={api} onClose={closeLine} onSent={() => sent("Not saved")} /> : null}
      </ul>
      <div role="status" aria-live="polite" className="sr-only">
        {deleteArm.status}
      </div>
      {failure === null ? null : (
        <p role="alert" className="mt-1 flex items-start gap-1 text-xs text-[var(--destructive)]">
          <CircleAlert size={12} aria-hidden className="mt-0.5 shrink-0" />
          {failure}
        </p>
      )}
    </section>
  );
}
