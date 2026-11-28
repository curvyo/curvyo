import { useEffect, useRef, useState } from "react";
import { BookmarkCheck, BookmarkPlus, ChevronDown, ChevronRight, Copy, Ellipsis, Plus, Trash2 } from "lucide-react";

import { InlinePickList } from "@/components/InlinePickList";
import { LibrarySyncToggle } from "@/components/LibrarySyncToggle";
import { EntryField } from "@/components/panel/EntryField";
import { Tooltip } from "@/components/ui/tooltip";
import { MachineBody } from "@/components/workbench/MachineBody";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { LibrarySyncApi } from "@/lib/devicesApi";
import { profileRowKey } from "@/lib/machineBlockKeys";
import { librarySyncOn } from "@/lib/librarySyncView";
import { setMachineWriteFailureHandler } from "@/lib/machineProfilesFile";
import {
  nameRequested,
  openOnEntry,
  rememberOpen,
  rememberedOpen,
  requestName,
  requestRow,
  requestedRow,
  sectionFolded,
  takeNameRequest,
  takeRowRequest,
} from "@/lib/machinesTabMemory";
import type { MachinePicker, MachineRow } from "@/lib/machinesView";

const HEADING = "text-[11px] font-semibold text-[var(--panel-muted-fg)]";
const ICON =
  "flex size-7 shrink-0 items-center justify-center rounded text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:size-9";
const TEXT_BUTTON =
  "flex h-7 items-center gap-1 rounded border border-[color-mix(in_srgb,var(--toolbar-icon)_40%,transparent)] px-2 text-xs text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:min-h-9";

/** The write-failure alert (UX unify 4.4): the library is read back from storage. */
const WRITE_FAILED = "Could not save the machine. Nothing was changed.";
/** How long the alert stays. */
const NOTICE_MS = 3000;

/**
 * The Machine group of an output page's Document tab (ADR 0098 decision 4, UX unify 4.1): the
 * profile pick of the page's family, the "…" that opens the machine in the Machines tab, and the
 * state row while one applies ("Differs from profile" with Reset, "Not in your machines" with
 * Save as machine). The machine's fields live in the Machines tab.
 */
export function MachineGroup({
  picker,
  workbenches,
  onOpenMachines,
  onReturnFocus,
}: {
  picker: MachinePicker;
  workbenches: WorkbenchesApi;
  onOpenMachines: () => void;
  onReturnFocus: () => void;
}) {
  return (
    <section aria-label="Machine" className="flex flex-col gap-1">
      <h3 className={HEADING}>Machine</h3>
      <div className="flex items-center gap-1">
        <div className="min-w-0 flex-1">
          <InlinePickList
            label={picker.name}
            className="flex h-7 w-full items-center justify-between rounded border border-[var(--field-border)] bg-[var(--field-bg,white)] px-2 text-sm pointer-coarse:min-h-9"
            rows={picker.profiles.map((p) => ({ id: p.id, name: p.name, detail: p.detail }))}
            onPick={(id) => {
              if (workbenches.output.pick(id)) onReturnFocus();
            }}
          />
        </div>
        <Tooltip content="Edit machine" side="bottom">
          <button
            type="button"
            aria-label={`Edit machine ${picker.name}`}
            className={ICON}
            onClick={() => {
              requestRow(picker.id);
              onOpenMachines();
            }}
          >
            <Ellipsis size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
          </button>
        </Tooltip>
      </div>
      {picker.state === "differs" ? (
        <div className="flex items-center justify-between gap-2 text-xs text-[var(--panel-muted-fg)]">
          <span>Differs from profile</span>
          <Tooltip content="Reset from profile" side="bottom">
            <button type="button" aria-label="Reset from profile" className={ICON} onClick={() => workbenches.output.reset()}>
              <BookmarkCheck size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
            </button>
          </Tooltip>
        </div>
      ) : picker.state === "missing" ? (
        <div className="flex items-center justify-between gap-2 text-xs text-[var(--panel-muted-fg)]">
          <span>Not in your machines</span>
          <Tooltip content="Save as machine" side="bottom">
            <button type="button" aria-label="Save as machine" className={ICON} onClick={() => workbenches.output.saveAs()}>
              <BookmarkPlus size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
            </button>
          </Tooltip>
        </div>
      ) : null}
    </section>
  );
}

