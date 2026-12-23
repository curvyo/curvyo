import { Plus, X } from "lucide-react";
import { createElement, type KeyboardEvent, useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";

import { MachinePickTrigger, VariantChoice } from "@/components/workbench/MachinePick";
import { decodeChoice, defaultChoice, type PickListing, type PickRow, variantsText } from "@/lib/machinePick";
import { Tooltip } from "@/components/ui/tooltip";
import type { MachineProfileRow } from "@/hooks/useWorkbenches";
import type { PageKindEntry } from "@/workbenches/registry";
import { glyphOf } from "@/workbenches/iconNames";
import { SEGMENT_ITEM, SEGMENT_STRIP } from "@/components/ui/looks";

/** Where the kind last added on this computer is kept (UX notes §2, per OS user, not the file);
 * the canvas Add page box writes it too, so the group starts on the same kind. */
const KIND_KEY = "curvyo.addPage.kind";
/** The id of the New row, the database machine picked but not yet made. */
const NEW = "new:database";

export function storedKind(): string | null {
  try {
    return window.localStorage.getItem(KIND_KEY);
  } catch {
    return null;
  }
}

export function storeKind(kind: string) {
  try {
    window.localStorage.setItem(KIND_KEY, kind);
  } catch {
    // Unreadable storage: the next group starts with Drawing.
  }
}

/** A Kind symbol button (UX unify 3): 32 x 32 px (36 coarse), the 24 px glyph, no word, in the
 * segment strip of `0164`. */
const SEGMENT = `${SEGMENT_ITEM.replace("h-7", "h-8").replace("pointer-coarse:h-9", "pointer-coarse:size-9")} w-8 shrink-0 px-0`;
/** The inline form box (`docs/ui-elements.md` §0 "Surfaces", §17). */
export const FORM_BOX =
  "flex flex-col gap-1 rounded-[8px] border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--panel-bg)] p-2";

/**
 * The Add page group (`specs/0098-page-kinds` criterion 1, UX notes §2): inline under the page
 * list, no popup. The Kind switch offers the registered kinds; Laser (any output kind) shows the
 * machine list. Add (or Enter) adds and closes, Cancel (or Escape) closes and changes nothing.
 */
export function AddPageGroup({
  kinds,
  profiles: laserProfiles,
  familyProfiles,
  onAdd,
  onAddFromDatabase,
  database,
  onCancel,
}: {
  kinds: PageKindEntry[];
  profiles: MachineProfileRow[];
  /** The machine lists of the other machine families by process (ADR 0097, `specs/0159`
   * criterion 2); an empty list shows no machine list. A kind not named here lists `profiles`. */
  familyProfiles?: Record<string, MachineProfileRow[]>;
  /** Adds a page of `kind` with the machine `profile` (empty for a page without one). */
  onAdd: (kind: string, profile: string) => void;
  /** Adds a page of `kind` with the machine `entry` (and `variants`) of the machine database in one
   * step (`specs/cac8` slice 3); absent: no database pick. */
  onAddFromDatabase?: (kind: string, entry: string, variants: string) => boolean;
  /** The database pick's data for a kind; `null` for a kind the database has no machines for. */
  database?: (kind: string) => { family: string; listing: () => PickListing; choice: (entry: string, variants: string) => string } | null;
  onCancel: () => void;
}) {
  /** The database machine picked for the page to be added: nothing exists until Add (UX 10.5). */
  const [fresh, setFresh] = useState<{ kind: string; family: string; row: PickRow; choice: string[] } | null>(null);
  const remembered = storedKind();
  const [kind, setKind] = useState(
    kinds.some((k) => k.id === remembered) ? (remembered as string) : "drawing",
  );
  const listOf = (id: string) => familyProfiles?.[id] ?? laserProfiles;
  const profiles = listOf(kind);
  const chosenOf = (id: string) => {
    const list = listOf(id);
    return (list.find((p) => p.chosen) ?? list[0])?.id ?? "";
  };
  const [picked, setPicked] = useState<Record<string, string>>({});
  const newHere = fresh?.kind === kind ? fresh : null;
  const stored = picked[kind];
  const profile = newHere ? (stored ?? NEW) : stored && stored !== NEW ? stored : chosenOf(kind);
  const newLine = newHere
    ? decodeChoice(database?.(kind)?.choice(newHere.row.id, variantsText(newHere.choice)) ?? "{}")
    : null;
  const newOk = newLine !== null && "line2" in newLine;
  const newSelected = newHere !== null && profile === NEW;
  const setProfile = (id: string) => setPicked((old) => ({ ...old, [kind]: id }));
  // A new row belongs to the family it was picked for: another kind drops it.
  if (fresh && fresh.kind !== kind) setFresh(null);
  const kindRow = useRef<HTMLDivElement>(null);
  const machineRow = useRef<HTMLDivElement>(null);
  const entry = kinds.find((k) => k.id === kind);
  const output = entry?.workbench === "manufacturing" && profiles.length > 0;

  useEffect(() => {
    kindRow.current?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus();
  }, []);
  useEffect(() => {
    machineRow.current
      ?.querySelector<HTMLElement>('[aria-selected="true"]')
      ?.scrollIntoView({ block: "nearest" });
  }, [profile, output]);

  const add = () => {
    if (newSelected && newHere) {
      // Machine and page in one step; a refused page leaves the group open with the New row selected.
      if (newOk && onAddFromDatabase?.(kind, newHere.row.id, variantsText(newHere.choice))) storeKind(kind);
      return;
    }
    storeKind(kind);
    onAdd(kind, output ? profile : "");
  };
  const rows: { id: string; name: string; line2: string }[] = [
    ...(newHere
      ? [{ id: NEW, name: newHere.row.name, line2: `New · ${newLine && "line2" in newLine ? newLine.line2 : newHere.row.line2}` }]
      : []),
    ...profiles.map((p) => ({ id: p.id, name: p.name, line2: `${p.width} × ${p.height} mm` })),
  ];
  const onKindKey = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    const next = kinds[Math.max(0, Math.min(kinds.length - 1, index + step))];
    setKind(next.id);
    requestAnimationFrame(() =>
      kindRow.current?.querySelector<HTMLElement>(`[data-kind="${CSS.escape(next.id)}"]`)?.focus(),
    );
  };
  const onMachineKey = (event: KeyboardEvent<HTMLDivElement>) => {
    const index = rows.findIndex((p) => p.id === profile);
    const target =
      event.key === "ArrowDown"
        ? index + 1
        : event.key === "ArrowUp"
          ? index - 1
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? rows.length - 1
              : null;
    if (target === null) return;
    event.preventDefault();
    const next = rows[Math.max(0, Math.min(rows.length - 1, target))];
    if (next) setProfile(next.id);
  };

  return (
    <div
      role="group"
      aria-label="Add page"
      className={FORM_BOX}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === "Escape") {
          event.preventDefault();
          onCancel();
        } else if (event.key === "Enter" && !(event.target as HTMLElement).dataset.cancel) {
          event.preventDefault();
          add();
        }
      }}
    >
      <span className="text-xs text-[var(--panel-muted-fg)]" id="add-page-kind">
        Kind
      </span>
      <div
        ref={kindRow}
        role="radiogroup"
        aria-labelledby="add-page-kind"
        className={`flex w-fit ${SEGMENT_STRIP}`}
      >
        {kinds.map((k, index) => (
          <Tooltip key={k.id} content={k.label} side="bottom">
            <button
              type="button"
              role="radio"
              data-kind={k.id}
              aria-label={k.label}
              aria-checked={k.id === kind}
              tabIndex={k.id === kind ? 0 : -1}
              className={SEGMENT}
              onClick={() => setKind(k.id)}
              onKeyDown={(event) => onKindKey(event, index)}
            >
              {createElement(glyphOf(k.icon), {
                size: 24,
                strokeWidth: 1.5,
                absoluteStrokeWidth: true,
                "aria-hidden": true,
              })}
            </button>
          </Tooltip>
        ))}
      </div>
      {output && (
        <>
          <span className="mt-1 text-xs text-[var(--panel-muted-fg)]" id="add-page-machine">
            Machine
          </span>
          <div
            ref={machineRow}
            role="listbox"
            aria-labelledby="add-page-machine"
            tabIndex={0}
            className="max-h-[176px] overflow-y-auto rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)]"
            aria-activedescendant={profile ? `add-page-profile-${profile}` : undefined}
            onKeyDown={onMachineKey}
          >
            {rows.map((p) => (
              <div
                key={p.id}
                id={`add-page-profile-${p.id}`}
                role="option"
                aria-selected={p.id === profile}
                className="flex h-11 cursor-default flex-col justify-center rounded-[5px] px-2 text-sm text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)] aria-selected:bg-[var(--toolbar-icon-active-bg)] aria-selected:text-[var(--toolbar-icon-active-fg)]"
                onClick={() => setProfile(p.id)}
              >
                <span className="truncate">{p.name}</span>
                <span className="text-xs tabular-nums opacity-70">{p.line2}</span>
              </div>
            ))}
          </div>
        </>
      )}
      {output && database?.(kind) && onAddFromDatabase ? (
        <MachinePickTrigger
          headings={false}
          variants="pass"
          load={() => {
            const source = database(kind);
            const listing = source?.listing() ?? { release: { tag: "", commit: "" }, rows: [] };
            return {
              groups: [{ family: source?.family ?? "", word: "", database: listing.rows, builtIn: [] }],
              release: listing.release,
            };
          }}
          choiceLine={(entry, variants) => database(kind)?.choice(entry, variants) ?? "{}"}
          onPick={(_entry, _variants, family, _source, row) => {
            setFresh({ kind, family, row, choice: defaultChoice(row) });
            setPicked((old) => ({ ...old, [kind]: NEW }));
            requestAnimationFrame(() => machineRow.current?.focus());
          }}
        />
      ) : null}
      {newSelected && newHere && newHere.row.axes.length > 0 ? (
        <VariantChoice
          axes={newHere.row.axes}
          choice={newHere.choice}
          onChange={(choice) => setFresh({ ...newHere, choice })}
          line={newLine}
          lineId="add-page-new-line"
          onEnter={add}
        />
      ) : null}
      <div className="mt-1 grid grid-cols-2 gap-2">
        <Button icon={X} data-cancel="true" onClick={onCancel}>
          Cancel
        </Button>
        {newSelected && !newOk ? null : (
          <Button variant="primary" icon={Plus} onClick={add}>
            Add
          </Button>
        )}
      </div>
    </div>
  );
}
