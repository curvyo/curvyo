import {
  LibraryBig,
  CaseSensitive,
  Variable,
  Shapes,
  Droplet,
  File,
  FolderOpen,
  Grid3x3,
  History,
  Info,
  Layers,
  ListTree,
  Magnet,
  SwatchBook,
  Check,
  PanelRightClose,
  PanelRightOpen,
  Users, Drill, Factory, Shirt } from "lucide-react";
import { type ComponentType, useEffect, useRef, useState } from "react";

import { TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Tooltip } from "@/components/ui/tooltip";
import { FixtureGlyph } from "@/components/workbench/FixtureGlyphs";
import type { PanelTabView } from "@/hooks/useDocumentPanel";
import { isMac } from "@/lib/historyText";
import { panelHandlesEscape } from "@/lib/panelEscape";
import { badgeText, dueSentence, tabName } from "@/lib/serviceState";
import { membership_word } from "@/wasm-bindings/curvyo_editor_wasm.js";

export type Glyph = ComponentType<{
  size: number;
  strokeWidth: number;
  absoluteStrokeWidth: boolean;
  "aria-hidden": boolean;
}>;

/** The Fixtures tab's glyph: the custom Holder symbol, wrapped to the strip's glyph props. */
const HolderGlyph: Glyph = () => <FixtureGlyph kind="holder" />;

/** The glyph of each tab (Lucide, 16 px, 1.5 px absolute stroke). */
const GLYPHS: Record<string, Glyph> = {
  file: FolderOpen,
  document: File,
  style: Droplet,
  layers: Layers,
  operations: ListTree,
  materials: SwatchBook,
  fixtures: HolderGlyph,
  tools: Drill,
  fabrics: Shirt,
  machines: Factory,
  history: History,
  fonts: CaseSensitive,
  library: LibraryBig,
  snapping: Magnet,
  grid: Grid3x3,
  sketches: Shapes,
  parameters: Variable,
  "trace-info": Info,
  "centre-info": Info,
  share: Users,
};

/** The tooltips come from the session with the Ctrl key; macOS says Cmd (criterion 4). */
const MAC = isMac(navigator.platform);
const tooltipText = (text: string, desktop: boolean) =>
  // The browser build has no key for the Fonts tab: Chrome reserves Ctrl+Shift+T (`0074`).
  !desktop && text.startsWith("Fonts (")
    ? "Fonts"
    : MAC
      ? text.replace("Shift+Ctrl+", "Shift+Cmd+")
      : text;

interface PanelStripProps {
  /** The glyph of a manufacturing workbench's tab, the one its manifest names (`specs/0093`). */
  workbenchGlyph?: Glyph;
  tabs: readonly PanelTabView[];
  /** The active tab's name: the one the body shows, or would show. */
  active: string;
  /** Whether the body is shown. Hidden, no tab is shown pressed. */
  open: boolean;
  /** The id of the body, for `aria-controls` of the collapse control. */
  bodyId: string;
  /** The desktop build (the Fonts tab's key exists only there, `specs/0074-text-objects`). */
  desktop?: boolean;
  /** The project has unsaved changes: the File tab carries a dot, also while the body is hidden. */
  fileDirty: boolean;
  /** Copies a crash left wait in the File tab: its name says so, with no mark on the button
   * (`specs/0136-autosave-and-restore` `ux-notes.md` section 8). */
  fileRecovery?: boolean;
  /** An unread membership notice: the Share tab carries a dot (`specs/0097` ux-notes 2.1). */
  shareMark?: boolean;
  /** The due maintenance tasks over all machines: the Machines tab carries a red count badge
   * (`specs/zxzg-machine-maintenance` UX notes 1). */
  machinesDue?: number;
  snappingEnabled: boolean;
  onToggleSnapping: () => boolean;
  /** Whether the active page's grid is shown (`specs/0090-grid` criterion 2). */
  gridShown?: boolean;
  /** Shift+click on the Grid entry. Returns the new state. */
  onToggleGrid?: () => boolean;
  /** The collapse control was pressed. */
  onToggle: (event: React.MouseEvent<HTMLButtonElement>) => void;
  /** A tab was pressed or chosen from the keyboard: the body is shown with it. */
  onActivate: (name: string) => void;
  /** After a mouse press the keyboard goes back to the canvas; a key press
   * keeps the focus on the strip so the arrows keep working. */
  onReturnFocus: () => void;
}

