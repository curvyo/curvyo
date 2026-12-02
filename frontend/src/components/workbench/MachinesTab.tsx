import { useEffect, useRef, useState } from "react";
import {
  BookmarkCheck,
  BookmarkPlus,
  ChevronDown,
  ChevronRight,
  Copy,
  Ellipsis,
  FilePlus2,
  Plus,
  RectangleHorizontal,
  Trash2,
} from "lucide-react";

import { InlinePickList } from "@/components/InlinePickList";
import { LibrarySyncToggle } from "@/components/LibrarySyncToggle";
import { EntryField } from "@/components/panel/EntryField";
import { SettingsValueField } from "@/components/panel/SettingsNumberFields";
import { ToggleButton } from "@/components/ui/toggle-button";
import { Tooltip } from "@/components/ui/tooltip";
import { MachineBody } from "@/components/workbench/MachineBody";
import { ARM_TRASH, ARM_ZONE, type DeleteArm, useDeleteArm } from "@/hooks/useDeleteArm";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { LibrarySyncApi } from "@/lib/devicesApi";
import { profileRowKey } from "@/lib/machineBlockKeys";
import { librarySyncOn } from "@/lib/librarySyncView";
import { setMachineWriteFailureHandler } from "@/lib/machineProfilesFile";
import {
  nameRequested,
  requestName,
  requestRow,
  requestedRow,
  sectionFolded,
  takeNameRequest,
  takeRowRequest,
} from "@/lib/machinesTabMemory";
import type { CncStock, MachinePicker, MachineRow } from "@/lib/machinesView";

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
 * profile pick of the page's family, the "…" that opens the machine in the Machines tab, the
 * Work area pick of a plotter or embroidery page (lead decision 2026-11-28), and the state row
 * while one applies ("Differs from profile" with Reset, "Not in your machines" with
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
      {picker.workAreas ? (
        <InlinePickList
          label={`Work area: ${picker.workAreaName ?? ""}`}
          className="flex h-7 w-full items-center justify-between rounded border border-[var(--field-border)] bg-[var(--field-bg,white)] px-2 text-sm pointer-coarse:min-h-9"
          rows={picker.workAreas.map((a) => ({ id: String(a.index), name: a.name, detail: a.detail }))}
          onPick={(id) => {
            if (workbenches.output.pickWorkArea(Number(id))) onReturnFocus();
          }}
        />
      ) : null}
      {picker.workAreaNotice ? (
        <div className="text-xs text-[var(--panel-muted-fg)]">{picker.workAreaNotice}</div>
      ) : null}
      {picker.fabric ? (
        // `specs/0160` `ux-notes.md` 22.3: the Fabric pick under the Work area pick, the same component.
        <InlinePickList
          label={`Fabric: ${picker.fabric.chosen?.name ?? "No fabric"}`}
          className="flex h-7 w-full items-center justify-between rounded border border-[var(--field-border)] bg-[var(--field-bg,white)] px-2 text-sm pointer-coarse:min-h-9"
          rows={[{ id: "", name: "No fabric", detail: "" }, ...picker.fabric.options.map((f) => ({ id: f.id, name: f.name, detail: "" }))]}
          onPick={(id) => {
            if (workbenches.output.useFabric(id)) onReturnFocus();
          }}
        />
      ) : null}
      {picker.cncMaterial ? (
        // `specs/0161` `ux-notes.md` 20.3: the page's Material under the profile row, one step.
        <InlinePickList
          label={`Material: ${picker.cncMaterial.value}`}
          className="flex h-7 w-full items-center justify-between rounded border border-[var(--field-border)] bg-[var(--field-bg,white)] px-2 text-sm pointer-coarse:min-h-9"
          rows={["Default", ...picker.cncMaterial.names].map((name) => ({ id: name, name, detail: "" }))}
          onPick={(id) => {
            if (workbenches.output.useCncMaterial(id)) onReturnFocus();
          }}
        />
      ) : null}
      {picker.cncStock ? <StockBlock stock={picker.cncStock} workbenches={workbenches} onReturnFocus={onReturnFocus} /> : null}
      {picker.fabric?.chosen?.missing ? (
        <div className="flex items-center justify-between gap-2 text-xs text-[var(--panel-muted-fg)]">
          <span>Fabric not in your library</span>
          <Tooltip content="Save to library" side="bottom">
            <button type="button" aria-label="Save to library" className={ICON} onClick={() => workbenches.output.saveFabric()}>
              <BookmarkPlus size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
            </button>
          </Tooltip>
        </div>
      ) : null}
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

/**
 * A CNC page's Stock (`specs/0161` `ux-notes.md` 26.1): the switch after the Material pick, one
 * step "Stock", and while on Width and Length, X and Y, Thickness, Into the bed as the settings
 * Value fields, each change one step "Edit stock" with the session's range message.
 */
function StockBlock({
  stock,
  workbenches,
  onReturnFocus,
}: {
  stock: CncStock;
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
}) {
  const field = (f: CncStock["fields"][number]) => (
    <SettingsValueField
      key={f.key}
      label={f.label}
      name={`${f.label}, mm`}
      value={f.value}
      track={{ min: f.min, max: Math.max(f.min, f.max), step: f.key === "into_bed" || f.key === "thickness" ? 0.1 : 1, decimals: 1 }}
      unit="mm"
      unitWords="millimetres"
      width={f.width}
      onCommit={(text) => workbenches.output.editCncStock(f.key, text)}
      onReturnFocus={onReturnFocus}
    />
  );
  const rows = [
    ["width", "length"],
    ["x", "y"],
    ["thickness"],
    ["into_bed"],
  ].map((keys) => stock.fields.filter((f) => keys.includes(f.key)));
  return (
    <div className="flex flex-col gap-1">
      <ToggleButton
        icon={RectangleHorizontal}
        label="Stock"
        pressed={stock.on}
        onPressedChange={(on) => workbenches.output.setCncStock(on)}
        onReturnFocus={onReturnFocus}
      />
      {stock.on
        ? rows
            .filter((row) => row.length > 0)
            .map((row) => (
              <div key={row.map((f) => f.key).join("-")} className="flex gap-1">
                {row.map(field)}
              </div>
            ))
        : null}
    </div>
  );
}

/** One machine row with its actions and its body, always unfolded (customer 2026-11-29). */
function MachineRowView({
  row,
  process,
  arm,
  onDuplicate,
  workbenches,
  onReturnFocus,
  follow,
  library,
}: {
  row: MachineRow;
  /** The process a page of this machine is added with. */
  process: string;
  /** The tab's one armed trash (`specs/0081`). */
  arm: DeleteArm;
  /** Duplicate (button, Ctrl+D): the copy opens its Name field. */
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
  const armKey = `machine:${row.id}`;
  const armed = arm.armed === armKey;
  const pressTrash = () =>
    arm.press(armKey, `Press again to delete ${row.name}. Pages keep their copy.`, () =>
      workbenches.machines.remove(row.id) ? `${row.name} deleted.` : "",
    );
  // "+ Machine" and Duplicate open the new row's Name field (UX unify 4.2, Proposal).
  const [renaming, setRenaming] = useState(() => nameRequested(row.id));
  useEffect(() => {
    takeNameRequest(row.id);
  }, [row.id]);
  const nameRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (takeRowRequest(row.id)) nameRef.current?.focus();
  }, [row.id]);
  return (
    <li {...{ [ARM_ZONE]: armKey }} className={`flex flex-col rounded-md ${armed ? "bg-[var(--destructive-soft)]" : ""}`}>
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
            onDoubleClick={() => !row.builtin && setRenaming(true)}
            onKeyDown={(event) => {
              // The `0026` §3 row keys: F2 renames, Ctrl+D duplicates, S syncs, Delete arms.
              const action = profileRowKey(event.key, event.ctrlKey || event.metaKey, 0, 1);
              if (action?.kind === "rename" && !row.builtin) setRenaming(true);
              else if (action?.kind === "duplicate") {
                event.preventDefault();
                onDuplicate();
              } else if (action?.kind === "sync") toggleSync();
              else if (action?.kind === "delete" && !row.builtin) pressTrash();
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
        <Tooltip content="Add page" side="bottom">
          <button
            type="button"
            aria-label={`Add page of ${row.name}`}
            className={ICON}
            onClick={() => {
              if (workbenches.addPage(process, row.id)) onReturnFocus();
            }}
          >
            <FilePlus2 size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
          </button>
        </Tooltip>
        <Tooltip content="Duplicate" side="bottom">
          <button type="button" aria-label={`Duplicate ${row.name}`} className={ICON} onClick={onDuplicate}>
            <Copy size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
          </button>
        </Tooltip>
        {library && !row.builtin ? (
          <LibrarySyncToggle name={row.name} on={syncOn} view={library.view} onToggle={toggleSync} slot="flex size-7" />
        ) : null}
        {row.builtin ? null : (
          <Tooltip content={armed ? "Press again to delete" : "Delete"} side="bottom">
          <button
            type="button"
            {...{ [ARM_TRASH]: armKey }}
            aria-label={armed ? `Press again to delete ${row.name}. Pages keep their copy.` : `Delete ${row.name}`}
            className={
              armed
                ? "flex size-7 shrink-0 items-center justify-center rounded-[5px] bg-[var(--destructive)] text-white outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:size-9"
                : ICON
            }
            onClick={pressTrash}
          >
            <Trash2 size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
          </button>
          </Tooltip>
        )}
      </div>
      <MachineBody row={row} workbenches={workbenches} onReturnFocus={onReturnFocus} follow={follow} arm={arm} />
    </li>
  );
}

/**
 * The Machines tab (ADR 0098 decision 4, UX unify 4.2 to 4.5): one section per enabled family,
 * the active page's family first and unfolded, "+ Machine", rows with Add page, Duplicate,
 * rename and the armed trash, every body shown (customer 2026-11-29), and the inline offer to
 * update the pages.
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
  // The "…" request unfolds its section (UX unify 4.4); read once, its row uses it up.
  const [requested] = useState(requestedRow);
  const arm = useDeleteArm();
  const opened = (id: string) => {
    if (id !== "") requestName(id);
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
        const isFolded = sectionFolded(folded[section.family], section.active, section.rows.map((r) => r.id), requested);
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
                      process={section.process}
                      arm={arm}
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
      <div role="status" aria-atomic="true" className="sr-only">
        {arm.status}
      </div>
    </div>
  );
}
