import {
  Blocks,
  Circle as CircleIcon,
  MousePointer2,
  MousePointer as SelectIcon,
  PenTool as PenToolIcon,
  RulerDimensionLine,
  Square,
  Star,
  Type,
  PencilLine,
  QrCode,
} from "lucide-react";
import { RAIL_GLYPH } from "@/components/ui/looks";
import { Tooltip } from "radix-ui";

import { BooleanCommands } from "@/components/BooleanCommands";
import { BooleanNotice } from "@/components/BooleanNotice";
import { GroupCommands } from "@/components/GroupCommands";
import { ImportCard } from "@/components/ImportCard";
import { TestCutGlyph, TestGridGlyph } from "@/components/panel/OperationGlyphs";
import { PathCommands } from "@/components/PathCommands";
import {
  COLUMN_A_TOOLTIP_OFFSET_PX,
  RAIL_CARD_CLASS,
  RAIL_CARD_STYLE,
} from "@/components/railCard";
import type { GroupingCommands } from "@/hooks/useGrouping";
import { MAC } from "@/hooks/useHistory";
import type { RailCommands } from "@/hooks/useRailCommands";
import type { Tool } from "@/hooks/useEditorSession";
import { nodeToolMutedLines, selectToolMutedLines } from "@/lib/nudgeText";
import { TOOLTIP_CLASS } from "@/components/ui/tooltip";

interface ToolRailProps {
  /** The selection is move-only (`specs/0106` criterion 11): the Grouping, Path and Boolean
   * commands are hidden, not dimmed. */
  moveOnly?: boolean;
  tool: Tool;
  /** How many objects are selected; with the Select tool active and one or
   * more selected the plain letters R and S act on the selection, so the
   * Rectangle tool is reached by "Esc, R" (`specs/0010-edit-interaction-polish/`
   * criterion 62). */
  selectionCount: number;
  onSelect: (tool: Tool) => void;
  /** Called after a mouse click on a button, so the tool letters keep working
   * (keyboard activation keeps focus on the rail for Tab navigation). */
  onReturnFocus: () => void;
  /** The Path card (`specs/0035-combine-and-break-apart/`) and the Boolean card below it
   * (`specs/0016-boolean-operations/`) in column B, and the notice both share. */
  commands: RailCommands;
  /** The Grouping card below the tools card in column A (`specs/0023-groups/`). */
  grouping: GroupingCommands;
  /** A document preview pauses editing: the rail is dimmed and inert (`0042` criterion 19). */
  paused?: boolean;
  /** The Import button below the Path tools card (`specs/0058-bitmap-import` criterion 1). */
  onImport: () => void;
  /** The Test grid tool is offered: a laser page (`specs/0112` criterion 1). Off it, the button
   * stays in the card, dimmed. */
  testGridAvailable?: boolean;
  /** The slot holds the Test cut tool: an HPGL plotter page (`specs/0159` criterion 61, UX 21.3). */
  testCutAvailable?: boolean;
  /** At least one generator kind is on (`specs/0141` UX notes §1); with none, the Generators
   * button is not drawn. */
  generatorsAvailable?: boolean;
  /** At least one code kind is on (`specs/nnm2-qr-code-tool` criterion 1); with none, the QR code
   * tool's button is not drawn. */
  qrCodeAvailable?: boolean;
}

/** The muted last tooltip line of the creation tools (`specs/0052-click-to-create-shapes/`
 * criterion 29). */

interface ToolButtonProps {
  tool: Tool;
  active: boolean;
  label: string;
  shortcut?: string;
  /** An optional second tooltip line (the modifiers of the tool). */
  hint?: string;
  /** Optional muted last lines (the keys that act on the tool's selection). */
  keys?: string | string[];
  icon: React.ReactNode;
  onSelect: (tool: Tool) => void;
  onReturnFocus: () => void;
  /** The accessible name, if not "label (shortcut)". */
  name?: string;
}

/**
 * One tool rail button: a real focusable control, tab-reachable, with
 * an `aria-label` and a hover tooltip naming the shortcut
 * (`specification.md`'s UX notes, "Tool rail and tool switching").
 */
