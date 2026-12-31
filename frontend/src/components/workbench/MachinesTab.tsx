import { createElement, useEffect, useRef, useState } from "react";
import {
  BookmarkCheck,
  BookmarkPlus,
  ChevronDown,
  ChevronRight,
  ChevronsDown,
  ChevronsUp,
  Copy,
  Ellipsis,
  Trash2,
} from "lucide-react";

import { InlinePickList } from "@/components/InlinePickList";
import { LibrarySyncToggle } from "@/components/LibrarySyncToggle";
import { EntryField } from "@/components/panel/EntryField";
import { fieldClass, GLYPH, iconButtonClass, SECTION_HEADING, SMALL_GLYPH } from "@/components/ui/looks";
import { CncSafeRange } from "@/components/panel/CncSafeRange";
import { Tooltip } from "@/components/ui/tooltip";
import { MachineBody } from "@/components/workbench/MachineBody";
import { MachinePickTrigger } from "@/components/workbench/MachinePick";
import { MachineDifferences } from "@/components/workbench/MachineDifferences";
import { DuePill } from "@/components/workbench/MaintenanceGroup";
import { HistoryFolds } from "@/lib/historyFolds";
import { SafetyNoticesView } from "@/components/workbench/SafetyNoticesView";
import { safetyRowKey } from "@/lib/safetyNotices";
import { useSafetyNotices } from "@/hooks/useSafetyNotices";
import { useServiceView } from "@/hooks/useServiceView";
import { dueOf, dueSentence, pillText, dueTasksOf } from "@/lib/serviceState";
import { ARM_TRASH, ARM_ZONE, type DeleteArm, useDeleteArm } from "@/hooks/useDeleteArm";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { LibrarySyncApi } from "@/lib/devicesApi";
import { ConnectorsSection } from "@/components/workbench/ConnectorsSection";
import { profileFacts } from "@/lib/connectorProfiles";
import { EnrolContext } from "@/components/workbench/EnrolContext";
import type { ConnectorsApi } from "@/hooks/useConnectors";
import type { EnrolApi } from "@/hooks/useEnrol";
import { pathOf as profilePath } from "@/lib/cloudConnectors";
import { profileRowKey } from "@/lib/machineBlockKeys";
import { librarySyncOn } from "@/lib/librarySyncView";
import { bindProfile } from "@/lib/cloudConnectors";
import type { ListedMachine } from "@/lib/connectorSetup";
import { setMachineWriteFailureHandler } from "@/lib/machineProfilesFile";
import {
  collapseAll,
  nameRequested,
  readOpenRows,
  requestName,
  requestRow,
  requestedRow,
  takeNameRequest,
  takeRowRequest,
  historyKeysOf,
  withRow,
  writeOpenRows,
} from "@/lib/machinesTabMemory";
import type { MachinePicker, MachineRow } from "@/lib/machinesView";
import { glyphOf } from "@/workbenches/iconNames";

