import type { FixtureKind } from "@/lib/fixturesView";
import { FixtureGlyph } from "@/components/workbench/FixtureGlyphs";
import { ClipGlyph } from "@/components/GroupGlyphs";
import {
  Barcode,
  CircleDashed,
  Box,
  Cuboid,
  Crosshair,
  ChevronDown,
  ChevronRight,
  Circle,
  Cog,
  QrCode,
  Eye,
  EyeOff,
  Frame,
  Grid3x3,
  Group,
  Hexagon,
  Image,
  Layers,
  Link2,
  ListChecks,
  Locate,
  Lock,
  LockOpen,
  PackageOpen,
  Ruler,
  Spline,
  Square,
  SquareRoundCorner,
  Star,
  Type,
  Zap,
} from "lucide-react";
import { GLYPH, SMALL_GLYPH } from "@/components/ui/looks";
import type { ComponentType } from "react";
import { useEffect, useRef } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { type LayerRowData, indentPx } from "@/lib/layerRows";
import { tracedTooltip } from "@/lib/traceText";
import { RenameField } from "@/components/ui/rename-field";

type Glyph = ComponentType<{ size: number; strokeWidth: number; "aria-hidden": boolean }>;

/** The compound path glyph: a plate with a hole (the rail's Split art, row "Command glyphs"). */
function CompoundGlyph() {
  return (
    <svg width={16} height={16} viewBox="0 0 16 16" aria-hidden fill="none">
      <path
        d="M2.5 2.5h11v11h-11z M6 6h4v4H6z"
        stroke="currentColor"
        strokeWidth={1.5}
        fillRule="evenodd"
      />
    </svg>
  );
}

/** The kind glyph of each row kind (UX notes, "Kind glyphs"): shapes, never colour. */
const KIND_GLYPHS: Record<string, Glyph> = {
  layer: Layers,
  group: Group,
  path: Spline,
  rectangle: Square,
  ellipse: Circle,
  polygon: Hexagon,
  star: Star,
  // A linked clone (`specs/0049-linked-clone`, UX notes "The Layers list").
  clone: Link2,
  // A text object (`specs/0074-text-objects` criterion 27).
  text: Type,
  // An image object (`specs/0058-bitmap-import` criterion 14).
  image: Image,
  // A dimension (`specs/0070-measure-and-dimension` UX notes §9).
  dimension: Ruler,
  // Registration marks and a mark (`specs/0121-print-and-cut` UX notes §3.2).
  "registration-marks": Crosshair,
  "registration-mark": Crosshair,
  // A laser page's tree (`specs/0106` UX notes §5): its placed pages and the Fixtures row.
  "placed-page": Frame,
  fixtures: Grid3x3,
  // A fixture under the Fixtures row (`specs/0102` criterion 12).
  fixture: Grid3x3,
};

/** The glyph of a generated object by its generator's lower-case label (`specs/0141` UX notes
 * §3); an unavailable generator keeps the compound glyph. */
const GENERATOR_GLYPHS: Record<string, Glyph> = {
  gear: Cog,
  box: Box,
  "rounded box": SquareRoundCorner,
  "hinge box": PackageOpen,
  "path box": Spline,
  "qr code": QrCode,
  "data matrix": Grid3x3,
  // Every 1D symbology (`specs/0144` UX notes §11.12).
  "code 128": Barcode,
  "code 39": Barcode,
  "ean-13": Barcode,
  "ean-8": Barcode,
  "upc-a": Barcode,
};

/** The kind word of a fixture row as a glyph kind; anything unlisted is the unknown glyph. */
function fixtureKindOf(word: string): FixtureKind {
  const kind = word.toLowerCase();
  return kind === "grid" || kind === "holder" || kind === "clamp" || kind === "stop" || kind === "screw" || kind === "pin"
    ? kind
    : "unknown";
}

/** The four cells of a row, in order (criterion 38, customer feedback 2026-10-14). */
export type RowCell = "name" | "action" | "eye" | "lock";