/** One machine row with its actions and, unfolded, its body. */
function MachineRowView({
  row,
  open,
  onToggle,
  onDuplicate,
  workbenches,
  onReturnFocus,
  follow,
  library,
}: {
  row: MachineRow;
  open: boolean;
  onToggle: () => void;
  /** Duplicate (button, Ctrl+D): the copy unfolds with its Name field open. */
  onDuplicate: () => void;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
  follow: { sentence: string } | null;
  library?: LibrarySyncApi;
}) {
  const syncOn = library ? librarySyncOn(library.view, "machines", row.id) : false;
  const toggleSync = () => {
    if (library && !row.builtin) library.switch("machine", row.id, !syncOn);
  };
  const [armed, setArmed] = useState(false);
  // "+ Machine" and Duplicate open the new row's Name field (UX unify 4.2, Proposal).
  const [renaming, setRenaming] = useState(() => nameRequested(row.id));
  useEffect(() => {
    takeNameRequest(row.id);
  }, [row.id]);
  const nameRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (open && takeRowRequest(row.id)) nameRef.current?.focus();
  }, [open, row.id]);
  return (
    <li
      className="flex flex-col rounded-md"
      style={armed ? { background: "color-mix(in srgb, var(--destructive) 12%, transparent)" } : undefined}
    >
      <div className="flex min-h-10 items-center gap-1 px-1 pointer-coarse:min-h-12">
        {renaming ? (
          <EntryField
            label="Name"
            shown={row.name}
            mixed={false}
            width={160}
            align="left"
            autoFocus
            onSubmit={(text) => (workbenches.machines.rename(row.id, text) ? "committed" : "unchanged")}
            messages={{}}
            onReturnFocus={() => setRenaming(false)}
            onClose={() => setRenaming(false)}
            commitOnBlur
          />
        ) : (
          // The full name as the shared tooltip: a long one ends in an ellipsis (`0164` F54).
          <Tooltip content={row.name} side="bottom">
          <button
            ref={nameRef}
            type="button"
            aria-label={`${row.name}, ${row.line2}`}
            aria-expanded={open}
            onClick={onToggle}
            onDoubleClick={() => !row.builtin && setRenaming(true)}
            onKeyDown={(event) => {
              // The `0026` §3 row keys: F2 renames, Ctrl+D duplicates, S syncs, Delete arms.
              const action = profileRowKey(event.key, event.ctrlKey || event.metaKey, 0, 1);
              if (action?.kind === "rename" && !row.builtin) setRenaming(true);
              else if (action?.kind === "duplicate") {
                event.preventDefault();
                onDuplicate();
              } else if (action?.kind === "sync") toggleSync();
              else if (action?.kind === "delete" && !row.builtin) {
                if (armed) workbenches.machines.remove(row.id);
                setArmed(!armed);
              }
            }}
            className="flex min-w-0 flex-1 flex-col items-start text-left outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
          >
            {/* `w-full`: a span in a column flex box sizes to its text, so only a bounded width
                ends a long name in an ellipsis before the row's buttons. */}
            <span className="w-full truncate text-sm text-[var(--toolbar-icon)]">{row.name}</span>
            <span className="w-full truncate text-[11px] text-[var(--panel-muted-fg)]">{row.line2}</span>
          </button>
          </Tooltip>
        )}
        <Tooltip content="Duplicate" side="bottom">
          <button type="button" aria-label={`Duplicate ${row.name}`} className={ICON} onClick={onDuplicate}>
            <Copy size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
          </button>
        </Tooltip>
        {library && !row.builtin ? (
          <LibrarySyncToggle name={row.name} on={syncOn} view={library.view} onToggle={toggleSync} slot="flex size-7" />
        ) : null}
        {row.builtin ? null : (
          <button
            type="button"
            aria-label={armed ? `Press again to delete ${row.name}. Pages keep their copy.` : `Delete ${row.name}`}
            className={ICON}
            onBlur={() => setArmed(false)}
            onClick={() => {
              if (armed) {
                workbenches.machines.remove(row.id);
                setArmed(false);
              } else setArmed(true);
            }}
          >
            <Trash2 size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
          </button>
        )}
      </div>
      {open ? <MachineBody row={row} workbenches={workbenches} onReturnFocus={onReturnFocus} follow={follow} /> : null}
    </li>
  );
}