const ICON = iconButtonClass("plain", 28);
/** A Document-tab pick's closed row: the field look. */
const PICK = fieldClass({ extra: "flex w-full items-center justify-between px-2 pointer-coarse:min-h-9" });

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
  const section = useRef<HTMLElement>(null);
  /** Focus after Take from machine: the profile button, as after Reset from profile. */
  const focusProfile = () => section.current?.querySelector<HTMLElement>("[data-machine-profile] button")?.focus();
  return (
    <section ref={section} aria-label="Machine" className="flex flex-col gap-1">
      <h3 className={SECTION_HEADING}>Machine</h3>
      <div className="flex items-center gap-1">
        <div data-machine-profile="" className="min-w-0 flex-1">
          <InlinePickList
            label={picker.name}
            className={PICK}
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
            <Ellipsis {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
      </div>
      {picker.heads ? (
        // `specs/qg91-machine-heads` UX 2.1: the Head pick under the profile row, one step "Change head".
        <InlinePickList
          label={`Head: ${picker.heads.name}`}
          className={PICK}
          rows={picker.heads.rows.map((h) => ({
            id: h.id,
            name: h.name,
            detail: h.detail,
            cutDetail: true,
            ariaLabel: h.detail === "" ? undefined : `${h.name}, ${h.detail}`,
          }))}
          onPick={(id) => {
            if (workbenches.output.pickHead(id)) onReturnFocus();
          }}
        />
      ) : null}
      {picker.workAreas ? (
        <InlinePickList
          label={`Work area: ${picker.workAreaName ?? ""}`}
          className={PICK}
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
          className={PICK}
          rows={[{ id: "", name: "No fabric", detail: "" }, ...picker.fabric.options.map((f) => ({ id: f.id, name: f.name, detail: "" }))]}
          onPick={(id) => {
            if (workbenches.output.useFabric(id)) onReturnFocus();
          }}
        />
      ) : null}
      {picker.cncMaterial ? (
        // `specs/0161` `ux-notes.md` 20.3: the page's Material under the profile row, one step. The CNC
        // materials come with their id, so two of one name both pick (`specs/hhhm-cnc-materials` 4).
        <>
          <InlinePickList
            label={`Material: ${picker.cncMaterial.value}`}
            className={PICK}
            rows={cncMaterialRows(picker)}
            onPick={(key) => {
              const row = cncMaterialRows(picker).find((r) => r.id === key);
              if (row && workbenches.output.useCncMaterial(row.pick, row.materialId)) onReturnFocus();
            }}
          />
          {picker.cncMaterials?.missing ? (
            <div className="flex items-center justify-between gap-2 text-xs text-[var(--panel-muted-fg)]">
              <span>Not in your library</span>
              <Tooltip content="Save to library" side="bottom">
                <button
                  type="button"
                  aria-label="Save to library"
                  className={ICON}
                  onClick={() => {
                    if (picker.cncMaterials?.missing) workbenches.cnc.saveMaterial(picker.cncMaterials.missing.id);
                  }}
                >
                  <BookmarkPlus {...GLYPH} aria-hidden />
                </button>
              </Tooltip>
            </div>
          ) : null}
        </>
      ) : null}
      {picker.cncSafeRange ? (
        <CncSafeRange
          value={picker.cncSafeRange.value}
          line={picker.cncSafeRange.line}
          window={picker.cncSafeRange.window}
          onSet={(percent) => {
            workbenches.output.setCncSafeRange(percent);
            return "";
          }}
          onReturnFocus={onReturnFocus}
        />
      ) : null}
      {picker.fabric?.chosen?.missing ? (
        <div className="flex items-center justify-between gap-2 text-xs text-[var(--panel-muted-fg)]">
          <span>Fabric not in your library</span>
          <Tooltip content="Save to library" side="bottom">
            <button type="button" aria-label="Save to library" className={ICON} onClick={() => workbenches.output.saveFabric()}>
              <BookmarkPlus {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        </div>
      ) : null}
      <MachineDifferences machineId="" profileId={picker.id} address={picker.address ?? ""} place="page" workbenches={workbenches} onFocusTarget={focusProfile} />
      {picker.state === "differs" ? (
        <div className="flex items-center justify-between gap-2 text-xs text-[var(--panel-muted-fg)]">
          <span>Differs from profile</span>
          <Tooltip content="Reset from profile" side="bottom">
            <button type="button" aria-label="Reset from profile" className={ICON} onClick={() => workbenches.output.reset()}>
              <BookmarkCheck {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        </div>
      ) : picker.state === "missing" ? (
        <div className="flex items-center justify-between gap-2 text-xs text-[var(--panel-muted-fg)]">
          <span>Not in your machines</span>
          <Tooltip content="Save as machine" side="bottom">
            <button type="button" aria-label="Save as machine" className={ICON} onClick={() => workbenches.output.saveAs()}>
              <BookmarkPlus {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        </div>
      ) : null}
    </section>
  );
}

/** The page-use dot and the Duplicate, sync and Delete buttons of a machine row. */
function RowButtons({
  row,
  library,
  armed,
  armKey,
  syncOn,
  onDuplicate,
  onToggleSync,
  onTrash,
}: {
  row: MachineRow;
  library?: LibrarySyncApi;
  armed: boolean;
  armKey: string;
  syncOn: boolean;
  onDuplicate: () => void;
  onToggleSync: () => void;
  onTrash: () => void;
}) {
  return (
    <>
        {row.used ? <span aria-hidden className="size-1.5 shrink-0 rounded-full bg-[var(--editor-accent)]" /> : null}
        <Tooltip content="Duplicate" side="bottom">
          <button type="button" aria-label={`Duplicate ${row.name}`} className={ICON} onClick={onDuplicate}>
            <Copy {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
        {library && !row.builtin ? (
          <LibrarySyncToggle name={row.name} on={syncOn} view={library.view} onToggle={onToggleSync} slot="flex size-7" />
        ) : null}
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
            onClick={onTrash}
          >
            <Trash2 {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
    </>
  );
}

/** A machine row's name button: a single press does not toggle (UX MP6), a double-click renames,
 * and the `0026` §3 row keys act on the row. */
function RowName({
  row,
  due,
  nameRef,
  onToggle,
  onRename,
  onDuplicate,
  onToggleSync,
  onTrash,
}: {
  row: MachineRow;
  /** ", 1 maintenance task due" or empty (`specs/zxzg-machine-maintenance` UX notes 2). */
  due: string;
  nameRef: React.RefObject<HTMLButtonElement | null>;
  onToggle: (open: boolean) => void;
  onRename: () => void;
  onDuplicate: () => void;
  onToggleSync: () => void;
  onTrash: () => void;
}) {
  return (
          // The full name as the shared tooltip: a long one ends in an ellipsis (`0164` F54).
          <Tooltip content={row.name} side="bottom">
          <button
            ref={nameRef}
            type="button"
            aria-label={`${row.name}, ${row.line2}${due}${row.used ? ", used by this page" : ""}`}
            // A single press does not toggle (UX MP6): a double-click renames.
            onDoubleClick={() => !row.builtin && onRename()}
            onKeyDown={(event) => {
              // The `0026` §3 row keys: F2 renames, Ctrl+D duplicates, S syncs, Delete arms; the
              // tree's Right opens the row and Left closes it (UX MP6).
              if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
                event.preventDefault();
                onToggle(event.key === "ArrowRight");
                return;
              }
              const action = profileRowKey(event.key, event.ctrlKey || event.metaKey, 0, 1);
              if (action?.kind === "rename" && !row.builtin) onRename();
              else if (action?.kind === "duplicate") {
                event.preventDefault();
                onDuplicate();
              } else if (action?.kind === "sync") onToggleSync();
              else if (action?.kind === "delete") onTrash();
            }}
            className="flex h-7 min-w-0 flex-1 items-center text-left outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-9"
          >
            {/* `w-full`: only a bounded width ends a long name in an ellipsis before the row's buttons. */}
            <span className="w-full truncate text-sm text-[var(--toolbar-icon)]">{row.name}</span>
          </button>
          </Tooltip>
  );
}

/** One machine row (`specs/0171` UX 2.1): a 28 px header with the chevron, the kind glyph, the
 * name, the page-use dot and the row's buttons; the open row shows line 2 and the body. */
function MachineRowView({
  row,
  family,
  maintenance,
  process,
  icon,
  open,
  onToggle,
  arm,
  onDuplicate,
  workbenches,
  onReturnFocus,
  follow,
  library,
}: {
  row: MachineRow;
  /** The section's family key. */
  family: string;
  /** Its maker's machines keep maintenance tasks on their connector. */
  maintenance: boolean;
  /** The process a page of this machine is added with. */
  process: string;
  /** The kind glyph's icon name, from the family's list entry. */
  icon: string | undefined;
  open: boolean;
  onToggle: (open: boolean) => void;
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
  // Add machine and Duplicate open the new row's Name field (UX unify 4.2, Proposal).
  const [renaming, setRenaming] = useState(() => nameRequested(row.id));
  useEffect(() => {
    takeNameRequest(row.id);
  }, [row.id]);
  const nameRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (takeRowRequest(row.id)) nameRef.current?.focus();
  }, [row.id]);
  const bodyId = `machine-body-${row.id}`;
  // A maker's laser reads its connector's tasks while the tab shows it; the pill shows closed or open.
  const maintained = maintenance && !row.builtin && row.connection !== null;
  const address = maintained ? (row.connection?.connector_address.trim() ?? "") : "";
  const { view: service } = useServiceView(row.id, address, address !== "");
  const dueCount = maintained ? dueOf(dueTasksOf(service)) : 0;
  const dueName = dueCount > 0 ? `, ${dueSentence(dueCount)}` : "";
  return (
    <li {...{ [ARM_ZONE]: armKey }} className={`flex flex-col rounded-[5px] ${armed ? "bg-[var(--destructive-soft)]" : ""}`}>
      <div className="flex min-h-7 items-center gap-1 px-1 pointer-coarse:min-h-9">
        <button
          type="button"
          aria-expanded={open}
          aria-controls={bodyId}
          aria-label={`${row.name}, ${row.line2}${dueName}`}
          className="flex h-7 w-6 shrink-0 items-center justify-center rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-9"
          onClick={() => onToggle(!open)}
        >
          {open ? <ChevronDown {...SMALL_GLYPH} aria-hidden /> : <ChevronRight {...SMALL_GLYPH} aria-hidden />}
        </button>
        {icon ? createElement(glyphOf(icon), { ...SMALL_GLYPH, className: "shrink-0 text-[var(--panel-muted-fg)]", "aria-hidden": true }) : null}
        {renaming ? (
          // The rename field takes the row's whole width; the row's buttons wait for it (UX
          // review 2026-12 P2 12).
          <EntryField
            label="Name"
            shown={row.name}
            mixed={false}
            width={180}
            align="left"
            autoFocus
            onSubmit={(text) => (workbenches.machines.rename(row.id, text) ? "committed" : "unchanged")}
            messages={{}}
            onReturnFocus={() => setRenaming(false)}
            onClose={() => setRenaming(false)}
            commitOnBlur
          />
        ) : (
          <RowName
            row={row}
            due={dueName}
            nameRef={nameRef}
            onToggle={onToggle}
            onRename={() => setRenaming(true)}
            onDuplicate={onDuplicate}
            onToggleSync={toggleSync}
            onTrash={pressTrash}
          />
        )}
        {dueCount > 0 ? <DuePill text={pillText(dueCount)} /> : null}
        {renaming ? null : (
        <RowButtons
          row={row}
          library={library}
          armed={armed}
          armKey={armKey}
          syncOn={syncOn}
          onDuplicate={onDuplicate}
          onToggleSync={toggleSync}
          onTrash={pressTrash}
        />
        )}
      </div>
      {open ? (
        <div id={bodyId} className="flex flex-col">
          <div className="truncate px-2 text-xs text-[var(--panel-muted-fg)]">{row.line2}</div>
          <MachineBody
            row={row}
            family={family}
            maintenance={maintenance}
            workbenches={workbenches}
            onReturnFocus={onReturnFocus}
            follow={follow}
            arm={arm}
            onAddPage={() => {
              if (workbenches.addPage(process, row.id)) onReturnFocus();
            }}
          />
        </div>
      ) : null}
    </li>
  );
}

/** The top row's Add machine: one pick holding the machine database's machines, the built-ins and a
 * Blank machine of each kind (`specs/0171` criterion 1, `specs/cac8` slice 3, UX 10.1). A pick adds
 * a machine and changes no page (Frage s0vx A). */
function AddMachine({ workbenches, onAdded }: { workbenches: WorkbenchesApi; onAdded: (id: string) => void }) {
  const database = workbenches.machines.database;
  const load = () => {
    const families = database?.families() ?? [];
    const listings = new Map(families.map((f) => [f.family, database.listing(f.family)]));
    const groups = workbenches.machines.predefined().map((g) => {
      const icon = workbenches.list?.kinds.find((k) => k.id === g.process)?.icon;
      return {
        family: g.family,
        word: g.word,
        icon: icon ? glyphOf(icon) : undefined,
        database: listings.get(g.family)?.rows ?? [],
        builtIn: g.rows.map((r) => ({
          id: r.id,
          name: r.name === "Blank machine" ? `Blank ${g.word.toLowerCase()} machine` : r.name,
          line2: r.detail,
        })),
      };
    });
    return { groups, release: [...listings.values()][0]?.release ?? { tag: "", commit: "" } };
  };
  return (
    <MachinePickTrigger
      load={load}
      choiceLine={(entry, variants, family) => database?.choice(family, entry, variants) ?? "{}"}
      onPick={(entry, variants, family, source) => {
        const id = source === "builtin" ? workbenches.machines.add(entry) : (database?.add(family, entry, variants) ?? "");
        if (id === "") return false;
        onAdded(id);
      }}
    />
  );
}

/** The rows of the Material pick (`specs/hhhm-cnc-materials` criterion 4): Default, the CNC materials
 * with their id, the tool-row names; `id` is the row's key, `pick` the name a pick sends. */
function cncMaterialRows(picker: MachinePicker): { id: string; name: string; detail: string; pick: string; materialId: string }[] {
  const materials = picker.cncMaterials?.options ?? [];
  const rows = materials.map((o) => ({ id: o.key, name: o.name, detail: "", pick: o.name, materialId: o.materialId }));
  return [{ id: "Default", name: "Default", detail: "", pick: "Default", materialId: "" }, ...rows];
}

/**
 * The Machines tab (ADR 0098 decision 4, `specs/0171` criteria 1 to 8): one flat list of every
 * machine, the active page's family first, each row collapsible, Add machine with the predefined
 * machines on top, Collapse all or Expand all beside it, and the inline offer to update the pages.
 */
export function MachinesTab({
  workbenches,
  onReturnFocus,
  library,
  connectors,
  enrol,
  otherTab = "",
}: {
  workbenches: WorkbenchesApi;
  onReturnFocus: () => void;
  /** The library sync's toggles (`specs/0116-library-sync`). */
  library?: LibrarySyncApi;
  /** The device group's enrolled connectors and Enrol (`specs/yccg-cloud` D3.3). */
  connectors?: ConnectorsApi;
  enrol?: EnrolApi;
  /** The other-tab sentence while this tab is not the browser's device, else "". */
  otherTab?: string;
}) {
  const view = workbenches.machines.view;
  // The "…" request opens its row (UX 2.1); read once, its row uses it up.
  const [requested] = useState(requestedRow);
  const [open, setOpen] = useState(() => {
    const kept = readOpenRows();
    return requested === null ? kept : withRow(kept, requested, true);
  });
  const arm = useDeleteArm();
  const safety = useSafetyNotices();
  const rows = (view?.sections ?? []).flatMap((section) => section.rows.map((row) => ({ row, section })));
  const ids = rows.map(({ row }) => row.id);
  const keep = (next: Set<string>) => {
    setOpen(next);
    writeOpenRows(next, [...ids, ...safety.notices.map((n) => safetyRowKey(n.family)), ...historyKeysOf(next, ids)]);
  };
  const opened = (id: string) => {
    if (id === "") return;
    requestName(id);
    keep(withRow(open, id, true));
  };
  // "Add to my machines" (`specs/0177` ux-notes 2.6): the new row opens with the focus on its name.
  const mine = useRef<string | null>(null);
  const addMine = (machine: ListedMachine, address: string, room: string) => {
    const id = workbenches.machines.addConnectorMachine(machine, address);
    if (id === "") return;
    if (room !== "") bindProfile(id, room);
    mine.current = machine.id;
    requestRow(id);
    keep(withRow(open, id, true));
  };
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    setMachineWriteFailureHandler(() => setFailed(true));
    return () => setMachineWriteFailureHandler(null);
  }, []);
  useEffect(() => {
    if (!failed) return;
    // Not saved: its button is back and takes the focus.
    if (mine.current !== null) document.querySelector<HTMLElement>(`[data-add-mine="${mine.current}"]`)?.focus();
    mine.current = null;
    const timer = window.setTimeout(() => setFailed(false), NOTICE_MS);
    return () => window.clearTimeout(timer);
  }, [failed]);
  if (!view) return null;
  const all = collapseAll(ids, open);
  const AllIcon = all.label === "Collapse all" ? ChevronsUp : ChevronsDown;
  return (
    <EnrolContext.Provider value={enrol ?? null}>
    <div className="flex flex-col gap-1">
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
      {view.sections.flatMap((section) => section.notices).map((notice) => (
        <p key={notice} role="status" className="rounded-[8px] p-2 text-xs text-[var(--toolbar-icon)]" style={{ background: "var(--toolbar-bg)" }}>
          {notice}
        </p>
      ))}
      <div className="flex items-start gap-1">
        <div className="min-w-0 flex-1">
          <AddMachine workbenches={workbenches} onAdded={opened} />
        </div>
        {rows.length > 1 ? (
          <Tooltip content={all.label} side="bottom">
            <button
              type="button"
              aria-label={all.label}
              className={ICON}
              onClick={() => {
                arm.disarm();
                keep(all.next);
              }}
            >
              <AllIcon {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        ) : null}
      </div>
      {rows.length === 0 ? <p className="mt-6 text-sm text-[var(--panel-muted-fg)]">No machines.</p> : null}
      <HistoryFolds.Provider value={{ open, toggle: (key, next) => keep(withRow(open, key, next)) }}>
        <ul role="list" className="flex flex-col gap-1">
          {rows.map(({ row, section }) => (
            <MachineRowView
              key={row.id}
              row={row}
              family={section.family}
              maintenance={section.maintenance}
              process={section.process}
              icon={workbenches.list?.kinds.find((k) => k.id === section.process)?.icon}
              open={open.has(row.id)}
              onToggle={(next) => keep(withRow(open, row.id, next))}
              arm={arm}
              onDuplicate={() => opened(workbenches.machines.duplicate(row.id))}
              workbenches={workbenches}
              onReturnFocus={onReturnFocus}
              follow={view.follow && view.follow.id === row.id ? view.follow : null}
              library={library}
            />
          ))}
        </ul>
      </HistoryFolds.Provider>
      <SafetyNoticesView
        notices={safety.notices}
        shows={safety.shows}
        open={open}
        wordOf={(family) =>
          view.sections.find((s) => s.family === family)?.word ??
          safety.notices.find((n) => n.family === family)?.heading.replace(/ safety$/, "") ??
          family
        }
        iconOf={(family) => {
          // A family without a machine has no section: the process follows from the family.
          const process = view.sections.find((s) => s.family === family)?.process ?? `curvyo.${family === "plotter" ? "cutter" : family}`;
          return workbenches.list?.kinds.find((k) => k.id === process)?.icon;
        }}
        onToggle={(family, next) => keep(withRow(open, safetyRowKey(family), next))}
        onSwitch={(notice, on) => (on ? safety.show(notice.family) : safety.hide(notice))}
        onReturnFocus={onReturnFocus}
      />
      {connectors && enrol ? (
      <ConnectorsSection
        profiles={profileFacts(view, connectors.rows)}
        connectors={connectors}
        enrol={enrol}
        otherTab={otherTab}
        acts={{
          arm,
          families: workbenches.machines.predefined().map((g) => g.family),
          addMine,
        }}
        pathOf={(room) => {
          const bound = connectors.rows.find((r) => r.room === room)?.profiles ?? [];
          return bound.some((p) => profilePath(p) === "lan") ? "lan" : "cloud";
        }}
      />
      ) : null}
      <div role="status" aria-atomic="true" className="sr-only">
        {arm.status}
      </div>
    </div>
    </EnrolContext.Provider>
  );
}