const BUTTON_CLASS =
  "relative flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] pointer-coarse:size-9 " +
  // The ring is drawn inside the 28 px box: the strip scrolls and the margin is 2 px, so a ring
  // outside it would be cut. Two tones, because the pressed ground has the colour of the accent.
  "focus-visible:shadow-[inset_0_0_0_2px_var(--editor-accent),inset_0_0_0_4px_var(--toolbar-bg)]";

const TAB_CLASS = `${BUTTON_CLASS} group aria-selected:!bg-[var(--toolbar-icon-active-bg)] aria-selected:!text-[var(--toolbar-icon-active-fg)] disabled:cursor-default disabled:opacity-40 disabled:hover:bg-transparent`;

/**
 * The strip: a column of icon buttons on the panel's inner edge, next to the canvas
 * (`specs/0051-sidebar-and-no-menu/` criteria 1 to 9, 11). From the top: the collapse control, a
 * divider and the vertical tablist. Which tabs exist, their names, tooltips and which is dimmed
 * come from the session. The tooltip trigger shares the tab's element and replaces its
 * `data-state`, so the pressed look is keyed on `aria-selected`. A dimmed tab is a disabled button
 * (no pointer events, so its tooltip sits on a wrapper), skipped by the arrows and never a Tab stop.
 * While the body is hidden `aria-selected` is false on every tab (the pressed ground says that the
 * content is open) but the active tab stays the Tab stop.
 */