export interface LayerRowProps {
  row: LayerRowData;
  /** The row's top inside the list, px. */
  top: number;
  height: number;
  /** The row holds the list's one Tab stop. */
  tabbable: boolean;
  /** The cell the roving focus is in, when the row has it. */
  cell: RowCell;
  /** The name is a text field. */
  renaming: boolean;
  /** The drop mark a drag shows on this row. */
  drop: "above" | "below" | "into" | null;
  /** A row drag runs: no tooltip opens (UX review item 12). */
  dragging: boolean;
  onPress: (event: React.MouseEvent | React.KeyboardEvent) => void;
  onFlag: (flag: "visible" | "locked") => void;
  onExpand: (expanded: boolean) => void;
  onAction: () => void;
  onRename: (name: string | null) => void;
  onStartRename: () => void;
  onDragStart: (event: React.PointerEvent) => void;
  onHover: (hovered: boolean) => void;
  onFocusCell: (cell: RowCell) => void;
  /** The laser tree's root row stays at the top of the list while it scrolls (`specs/0106`). */
  pinned?: boolean;
}

const ICON_BUTTON =
  "flex size-6 shrink-0 items-center justify-center rounded-[5px] outline-none hover:text-[var(--toolbar-icon)] focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-10 pointer-coarse:w-9";

/** The eye or the lock: its own state as a shape, an inherited one muted in a dotted ring. */
function FlagButton({
  kind,
  on,
  inherited,
  label,
  focused,
  onPress,
  onFocus,
  note,
}: {
  kind: "visible" | "locked";
  /** Its own flag shows the strong state: hidden or locked. */
  on: boolean;
  /** An ancestor gives the state: "Hidden by layer Cut". */
  inherited: string;
  label: string;
  focused: boolean;
  onPress: () => void;
  onFocus: () => void;
  /** A muted second tooltip line ("The clip still applies.", `specs/0067` UX notes 2.7). */
  note?: string;
}) {
  const ref = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    // Only while the focus is already in the list (see the row's own effect).
    if (focused && ref.current?.closest("[role=row]")?.parentElement?.contains(document.activeElement)) {
      ref.current?.focus();
    }
  }, [focused]);
  const strong = kind === "visible" ? EyeOff : Lock;
  const calm = kind === "visible" ? Eye : LockOpen;
  const Shown = on || inherited !== "" ? strong : calm;
  const color = on
    ? "text-[var(--toolbar-icon)]"
    : inherited !== ""
      ? "text-[var(--panel-muted-fg)]"
      : "text-[var(--lane-line)]";
  return (
    <Tooltip
      side="left"
      content={
        note ? (
          <span className="flex flex-col">
            <span>{inherited !== "" && !on ? `${label} (${inherited})` : label}</span>
            <span className="text-[var(--panel-muted-fg)]">{note}</span>
          </span>
        ) : inherited !== "" && !on ? (
          `${label} (${inherited})`
        ) : (
          label
        )
      }
    >
      <button
        ref={ref}
        type="button"
        tabIndex={-1}
        aria-label={label}
        aria-description={inherited !== "" ? inherited : undefined}
        // A press on the eye or the lock keeps the focus where it was (criterion 40).
        onMouseDown={(event) => event.preventDefault()}
        onPointerDown={(event) => event.stopPropagation()}
        onClick={(event) => {
          event.stopPropagation();
          onPress();
        }}
        onFocus={onFocus}
        className={`${ICON_BUTTON} ${color}`}
      >
        <span
          className={
            inherited !== "" && !on
              ? "flex size-5 items-center justify-center rounded-full border border-dotted border-current"
              : "flex"
          }
        >
          <Shown size={16} strokeWidth={1.5} aria-hidden />
        </span>
      </button>
    </Tooltip>
  );
}

/**
 * One row of the Layers list (`specs/0050-layers-and-objects-panel` criteria 6 to 8, 22, 38 and
 * 41, UX notes "Rows"): the indent, the chevron, the kind glyph, the name, then the opacity
 * readout, the row action, the eye and the lock (customer feedback 2026-10-14). Every word is the session's;
 * a name is text, never markup (criterion 17).
 */