function ToolButton({
  tool,
  active,
  label,
  shortcut,
  hint,
  keys,
  icon,
  onSelect,
  onReturnFocus,
  name,
}: ToolButtonProps) {
  return (
    <Tooltip.Root delayDuration={400}>
      <Tooltip.Trigger asChild>
        <button
          type="button"
          aria-label={name ?? (shortcut ? `${label} (${shortcut})` : label)}
          aria-pressed={active}
          onClick={(event) => {
            onSelect(tool);
            // `detail` is 0 for keyboard activation, 1 or more for a mouse click.
            if (event.detail > 0) {
              onReturnFocus();
            }
          }}
          className="flex size-10 items-center justify-center rounded-[5px] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-offset-1 focus-visible:ring-offset-[var(--toolbar-bg)]"
          style={{
            background: active ? "var(--toolbar-icon-active-bg)" : "transparent",
            color: active ? "var(--toolbar-icon-active-fg)" : "var(--toolbar-icon)",
          }}
        >
          {icon}
        </button>
      </Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Content
          side="right"
          sideOffset={COLUMN_A_TOOLTIP_OFFSET_PX}
          className={TOOLTIP_CLASS}
        >
          <div>{shortcut ? `${label} (${shortcut})` : label}</div>
          {hint && <div>{hint}</div>}
          {keys &&
            [keys].flat().map((line) => (
              <div key={line} className="text-muted-foreground">
                {line}
              </div>
            ))}
        </Tooltip.Content>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

/** The Offset tool's glyph: a solid rounded square inside a dashed concentric outline (the result
 * around the source). */
function OffsetGlyph() {
  return (
    <svg width={20} height={20} viewBox="0 0 20 20" fill="none" aria-hidden>
      <rect x={6} y={6} width={8} height={8} rx={1.5} fill="currentColor" />
      <rect
        x={2}
        y={2}
        width={16}
        height={16}
        rx={4}
        stroke="currentColor"
        strokeWidth={1.5}
        strokeDasharray="3 2"
      />
    </svg>
  );
}

/**
 * The tool rail (`docs/design-system.md`, rows "Tool rail architecture", "Toolbox card",
 * "Group toolbox", "Boolean toolbox" and "Path toolbox"): two columns of cards that float over
 * the canvas, inset 12px from the left and top edges (`--rail-inset`), each 48px wide and 8px apart
 * (`--rail-right` is the right edge of the second): column A holds the tools card and, 8px below
 * it, the Grouping card; column B holds the Path card and, 8px below it, the Boolean card. Select
 * is first, a deliberate, one-time exception to "new tools append in ship order" (acceptance
 * criterion 12), then Pen, Node, Rectangle, Ellipse, Polygon-star. The canvas is never resized or
 * repositioned to make room for it. Column A ends with the Path tools card (the Offset tool) and
 * the Import card (`specs/0058-bitmap-import`).
 *
 * The root keeps 4px clear under the columns; it passes no pointer event through to itself, so
 * the canvas around the cards stays usable. Column B, the taller one, is 500px high with the
 * seven-button Boolean card, which fits the 546px viewport of the smallest window.
 */
export function ToolRail({
  tool,
  moveOnly = false,
  selectionCount,
  onSelect,
  onReturnFocus,
  commands,
  grouping,
  paused = false,
  onImport,
  testGridAvailable = false,
  testCutAvailable = false,
  generatorsAvailable = false,
  qrCodeAvailable = false,
}: ToolRailProps) {
  // The one state that changes a letter: the Select tool with a selection.
  const letterActsOnSelection = tool === "select" && selectionCount > 0;
  return (
    <Tooltip.Provider>
      <div
        inert={paused}
        className={`pointer-events-none absolute top-3 right-3 bottom-1 left-3 z-30 flex gap-2 ${paused ? "opacity-40" : ""}`}
      >
        <div className="flex min-h-0 w-12 flex-col gap-2">
          <div className={RAIL_CARD_CLASS} style={RAIL_CARD_STYLE}>
            <ToolButton
              tool="select"
              active={tool === "select"}
              label="Select tool"
              shortcut="S or Esc"
              hint="Drag a box. Shift: add. Ctrl: remove. Alt: invert, lasso, cycle"
              keys={selectToolMutedLines(navigator.platform)}
              icon={<SelectIcon {...RAIL_GLYPH} />}
              onSelect={onSelect}
              onReturnFocus={onReturnFocus}
            />
            <ToolButton
              tool="pen"
              active={tool === "pen"}
              label="Pen tool"
              shortcut="B"
              icon={<PenToolIcon {...RAIL_GLYPH} />}
              onSelect={onSelect}
              onReturnFocus={onReturnFocus}
            />
            <ToolButton
              tool="node"
              active={tool === "node"}
              label="Node tool"
              shortcut="N"
              hint="Drag a node to move it, a segment to bend it. Shift: one axis"
              keys={nodeToolMutedLines(navigator.platform)}
              icon={<MousePointer2 {...RAIL_GLYPH} />}
              onSelect={onSelect}
              onReturnFocus={onReturnFocus}
            />
            <ToolButton
              tool="rectangle"
              active={tool === "rectangle"}
              label="Rectangle tool"
              shortcut={letterActsOnSelection ? "Esc, R" : "R"}
              hint="Shift: from center. Ctrl: square or circle"
              icon={<Square {...RAIL_GLYPH} />}
              onSelect={onSelect}
              onReturnFocus={onReturnFocus}
            />
            <ToolButton
              tool="ellipse"
              active={tool === "ellipse"}
              label="Ellipse tool"
              shortcut="E"
              hint="Shift: from center. Ctrl: square or circle"
              icon={<CircleIcon {...RAIL_GLYPH} />}
              onSelect={onSelect}
              onReturnFocus={onReturnFocus}
            />
            <ToolButton
              tool="polygon-star"
              active={tool === "polygon-star"}
              label="Polygon/star tool"
              shortcut="*"
              icon={<Star {...RAIL_GLYPH} />}
              onSelect={onSelect}
              onReturnFocus={onReturnFocus}
            />
            {/* The next free slot of the Tools card (`specs/0074-text-objects` criterion 1):
                T is a tool letter in every state. */}
            <ToolButton
              tool="text"
              active={tool === "text"}
              label="Text tool"
              shortcut="T"
              icon={<Type {...RAIL_GLYPH} />}
              onSelect={onSelect}
              onReturnFocus={onReturnFocus}
            />
            {/* The Pencil (`specs/0158-pen-display` slice 1, UX notes §1): the eighth slot, after
                Text; P is a tool letter in every state. */}
            <ToolButton
              tool="pencil"
              active={tool === "pencil"}
              label="Pencil tool"
              name="Pencil tool (P)"
              shortcut="P"
              icon={<PencilLine {...RAIL_GLYPH} />}
              onSelect={onSelect}
              onReturnFocus={onReturnFocus}
            />
          </div>
          {/* "Too short" (design-system row "Tool rail architecture"): the Tools card stays, the
              cards below it scroll inside column A; the negative margin keeps room for their
              shadows. */}
          <div className="pointer-events-auto -mx-3 -mb-1 flex min-h-0 flex-col gap-2 overflow-y-auto overscroll-contain px-3 pb-1 [scrollbar-width:thin]">
          {moveOnly ? null : <GroupCommands
            commands={grouping}
            selectTool={tool === "select"}
            mac={MAC}
            onReturnFocus={onReturnFocus}
          />}
          {/* The Path tools card (`specs/0038-path-offset` criterion 1): tools, not commands. */}
          <div
            role="toolbar"
            aria-label="More tools"
            aria-orientation="vertical"
            className={RAIL_CARD_CLASS}
            style={RAIL_CARD_STYLE}
          >
            <ToolButton
              tool="offset"
              active={tool === "offset"}
              label="Offset tool"
              name="Offset tool"
              shortcut="O"
              hint="Drag a corner handle. Shift: both sides. Ctrl: new object."
              icon={<OffsetGlyph />}
              onSelect={onSelect}
              onReturnFocus={onReturnFocus}
            />
            {/* The Measure tool (`specs/0070-measure-and-dimension` criterion 2): M, as R, opens
                the move entry in the Select tool with a selection. */}
            <ToolButton
              tool="measure"
              active={tool === "measure"}
              label="Measure tool"
              name={`Measure tool (${letterActsOnSelection ? "Esc, M" : "M"})`}
              shortcut={letterActsOnSelection ? "Esc, M" : "M"}
              icon={<RulerDimensionLine {...RAIL_GLYPH} />}
              onSelect={onSelect}
              onReturnFocus={onReturnFocus}
            />
            {/* The Test grid tool (`specs/0112` criterion 1, UX 3.1; `specs/0165` criterion 2): no
                letter key; off laser pages the button is not drawn, the card closes up. */}
            {testGridAvailable ? (
              <ToolButton
                tool="test-grid"
                active={tool === "test-grid"}
                label="Test grid tool"
                name="Test grid tool"
                icon={<TestGridGlyph size={20} />}
                onSelect={onSelect}
                onReturnFocus={onReturnFocus}
              />
            ) : testCutAvailable ? (
              <ToolButton
                tool="test-grid"
                active={tool === "test-grid"}
                label="Test cut tool"
                name="Test cut tool"
                icon={<TestCutGlyph size={20} />}
                onSelect={onSelect}
                onReturnFocus={onReturnFocus}
              />
            ) : null}
            {/* The Generators tool (`specs/0141-parametric-generators` criterion 1, UX notes §1):
                the next button of the More tools card, no letter, no chord; not drawn while no
                generator kind is on. */}
            {generatorsAvailable ? (
              <ToolButton
                tool="generators"
                active={tool === "generators"}
                label="Generators"
                name="Generators"
                icon={<Blocks {...RAIL_GLYPH} />}
                onSelect={onSelect}
                onReturnFocus={onReturnFocus}
              />
            ) : null}
            {/* The QR code tool (`specs/nnm2-qr-code-tool` criterion 1, UX notes §1): the last
                button of the More tools card; Q is a tool letter in every state. */}
            {qrCodeAvailable ? (
              <ToolButton
                tool="qr-code"
                active={tool === "qr-code"}
                label="QR code tool"
                shortcut="Q"
                icon={<QrCode {...RAIL_GLYPH} />}
                onSelect={onSelect}
                onReturnFocus={onReturnFocus}
              />
            ) : null}
          </div>
          <ImportCard primary={MAC ? "Cmd" : "Ctrl"} onImport={onImport} />
          </div>
        </div>
        {/* Column B: the Path card and, 8px below it, the Boolean card. */}
        <div className="flex w-12 flex-col gap-2">
          {moveOnly ? null : (
            <>
              <PathCommands
                commands={commands.path}
                selectTool={tool === "select"}
                onReturnFocus={onReturnFocus}
              />
              <BooleanCommands
                commands={commands.booleans}
                selectTool={tool === "select"}
                onReturnFocus={onReturnFocus}
              />
            </>
          )}
        </div>
        <BooleanNotice notice={commands.notice} />
      </div>
    </Tooltip.Provider>
  );
}