/**
 * The Machines tab (ADR 0098 decision 4, UX unify 4.2 to 4.5): one section per enabled family,
 * the active page's family first and unfolded, "+ Machine", rows with Duplicate, rename and the
 * armed trash, one body open at a time, and the inline offer to update the pages.
 */
export function MachinesTab({
  workbenches,
  onReturnFocus,
  library,
}: {
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
  /** The library sync's toggles (`specs/0116-library-sync`). */
  library?: LibrarySyncApi;
}) {
  const view = workbenches.machines.view;
  const [folded, setFolded] = useState<Record<string, boolean>>({});
  // The "…" request, else the row left unfolded on the last visit (UX unify 4.4).
  // Before the view is read nothing can be checked: an id no row has unfolds nothing.
  const [open, setOpen] = useState<string | null>(() =>
    view
      ? openOnEntry(requestedRow(), rememberedOpen(), view.sections.flatMap((s) => s.rows.map((r) => r.id)))
      : (requestedRow() ?? rememberedOpen()),
  );
  // The memory follows the open row, the one the tab opened with included.
  useEffect(() => rememberOpen(open), [open]);
  const opened = (id: string) => {
    if (id === "") return;
    requestName(id);
    setOpen(id);
  };
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    setMachineWriteFailureHandler(() => setFailed(true));
    return () => setMachineWriteFailureHandler(null);
  }, []);
  useEffect(() => {
    if (!failed) return;
    const timer = window.setTimeout(() => setFailed(false), NOTICE_MS);
    return () => window.clearTimeout(timer);
  }, [failed]);
  if (!view) return null;
  return (
    <div className="flex flex-col gap-4">
      <h2 className="text-sm font-semibold text-[var(--toolbar-icon)]">Machines</h2>
      {failed ? (
        <p role="alert" className="text-xs text-[var(--field-invalid)]">
          {WRITE_FAILED}
        </p>
      ) : null}
      {library !== undefined && library.view === null ? (
        <p role="status" className="text-xs text-[var(--panel-muted-fg)]">
          Pair a device to sync machine profiles.
        </p>
      ) : null}
      {view.sections.map((section) => {
        const isFolded = sectionFolded(folded[section.family], section.active, section.rows.map((r) => r.id), open);
        return (
          <section key={section.family} aria-label={`${section.word} machines`} className="flex flex-col gap-1">
            <div className="flex items-center justify-between">
              <button
                type="button"
                aria-expanded={!isFolded}
                aria-label={`${section.word} machines, ${section.rows.length}`}
                className="flex h-7 items-center gap-1 text-[11px] font-semibold text-[var(--panel-muted-fg)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
                onClick={() => setFolded({ ...folded, [section.family]: !isFolded })}
              >
                {isFolded ? (
                  <ChevronRight size={14} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
                ) : (
                  <ChevronDown size={14} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
                )}
                {section.word} · {section.rows.length}
              </button>
              {isFolded ? null : (
                <button
                  type="button"
                  className={TEXT_BUTTON}
                  onClick={() => opened(workbenches.machines.add(section.family))}
                >
                  <Plus size={14} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
                  Machine
                </button>
              )}
            </div>
            {isFolded ? null : (
              <>
                {section.notices.map((notice) => (
                  <p key={notice} role="status" className="rounded-md p-2 text-xs text-[var(--toolbar-icon)]" style={{ background: "var(--toolbar-bg)" }}>
                    {notice}
                  </p>
                ))}
                <ul role="list" className="flex flex-col">
                  {section.rows.map((row) => (
                    <MachineRowView
                      key={row.id}
                      row={row}
                      open={open === row.id}
                      onToggle={() => {
                        if (open === row.id) workbenches.machines.keep();
                        setOpen(open === row.id ? null : row.id);
                      }}
                      onDuplicate={() => opened(workbenches.machines.duplicate(row.id))}
                      workbenches={workbenches}
                      onReturnFocus={onReturnFocus}
                      follow={view.follow && view.follow.id === row.id ? view.follow : null}
                      library={library}
                    />
                  ))}
                </ul>
              </>
            )}
          </section>
        );
      })}
    </div>
  );
}