export function PanelStrip({
  tabs,
  active,
  open,
  bodyId,
  fileDirty,
  fileRecovery = false,
  shareMark = false,
  machinesDue = 0,
  snappingEnabled,
  onToggleSnapping,
  gridShown = false,
  onToggleGrid = () => false,
  desktop = false,
  onToggle,
  onActivate,
  onReturnFocus,
  workbenchGlyph,
}: PanelStripProps) {
  // The tablist is one Tab stop and it is the active tab. Radix keeps the tab that had focus last
  // as the stop, so when the active tab changes while focus is elsewhere (a shortcut, a selection)
  // the list is rebuilt: a fresh group forwards the Tab stop to the active tab.
  const focusInside = useRef(false);
  const [generation, setGeneration] = useState(0);
  useEffect(() => {
    if (!focusInside.current) {
      setGeneration((n) => n + 1);
    }
  }, [active]);
  const Collapse = open ? PanelRightClose : PanelRightOpen;
  const [status, setStatus] = useState("");
  // The two entries a Shift gesture toggles instead of opening: Snapping and Grid.
  const toggles: Record<string, { on: boolean; toggle: () => void; description: string; tooltip: string; name?: string }> = {
    snapping: {
      on: snappingEnabled,
      toggle: () => {
        onToggleSnapping();
      },
      description: snappingEnabled ? "On" : "Off",
      tooltip: `Snapping — ${snappingEnabled ? "on" : "off"}. Shift-click or Shift+Enter/Space to toggle.`,
    },
    grid: {
      on: gridShown,
      toggle: () => {
        setStatus(onToggleGrid() ? "Grid shown" : "Grid hidden");
      },
      description: gridShown ? "Shown" : "Hidden",
      tooltip: `Grid & Rulers — ${gridShown ? "on" : "off"}`,
      name: "Grid and rulers",
    },
  };
  return (
    <div
      onKeyDown={(event) => {
        // Escape from any strip control returns focus to the canvas and never clears the selection.
        if (panelHandlesEscape(event)) {
          event.preventDefault();
          onReturnFocus();
        }
      }}
      className="properties-panel box-border flex h-full w-8 shrink-0 flex-col items-start border-l border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--panel-bg)] pt-[10px] pl-px pointer-coarse:w-10"
    >
      <Tooltip side="left" content={open ? "Hide panel" : "Show panel"}>
        <button
          type="button"
          aria-label={open ? "Hide panel" : "Show panel"}
          aria-expanded={open}
          aria-controls={bodyId}
          onClick={onToggle}
          className={BUTTON_CLASS}
        >
          <Collapse size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
        </button>
      </Tooltip>
      <div
        aria-hidden
        className="my-1 ml-1.5 h-px w-4 shrink-0 pointer-coarse:ml-2.5"
        style={{ background: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)" }}
      />
      <TabsList
        key={generation}
        aria-label="Panel"
        loop={false}
        onFocus={() => {
          focusInside.current = true;
        }}
        onBlur={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget as Node | null)) {
            focusInside.current = false;
          }
        }}
        // Radix makes the strip itself a Tab stop until a tab was focused once; it hands the focus
        // on at once, and shows the one ring if it ever keeps it (0164 F30).
        className="flex min-h-0 w-full flex-1 flex-col items-start gap-1 overflow-y-auto overflow-x-hidden rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      >
        {tabs.map((tab) => {
          const Glyph = tab.name === "workbench" && workbenchGlyph ? workbenchGlyph : GLYPHS[tab.name];
          const dot = tab.name === "file" && fileDirty;
          const mark = tab.name === "share" && shareMark;
          const due = tab.name === "machines" ? machinesDue : 0;
          const toggle = toggles[tab.name];
          const trigger = (
            <TabsTrigger
              value={tab.name}
              aria-label={tab.name === "file" && (dot || fileRecovery) ? `${tab.label}${dot ? ", unsaved changes" : ""}${fileRecovery ? ", unsaved work from a crash" : ""}` : mark ? membership_word("tab-new-notice") : due > 0 ? tabName(tab.label, due) : (toggle?.name ?? tab.label)}
              aria-selected={open && tab.name === active}
              disabled={!tab.enabled}
              aria-disabled={tab.enabled ? undefined : true}
              aria-description={toggle?.description}
              onMouseDown={(event) => {
                if (toggle && event.shiftKey) event.preventDefault();
              }}
              onKeyDown={(event) => {
                if (toggle && event.shiftKey && (event.key === "Enter" || event.key === " ")) {
                  event.preventDefault();
                  event.stopPropagation();
                  if (!event.repeat) toggle.toggle();
                }
              }}
              onClick={(event) => {
                if (toggle && event.shiftKey) {
                  event.preventDefault();
                  toggle.toggle();
                  if (event.detail > 0) onReturnFocus();
                  return;
                }
                onActivate(tab.name);
                // `detail` is 0 for keyboard activation, 1 or more for a click.
                if (event.detail > 0) {
                  onReturnFocus();
                }
              }}
              className={`${TAB_CLASS} ${toggle?.on ? "bg-[var(--editor-accent-hover)] !text-[var(--editor-accent)] aria-selected:!text-[var(--toolbar-icon-active-fg)]" : ""}`}
            >
              {Glyph && <Glyph size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />}
              {toggle?.on && <Check size={8} aria-hidden className="absolute right-px top-px bg-[var(--panel-bg)] group-aria-selected:bg-[var(--toolbar-icon-active-bg)]"/>}
              {dot ? (
                // A shape badge in the glyph's colour, inside the 28 px box so the strip's scroll
                // area never clips it; the casing has the ground's colour (the pressed ground
                // while File is pressed).
                <span
                  aria-hidden
                  data-dirty-dot
                  className="absolute top-[2px] right-[2px] size-1.5 rounded-full bg-current shadow-[0_0_0_1.5px_var(--panel-bg)] group-aria-selected:shadow-[0_0_0_1.5px_var(--toolbar-icon-active-bg)]"
                />
              ) : null}
              {due > 0 ? (
                // The count is the shape and the text; red is only the colour (criterion 8).
                <span
                  aria-hidden
                  data-due-badge
                  className="absolute top-[1px] right-[1px] flex h-3 min-w-3 items-center justify-center rounded-full bg-[var(--destructive)] px-[3px] text-[9px] leading-none font-semibold tabular-nums text-white shadow-[0_0_0_1.5px_var(--panel-bg)] group-aria-selected:shadow-[0_0_0_1.5px_var(--toolbar-icon-active-bg)]"
                >
                  {badgeText(due)}
                </span>
              ) : null}
              {mark ? (
                // The 8 px accent dot with a 2 px ring in the strip's ground (ux-notes 2.1).
                <span
                  aria-hidden
                  data-share-mark
                  className="absolute top-[1px] right-[1px] size-2 rounded-full bg-[var(--editor-accent)] shadow-[0_0_0_2px_var(--panel-bg)] group-aria-selected:shadow-[0_0_0_2px_var(--toolbar-icon-active-bg)]"
                />
              ) : null}
            </TabsTrigger>
          );
          return (
            <Tooltip
              key={tab.name}
              side="left"
              content={
                toggle ? (
                  toggle.tooltip
                ) : due > 0 ? (
                  <>
                    {tooltipText(tab.tooltip, desktop)}
                    <br />
                    {dueSentence(due)}
                  </>
                ) : (
                  tooltipText(tab.tooltip, desktop)
                )
              }
            >
              {tab.enabled ? trigger : <span className="inline-flex">{trigger}</span>}
            </Tooltip>
          );
        })}
      </TabsList>
      <span role="status" className="sr-only">{status}</span>
    </div>
  );
}