export function LayerRow({
  row,
  top,
  height,
  tabbable,
  cell,
  renaming,
  drop,
  dragging,
  onPress,
  onFlag,
  onExpand,
  onAction,
  onRename,
  onStartRename,
  onDragStart,
  onHover,
  onFocusCell,
  pinned = false,
}: LayerRowProps) {
  const rowRef = useRef<HTMLDivElement>(null);
  const actionRef = useRef<HTMLButtonElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  useEffect(() => {
    // Roving focus moves only while the focus is already in the list: a row that mounts (the new
    // group after Create paths) must not take it from the canvas.
    if (!rowRef.current?.parentElement?.contains(document.activeElement)) {
      return;
    }
    if (tabbable && cell === "name" && !renaming) {
      rowRef.current?.focus();
    }
    if (tabbable && cell === "action") {
      actionRef.current?.focus();
    }
  }, [tabbable, cell, renaming]);
  useEffect(() => {
    if (renaming) {
      inputRef.current?.focus();
      inputRef.current?.select();
    }
  }, [renaming]);
  const Kind = row.stock ? Cuboid : row.generator ? GENERATOR_GLYPHS[row.generator] : KIND_GLYPHS[row.kind];
  const selected = row.mark === "selected";
  const active = row.mark === "active";
  const entered = row.mark === "entered";
  const hidden = !row.effectiveVisible;
  const tooltip = (
    <span className="flex flex-col">
      <span>{row.name}</span>
      {row.traced ? (
        <span className="text-[var(--panel-muted-fg)]">{tracedTooltip(row.traced[0], row.traced[1])}</span>
      ) : null}
      {row.chainLine ? (
        <span className="text-[var(--panel-muted-fg)]">{row.chainLine}</span>
      ) : null}
      {row.overridesLine ? (
        <span className="text-[var(--panel-muted-fg)]">{row.overridesLine}</span>
      ) : null}
      {row.homeLine ? <span className="text-[var(--panel-muted-fg)]">{row.homeLine}</span> : null}
      {row.cameFromLine ? <span className="text-[var(--panel-muted-fg)]">{row.cameFromLine}</span> : null}
      {row.stateLine !== "" ? (
        <span className="text-[var(--panel-muted-fg)]">{row.stateLine}</span>
      ) : null}
    </span>
  );
  const showAction = row.rowAction !== "";
  // A laser page's tree (`specs/0106` UX notes §5): the root has no glyph cell of its own but the
  // Laser chip; a placed page and a row inside one have no eye and no lock; Fixtures the eye only.
  const root = row.kind === "page-root";
  const plain = root || row.kind === "placed-page" || row.readOnly === true;
  const showEye = !plain;
  const showLock = !plain && row.kind !== "fixtures" && row.kind !== "fixture";
  // A clone row selects its original, a group or layer row its contents (`0049`, `0050`).
  const actionLabel = row.rowAction === "select-original" ? "Select original" : "Select contents";
  const nameClass = `min-w-0 flex-1 truncate ${active || root ? "font-semibold" : ""} ${
    hidden || row.readOnly ? "text-[var(--panel-muted-fg)]" : "text-[var(--toolbar-icon)]"
  }`;
  // "Empty" and "Nothing on this page yet." (`specs/0106` UX notes §5): muted, no glyph, not
  // focusable, no cells.
  if (row.kind === "note") {
    return (
      <div
        role="row"
        aria-level={row.level}
        aria-rowindex={row.index + 1}
        data-row-index={row.index}
        className="absolute right-0 left-0 flex items-center text-sm text-[var(--panel-muted-fg)] select-none"
        style={{ top, height }}
      >
        <span aria-hidden className="shrink-0" style={{ width: indentPx(row.level) + 24 }} />
        <span role="gridcell" className="min-w-0 truncate">
          {row.name}
        </span>
      </div>
    );
  }
  return (
    <div
      ref={rowRef}
      role="row"
      aria-level={row.level}
      aria-posinset={row.posinset}
      aria-setsize={row.setsize}
      aria-rowindex={row.index + 1}
      aria-selected={selected}
      aria-expanded={row.container ? row.expanded : undefined}
      aria-current={active || entered ? "true" : undefined}
      aria-label={row.stock ? `${row.label}, stock` : row.slot ? `${row.label}, in ${row.slot}` : row.label}
      aria-readonly={row.readOnly ? "true" : undefined}
      tabIndex={tabbable && cell === "name" ? 0 : -1}
      data-row-index={row.index}
      onFocus={(event) => {
        if (event.target === event.currentTarget) {
          onFocusCell("name");
        }
      }}
      onMouseEnter={() => onHover(true)}
      onMouseLeave={() => onHover(false)}
      onClick={(event) => onPress(event)}
      className={`group/row absolute right-0 left-0 flex items-center rounded-[5px] pr-1 text-sm outline-none select-none ${pinned ? "z-10 bg-[var(--panel-bg)]" : ""} hover:bg-[var(--row-hover)] focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)] ${
        selected ? "!bg-[var(--value-fill)]" : ""
      } ${entered || drop === "into" ? "ring-[1.5px] ring-inset ring-[var(--editor-accent)]" : ""}`}
      style={{ top, height }}
    >
      {selected || active ? (
        <span aria-hidden className="absolute top-0 bottom-0 left-0 w-[3px] rounded-l-full bg-[var(--editor-accent)]" />
      ) : null}
      {drop === "above" || drop === "below" ? (
        <span
          aria-hidden
          className="pointer-events-none absolute right-0 left-0 h-[2px] bg-[var(--editor-accent)]"
          style={drop === "above" ? { top: -1 } : { bottom: -1 }}
        />
      ) : null}
      <span aria-hidden className="shrink-0" style={{ width: indentPx(row.level) }} />
      <span role="gridcell" className="relative flex min-w-0 flex-1 items-center">
        {row.container ? (
          <button
            type="button"
            tabIndex={-1}
            aria-label={row.expanded ? "Collapse" : "Expand"}
            onMouseDown={(event) => event.preventDefault()}
            onPointerDown={(event) => event.stopPropagation()}
            onClick={(event) => {
              event.stopPropagation();
              onExpand(!row.expanded);
            }}
            className="flex h-7 w-6 shrink-0 items-center justify-center text-[var(--toolbar-icon)] outline-none pointer-coarse:h-10 pointer-coarse:w-9"
          >
            {row.expanded ? (
              <ChevronDown {...GLYPH} aria-hidden />
            ) : (
              <ChevronRight {...GLYPH} aria-hidden />
            )}
          </button>
        ) : (
          <span aria-hidden className="w-6 shrink-0 pointer-coarse:w-9" />
        )}
        <span
          className="flex min-w-0 flex-1 items-center gap-1"
          onPointerDown={renaming ? undefined : onDragStart}
          onDoubleClick={(event) => {
            event.stopPropagation();
            onStartRename();
          }}
          style={{ touchAction: "pan-y" }}
        >
          {root ? null : (
            <span
              className={`flex shrink-0 ${row.readOnly ? "text-[var(--panel-muted-fg)]" : "text-[var(--toolbar-icon)]"}`}
            >
              {row.kind === "fixture" && row.fixture ? (
                <FixtureGlyph kind={fixtureKindOf(row.fixture.kind)} />
              ) : row.clip ? (
                // The clip of a clip group: dashed, in the marking-style colour (`0067` P7).
                <span style={{ color: "var(--guide)" }}>
                  <CircleDashed size={16} strokeWidth={1.5} aria-hidden />
                </span>
              ) : row.kind === "clip-group" ? (
                <ClipGlyph command="set" />
              ) : Kind ? (
                <Kind size={16} strokeWidth={1.5} aria-hidden />
              ) : (
                <CompoundGlyph />
              )}
            </span>
          )}
          {renaming ? (
            <RenameField
              inputRef={inputRef}
              defaultValue={row.name}
              aria-label="Name"
              maxLength={128}
              onClick={(event) => event.stopPropagation()}
              onPointerDown={(event) => event.stopPropagation()}
              onKeyDown={(event) => {
                event.stopPropagation();
                if (event.key === "Enter") {
                  event.preventDefault();
                  onRename(event.currentTarget.value);
                } else if (event.key === "Escape") {
                  event.preventDefault();
                  onRename(null);
                }
              }}
              onBlur={(event) => onRename(event.currentTarget.value)}
              className="flex-1"
            />
          ) : dragging ? (
            <span className={nameClass}>{row.text ?? row.name}</span>
          ) : (
            // Below the row, not left of it over the panel's tab strip (0164 F37); the shared
            // tooltip only, no native title beside it.
            <Tooltip side="bottom" content={tooltip}>
              <span className={nameClass}>{row.text ?? row.name}</span>
            </Tooltip>
          )}
          {row.slot ? <span className="shrink-0 text-xs text-[var(--panel-muted-fg)]">{` · ${row.slot}`}</span> : null}
          {row.stock ? <span className="shrink-0 text-xs text-[var(--panel-muted-fg)]">{" · Stock"}</span> : null}
          {root ? (
            <span className="flex shrink-0 items-center gap-1 text-[11px] text-[var(--panel-muted-fg)]">
              <Zap {...SMALL_GLYPH} aria-hidden />
              Laser
            </span>
          ) : null}
          {row.containsSelection ? (
            <Tooltip side="left" content="Contains the selection">
              <svg width={6} height={6} viewBox="0 0 6 6" aria-hidden className="shrink-0">
                <path d="M3 0 6 3 3 6 0 3z" fill="var(--editor-accent)" />
              </svg>
            </Tooltip>
          ) : null}
        </span>
      </span>
      {row.readout !== null ? (
        <span className="w-7 shrink-0 text-right text-xs tabular-nums text-[var(--panel-muted-fg)]">
          {row.readout}
        </span>
      ) : null}
      {showAction ? (
        // Its own 24 px slot after the opacity readout, before the eye and the lock (customer
        // feedback 2026-10-14); the slot stays when the button is not shown, so nothing reflows.
        <span role="gridcell" className="flex w-6 shrink-0 items-center">
          <Tooltip side="left" content={actionLabel}>
            <button
              ref={actionRef}
              type="button"
              tabIndex={-1}
              aria-label={actionLabel}
              onPointerDown={(event) => event.stopPropagation()}
              onClick={(event) => {
                event.stopPropagation();
                onAction();
              }}
              onFocus={() => onFocusCell("action")}
              className={`${ICON_BUTTON} text-[var(--toolbar-icon)] ${
                selected || active || (tabbable && cell === "action")
                  ? ""
                  : "invisible group-hover/row:visible group-focus-within/row:visible"
              }`}
            >
              {row.rowAction === "select-original" ? (
                <Locate {...GLYPH} aria-hidden />
              ) : (
                <ListChecks {...GLYPH} aria-hidden />
              )}
            </button>
          </Tooltip>
        </span>
      ) : null}
      <span role="gridcell" className={`flex shrink-0 items-center ${showEye ? "" : "w-6 pointer-coarse:w-9"}`}>
        {showEye ? <FlagButton
          kind="visible"
          on={!row.visible}
          inherited={row.hiddenBy}
          label={row.visible ? "Hide" : "Show"}
          note={row.clip ? "The clip still applies." : undefined}
          focused={tabbable && cell === "eye"}
          onPress={() => onFlag("visible")}
          onFocus={() => onFocusCell("eye")}
        /> : null}
      </span>
      <span role="gridcell" className={`flex shrink-0 items-center ${showLock ? "" : "w-6 pointer-coarse:w-9"}`}>
        {showLock ? <FlagButton
          kind="locked"
          on={row.locked}
          inherited={row.lockedBy}
          label={row.locked ? "Unlock" : "Lock"}
          focused={tabbable && cell === "lock"}
          onPress={() => onFlag("locked")}
          onFocus={() => onFocusCell("lock")}
        /> : null}
      </span>
    </div>
  );
}
