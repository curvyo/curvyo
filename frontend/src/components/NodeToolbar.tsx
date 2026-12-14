import {
  ArrowRightLeft,
  Diamond,
  Merge,
  Navigation2,
  BrushCleaning,
  CopyX,
  Gauge,
  Waypoints,
  Plus,
  Route,
  Spline,
  Split,
  Square,
  SquareMinus,
  Trash2,
  Triangle,
  Minus as MakeLineIcon,
  SquareRoundCorner,
  Cuboid,
  ClipboardPaste,
  ClipboardPlus,
  Copy,
  CopyPlus,
} from "lucide-react";
import { GLYPH, PRESSED, glyphButtonClass } from "@/components/ui/looks";
import { ContextMenu } from "radix-ui";
import { Fragment, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";

import type { NodeToolbarState } from "@/hooks/useEditorSession";
import { ClosePathGroup } from "@/components/ClosePathGroup";
import { PositionGroup } from "@/components/PositionGroup";
import type { NodePositionApi } from "@/hooks/useNodePosition";
import { Tooltip } from "@/components/ui/tooltip";
import { useActionNotice } from "@/hooks/useActionNotice";
import { CENTRE_LINES_LABEL, focusCentreLinesBar } from "@/lib/centreLinesText";
import { type EditAct, type EditMenuInput, type HeldCopy, editMenuItems } from "@/lib/editMenu";
import { stockMenuLabel, type StockState } from "@/lib/stockText";
import { CLONE_NODES_TEXT, GENERATED_NODES_TEXT } from "@/lib/cloneText";
import { joinNoticeText, joinReasonLines, splitNoticeText } from "@/lib/nodeText";
import { noticeMs } from "@/lib/pathText";
import { SimplifyButton } from "@/components/SimplifyBar";
import { RemoveSmallPathsButton } from "@/components/RemoveSmallPathsBar";
import { RoundCornersButton } from "@/components/RoundCornersBar";
import { SmartSimplifyButton } from "@/components/SmartSimplifyBar";
import { DivideGroup } from "@/components/DivideGroup";
import {
  CLEAN_UP_DIMMED_NOTE,
  CLEAN_UP_NOTE,
  KEEP_SHAPE_DIMMED_NOTE,
  insertNodesNote,
  isMac,
  keepShapeKeyName,
  reverseTooltipNote,
  skippedNoticeText,
  type SkippedCounts,
} from "@/lib/nodeEditText";
import { closePathShown } from "@/lib/penText";

export interface NodeActions {
  /** Insert node at the middle of the selected segment (the pen window's button). */
  insertSelected: () => void;
  /** Insert nodes (`0172` criterion 85): divides the selected segments into Divide-into parts;
   * absent in the pen window, which keeps Insert node. */
  insertNodes?: () => void;
  /** The Divide into field (`0172` criterion 85). */
  divide?: { parts: number; commit: (text: string) => string };
  /** Delete, keep shape (`0172` criterion 86); the text of its notice, `null` when none. */
  deleteKeepShape?: () => string | null;
  deleteSelected: () => void;
  /** Round corners… (`0172` criterion 90): opens its bar; enabled while a corner node is selected;
   * absent in the pen window. */
  roundCorners?: { enabled: boolean; open: () => void };
  convertSelected: (kind: "corner" | "symmetric" | "asymmetric") => void;
  makeLine: () => void;
  makeCurve: () => void;
  /** Join (acceptance criteria 8-11). No keyboard shortcut. Returns how many outlines moved
   * into the surviving object besides the joined one (`0055` criterion 5 c). */
  joinSelected: () => number;
  /** Split (acceptance criteria 12-15). No keyboard shortcut. Returns the code of what was
   * split (`0055` criterion 6). */
  splitSelected: () => string;
  /** The path direction view and Reverse direction (`0172` criteria 20, 28). */
  direction: {
    showing: boolean;
    reverseEnabled: boolean;
    toggle: () => void;
    /** Reverses the selected paths; what was skipped, for the notice. */
    reverse: () => SkippedCounts;
    /** After a mouse press of the toggle the keyboard goes back to the canvas (toggle rule). */
    onReturnFocus?: () => void;
  };
  /** The Reduce group (`0172` UX notes 4): Simplify opens its bar in place. */
  reduce?: {
    simplifyEnabled: boolean;
    simplify: () => void;
    smallPathsEnabled: boolean;
    smallPaths: () => void;
    smartEnabled: boolean;
    smart: () => void;
    /** Clean up (`0172` criterion 87): shown while the selection holds a path; the text of its
     * notice, `null` when none. */
    cleanUpShown?: boolean;
    cleanUp?: () => string | null;
  };
}

/**
 * The three node-kind conversions (`specs/0006-path-merge-split-and-
 * node-types/specification.md`'s UX notes: "Corner/Symmetric/Asymmetric
 * becomes a 3-segment ToggleGroup... using the node glyphs themselves
 * (square/diamond/triangle) as the segment icons"). Shared between the
 * toolbar's `ToggleGroup` and the flat context menu, same reasoning as
 * `OTHER_ACTIONS` below.
 *
 * `NodeToolbarState` has no "the selection's current kind" field of its
 * own — each `can_convert_to_*` flag only says whether *some* selected
 * node could still take that conversion, not which segment matches
 * every selected node's kind right now (ambiguous anyway for a mixed-
 * kind multi-selection). So unlike `primitive-shapes`' own Polygon/Star
 * `ToggleGroup`, this one does not highlight an "active" segment; every
 * segment stays clickable, and clicking the one matching the selection's
 * kind is simply a no-op (acceptance criterion 16) — `specification.md`'s
 * own stated reason a `ToggleGroup` needs no separate disabled state for
 * its active segment applies whether or not that segment is visually
 * marked active. Left for a later pass if the `ux-engineer` wants the
 * highlight; no acceptance criterion requires it.
 */
const KIND_ACTIONS: {
  key: "corner" | "symmetric" | "asymmetric";
  label: string;
  icon: ReactNode;
  enabled: (state: NodeToolbarState) => boolean;
}[] = [
  {
    key: "corner",
    label: "Make corner",
    icon: <Square {...GLYPH} />,
    enabled: (state) => state.canConvertToCorner,
  },
  {
    key: "symmetric",
    label: "Make symmetric",
    icon: <Diamond {...GLYPH} />,
    enabled: (state) => state.canConvertToSymmetric,
  },
  {
    key: "asymmetric",
    label: "Make asymmetric",
    icon: <Triangle {...GLYPH} />,
    enabled: (state) => state.canConvertToAsymmetric,
  },
];

interface ActionDescriptor {
  key: string;
  label: string;
  icon: ReactNode;
  enabled: (state: NodeToolbarState) => boolean;
  run: (actions: NodeActions) => void;
}

/**
 * The node tool's one-shot actions (`specification.md`'s UX notes,
 * "Node-tool actions"), shared between the contextual toolbar and the
 * right-click context menu so the two never drift apart — "belt-and-
 * suspenders discoverability", same buttons either way. The three node-
 * *kind* conversions are a separate mutually-exclusive group
 * (`KIND_ACTIONS` above, rendered as a `ToggleGroup` in the toolbar),
 * not part of this list.
 */
const OTHER_ACTIONS: ActionDescriptor[] = [
  {
    key: "insert",
    label: "Insert node",
    icon: <Plus {...GLYPH} />,
    enabled: (state) => state.canInsert,
    run: (actions) => (actions.insertNodes ?? actions.insertSelected)(),
  },
  {
    key: "delete",
    label: "Delete node",
    icon: <Trash2 {...GLYPH} />,
    enabled: (state) => state.canDelete,
    run: (actions) => actions.deleteSelected(),
  },
  {
    key: "make-line",
    label: "Make line",
    icon: <MakeLineIcon {...GLYPH} />,
    enabled: (state) => state.canMakeLine,
    run: (actions) => actions.makeLine(),
  },
  {
    key: "make-curve",
    label: "Make curve",
    icon: <Spline {...GLYPH} />,
    enabled: (state) => state.canMakeCurve,
    run: (actions) => actions.makeCurve(),
  },
  {
    key: "join",
    label: "Join",
    icon: <Merge {...GLYPH} />,
    enabled: (state) => state.canJoin,
    run: (actions) => actions.joinSelected(),
  },
  {
    key: "split",
    label: "Split",
    icon: <Split {...GLYPH} />,
    enabled: (state) => state.canSplit,
    run: (actions) => actions.splitSelected(),
  },
];

interface NodeToolbarProps {
  state: NodeToolbarState;
  actions: NodeActions;
  /** The active tool and the object selection size: a Join or Split notice ends when either
   * changes (`useActionNotice`). */
  tool: string;
  selectionCount: number;
  /** The Close path group (`0034-pen-path-extension`); the bar has none without it. */
  closePath?: React.ComponentProps<typeof ClosePathGroup>;
  /** Find centre lines (`specs/0117` criterion 1): its group after Close path, before Edit width;
   * shown also in the clone-only state. */
  centreLines?: React.ReactNode;
  /** Edit width (`specs/0115` criterion 4), last in the bar; renders nothing when not offered. */
  widthEdit?: React.ReactNode;
  /** The pen window's subset (`specs/0158-pen-display` UX 10.3): 48 px buttons, no Delete node
   * (the rail's Delete does it). */
  pen?: boolean;
  /** The X and Y fields (`0172` criterion 81); not in the pen window's bar. */
  position?: { api: NodePositionApi; onReturnFocus: () => void };
}

/**
 * The contextual tool-controls bar (`specification.md`'s UX notes):
 * floating over the canvas at the top (see `App.tsx`), only while the node
 * tool is active. Buttons disable (not hide) when inapplicable. The
 * node-kind conversions are one 3-segment `ToggleGroup` (square/diamond/
 * triangle icons); Insert/Delete/Make-line/Make-curve/Join/Split are
 * individual buttons (`specs/0006-path-merge-split-and-node-types/
 * specification.md`'s UX notes).
 */
export function NodeToolbar({
  state,
  actions: plain,
  closePath,
  tool,
  selectionCount,
  centreLines,
  widthEdit,
  pen = false,
  position,
}: NodeToolbarProps) {
  const size = pen ? "size-12" : "size-7";
  const { notice, show } = useActionNotice(tool, selectionCount, () => {});
  // Clean up's notice has its own slot under the Reduce group, level with its button (UX 20, 22).
  const { notice: reduceNotice, show: showReduce } = useActionNotice(tool, selectionCount, () => {});
  const barRef = useRef<HTMLDivElement>(null);
  const focusAfterClose = useRef(false);
  const closeShown = closePath !== undefined && closePathShown(closePath.state);
  // After a keyboard press closed the last open path the group leaves the tree; focus goes to
  // the last control left in the bar, never to the document (`0172` criterion 18).
  useLayoutEffect(() => {
    if (!closeShown && focusAfterClose.current) {
      focusAfterClose.current = false;
      const buttons = barRef.current?.querySelectorAll("button");
      buttons?.[buttons.length - 1]?.focus();
    }
  }, [closeShown]);
  // Join and Split say what they did to a compound path (`specs/0055-compound-path-node-
  // editing/` UX notes): the result stays one object, which looks the same as before.
  const actions = useMemo<NodeActions>(
    () => ({
      ...plain,
      joinSelected: () => {
        const moved = plain.joinSelected();
        const text = joinNoticeText(moved);
        if (text !== null) {
          show("success", text, noticeMs(text));
        }
        return moved;
      },
      direction: {
        ...plain.direction,
        reverse: () => {
          const counts = plain.direction.reverse();
          const text = skippedNoticeText(counts);
          if (text !== null) {
            show("success", text, noticeMs(text));
          }
          return counts;
        },
      },
      deleteKeepShape: plain.deleteKeepShape
        ? () => {
            const text = plain.deleteKeepShape?.() ?? null;
            if (text !== null) {
              show(text.startsWith("Not deleted") ? "refusal" : "success", text, 5000);
            }
            return text;
          }
        : undefined,
      reduce: plain.reduce
        ? {
            ...plain.reduce,
            cleanUp: () => {
              const text = plain.reduce?.cleanUp?.() ?? null;
              if (text !== null) {
                showReduce("success", text, noticeMs(text));
              }
              return text;
            },
          }
        : undefined,
      splitSelected: () => {
        const code = plain.splitSelected();
        const text = splitNoticeText(code);
        if (text !== null) {
          show("success", text, noticeMs(text));
        }
        return code;
      },
    }),
    [plain, show, showReduce],
  );
  if (state.cloneOnly || state.generatedOnly) {
    // Text only, no controls (`0049-linked-clone` criterion 26).
    return (
      <div
        role="status"
        data-context-bar=""
        className="pointer-events-auto flex h-9 min-w-0 items-center rounded-[8px] px-2 text-sm"
        style={{
          background: "var(--toolbar-bg)",
          boxShadow: "var(--panel-elevation-shadow)",
          color: "var(--toolbar-icon)",
        }}
      >
        {state.generatedOnly ? GENERATED_NODES_TEXT : CLONE_NODES_TEXT}
        {centreLines ? (
          <>
            <div className="mx-2 h-5 w-px bg-border" aria-hidden />
            <div role="group" aria-label="Centre lines">
              {centreLines}
            </div>
          </>
        ) : null}
      </div>
    );
  }
  return (
    <div
      ref={barRef}
      data-context-bar=""
      className="pointer-events-auto flex min-h-9 max-w-full min-w-0 flex-wrap items-center gap-x-1 gap-y-1 rounded-[8px] px-2 py-1"
      style={{
        background: "var(--toolbar-bg)",
        boxShadow: "var(--panel-elevation-shadow)",
      }}
    >
      <div
        role="group"
        aria-label="Node kind"
        className="flex overflow-hidden rounded-[5px] ring-1 ring-[var(--field-border)]"
      >
        {KIND_ACTIONS.map((kind) => (
          <Tooltip key={kind.key} side="bottom" content={<BarTip label={kind.label} />}>
            <button
              type="button"
              aria-label={kind.label}
              disabled={!kind.enabled(state)}
              onClick={() => actions.convertSelected(kind.key)}
              className={`flex ${size} items-center justify-center text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-40`}
            >
              {kind.icon}
            </button>
          </Tooltip>
        ))}
      </div>

      <div className="mx-1 h-5 w-px bg-border" aria-hidden />

      {/* The Nodes group (`0172` UX notes 17, group 2); about 360 px, so a bar narrower than that
          (800 x 600 with the panel open) wraps it inside instead of clipping Join and Split. */}
      <div role="group" aria-label="Nodes" className="relative flex max-w-full flex-wrap items-center gap-1">
        {OTHER_ACTIONS.filter((action) => !(pen && action.key === "delete")).map((action) => (
          <Fragment key={action.key}>
            {action.key === "join" || (action.key === "insert" && actions.insertNodes && !pen) ? (
              <NoteButton state={state} action={action} actions={actions} size={size} />
            ) : (
              <Tooltip side="bottom" content={<BarTip label={action.key === "delete" && !pen ? "Delete node (Delete)" : action.label} />}>
                <button
                  type="button"
                  aria-label={action.label}
                  disabled={!action.enabled(state)}
                  onClick={() => action.run(actions)}
                  className={`flex ${size} items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-40`}
                >
                  {action.icon}
                </button>
              </Tooltip>
            )}
            {action.key === "insert" && actions.divide && !pen ? <DivideGroup divide={actions.divide} onReturnFocus={position?.onReturnFocus} /> : null}
            {action.key === "make-curve" && actions.roundCorners && !pen ? (
              <RoundCornersButton enabled={actions.roundCorners.enabled} onPress={actions.roundCorners.open} size={size} />
            ) : null}
            {action.key === "delete" && actions.deleteKeepShape && !pen ? (
              <NoteButton state={state} action={KEEP_SHAPE_ACTION} actions={actions} size={size} />
            ) : null}
          </Fragment>
        ))}
        {/* The live region is always in the tree, visually hidden, so its text change is
            announced; the visible notice is a text-only copy, 4 px under the buttons,
            right-aligned. */}
        <p role="status" className="sr-only">
          {notice?.text ?? ""}
        </p>
        {notice && (
          <p
            aria-hidden
            className="pointer-events-none absolute top-full right-0 z-30 mt-1 max-w-[360px] rounded-[8px] bg-[var(--toolbar-bg)] px-2 py-1 text-xs text-[var(--toolbar-icon)]"
            style={{ boxShadow: "var(--panel-elevation-shadow)" }}
          >
            {notice.text}
          </p>
        )}
      </div>

      {position && !pen ? <PositionGroup api={position.api} onReturnFocus={position.onReturnFocus} /> : null}
      <DirectionGroup direction={actions.direction} size={size} />
      {actions.reduce ? <ReduceGroup reduce={actions.reduce} size={size} dimCleanUp={!pen} notice={reduceNotice?.text} /> : null}
      {centreLines ? (
        <div role="group" aria-label="Centre lines" className="flex items-center">
          <div className="mx-1 h-5 w-px bg-border" aria-hidden />
          {centreLines}
        </div>
      ) : null}
      {widthEdit}
      {closePath && closeShown && (
        <ClosePathGroup
          {...closePath}
          onKeyboardPress={() => {
            focusAfterClose.current = true;
          }}
        />
      )}
    </div>
  );
}

/** Delete, keep shape (`0172` UX 19.2): after Delete node; its keys are Ctrl+Delete and Ctrl+Backspace. */
const KEEP_SHAPE_ACTION: ActionDescriptor = {
  key: "delete-keep-shape",
  label: "Delete, keep shape",
  icon: <SquareMinus {...GLYPH} />,
  enabled: (state) => state.canDelete,
  run: (actions) => {
    actions.deleteKeepShape?.();
  },
};

/** The muted line of a button's tooltip: why it is dimmed (or what it will do). */
function noteLines(action: ActionDescriptor, state: NodeToolbarState, actions: NodeActions): string[] | null {
  const enabled = action.enabled(state);
  if (action.key === "join") return enabled ? null : joinReasonLines(state);
  if (action.key === "insert") return [insertNodesNote(enabled, actions.divide?.parts ?? 2)];
  if (action.key === "delete-keep-shape") return enabled ? null : [KEEP_SHAPE_DIMMED_NOTE];
  return null;
}

/**
 * Join, Insert nodes and Delete, keep shape keep their tooltip while disabled
 * (`specs/0053-node-marquee-selection/` UX notes): they are dimmed with `aria-disabled` and stay
 * focusable, and the tooltip's muted line says why.
 */
function NoteButton({
  state,
  action,
  actions,
  size,
}: {
  state: NodeToolbarState;
  action: ActionDescriptor;
  actions: NodeActions;
  size: string;
}) {
  const enabled = action.enabled(state);
  const reason = noteLines(action, state, actions);
  const label = action.key === "insert" ? "Insert nodes" : action.label;
  const tip = action.key === "delete-keep-shape" ? `Delete, keep shape (${keepShapeKeyName(isMac())})` : label;
  return (
    <Tooltip
      side="bottom"
      content={
        <BarTip label={tip}>
          {reason?.map((line) => (
            <div key={line} style={{ color: "var(--panel-muted-fg)" }}>
              {line}
            </div>
          ))}
        </BarTip>
      }
    >
      <button
        type="button"
        aria-label={label}
        aria-disabled={!enabled}
        onClick={(event) => {
          if (!enabled) {
            event.preventDefault();
            return;
          }
          action.run(actions);
        }}
        // The dimming is on the icon only, so the focus ring keeps its contrast on a disabled
        // button (UX review of 2026-10-14, finding 3).
        className={`flex ${size} items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${
          enabled ? "hover:bg-[var(--editor-accent-hover)]" : ""
        }`}
      >
        <span className={enabled ? "flex" : "flex opacity-40"}>{action.icon}</span>
      </button>
    </Tooltip>
  );
}

/** A group's own leading divider (`0172` UX notes 2.1), so a group not in the tree takes it along. */
function GroupDivider({ color }: { color?: string }) {
  return <div className={`mx-1 h-5 w-px ${color === undefined ? "bg-border" : ""}`} style={color === undefined ? undefined : { background: color }} aria-hidden />;
}

/** The Reduce group (`0172` UX notes 4): Simplify, Smart simplify and Remove small paths, shared
 * by the Node and the Select bar. */
export function ReduceGroup({
  reduce,
  size,
  dividerColor,
  dimCleanUp = false,
  notice,
}: {
  reduce: NonNullable<NodeActions["reduce"]>;
  size: string;
  dividerColor?: string;
  /** The Node bar dims Clean up with its reason instead of leaving it out (`0172` UX notes 16,
   * 23.4); the Select bar shows it only when it applies. */
  dimCleanUp?: boolean;
  /** A notice shown 4 px under the group, right-aligned with its last button. */
  notice?: string;
}) {
  return (
    <>
      <GroupDivider color={dividerColor} />
      <div role="group" aria-label="Reduce" className="relative flex items-center gap-1">
        <SimplifyButton enabled={reduce.simplifyEnabled} onPress={reduce.simplify} size={size} />
        <SmartSimplifyButton enabled={reduce.smartEnabled} onPress={reduce.smart} size={size} />
        <RemoveSmallPathsButton enabled={reduce.smallPathsEnabled} onPress={reduce.smallPaths} size={size} />
        {reduce.cleanUp && (reduce.cleanUpShown || dimCleanUp) ? <CleanUpButton enabled={reduce.cleanUpShown === true} onPress={reduce.cleanUp} size={size} /> : null}
        <p role="status" className="sr-only">
          {notice ?? ""}
        </p>
        {notice ? (
          <p
            aria-hidden
            className="pointer-events-none absolute top-full right-0 z-30 mt-1 max-w-[360px] rounded-[8px] bg-[var(--toolbar-bg)] px-2 py-1 text-xs text-[var(--toolbar-icon)]"
            style={{ boxShadow: "var(--panel-elevation-shadow)" }}
          >
            {notice}
          </p>
        ) : null}
      </div>
    </>
  );
}

/** Clean up (`0172` UX 19.3): merges duplicate nodes and removes stray points. */
function CleanUpButton({ enabled, onPress, size }: { enabled: boolean; onPress: () => void; size: string }) {
  return (
    <Tooltip
      side="bottom"
      content={
        <BarTip label="Clean up">
          <div style={{ color: "var(--panel-muted-fg)" }}>{enabled ? CLEAN_UP_NOTE : CLEAN_UP_DIMMED_NOTE}</div>
        </BarTip>
      }
    >
      <button
        type="button"
        aria-label="Clean up"
        aria-disabled={!enabled || undefined}
        onClick={enabled ? onPress : undefined}
        className={glyphButtonClass(size)}
      >
        <CopyX {...GLYPH} aria-hidden />
      </button>
    </Tooltip>
  );
}

/** The Direction group (`0172` UX notes section 4): Show path direction (a toggle) and Reverse
 * direction (a command, dimmed with its reason, still a Tab stop). */
export function DirectionGroup({
  direction,
  size,
  dividerColor,
}: {
  direction: NodeActions["direction"];
  size: string;
  /** The leading divider's colour where the host bar draws its own (the Select bar's 25 % icon
   * colour); the Node bar's `bg-border` otherwise. */
  dividerColor?: string;
}) {
  const { showing, reverseEnabled, toggle, reverse, onReturnFocus } = direction;
  const buttonClass = `flex ${size} items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-ring aria-disabled:opacity-40 aria-disabled:hover:bg-transparent`;
  return (
    <>
      <GroupDivider color={dividerColor} />
      <div role="group" aria-label="Direction" className="flex items-center gap-1">
        <Tooltip side="bottom" content={<BarTip label="Show path direction" />}>
          <button
            type="button"
            aria-label="Show path direction"
            aria-pressed={showing}
            onClick={(event) => {
              toggle();
              // `detail` is 0 for a key press: Space and Enter keep the focus here.
              if (event.detail > 0) onReturnFocus?.();
            }}
            className={`${buttonClass} ${PRESSED} aria-pressed:hover:bg-[var(--toolbar-icon-active-bg)]`}
          >
            <Navigation2 {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
        <Tooltip
          side="bottom"
          content={
            <BarTip label="Reverse direction">
              <div style={{ color: "var(--panel-muted-fg)" }}>{reverseTooltipNote(reverseEnabled)}</div>
            </BarTip>
          }
        >
          <button
            type="button"
            aria-label="Reverse direction"
            aria-disabled={!reverseEnabled}
            onClick={(event) => {
              if (!reverseEnabled) {
                event.preventDefault();
                return;
              }
              reverse();
            }}
            className={glyphButtonClass(size)}
          >
            <ArrowRightLeft {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
      </div>
    </>
  );
}

/** The Node bar's tooltip: the button's name, then any further lines. */
function BarTip({ label, children }: { label: string; children?: ReactNode }) {
  return (
    <div className="max-w-[260px]">
      <div className="font-semibold whitespace-nowrap">{label}</div>
      {children}
    </div>
  );
}

/** The Select tool's items (`specs/0117-centre-lines` ux-notes §1): shown instead of the Node
 * tool's when `shown`. */
export interface SelectMenuItems {
  shown: boolean;
  /** Find centre lines has a subject; dimmed otherwise, but still selectable (the press answers
   * with the refusal, ux-notes §2). */
  centreLinesEnabled: boolean;
  onCentreLines: () => void;
  /** Convert to stock or Release stock after Find centre lines (`specs/5mrn-cnc-stock-on-canvas`
   * criterion 1); absent where the Select bar's Stock toggle is absent. */
  stock?: { state: StockState; onToggle: () => void };
}

/** What the menu's Edit group needs: the model's input without the held copy, which is read when
 * the menu opens, and the act of an item. */
export interface EditGroup {
  input: Omit<EditMenuInput, "held">;
  readHeld: () => HeldCopy;
  press: (act: EditAct) => void;
}

const EDIT_GLYPHS: Record<EditAct, typeof Copy> = {
  copy: Copy,
  paste: ClipboardPaste,
  "paste-as-new": ClipboardPlus,
  duplicate: CopyPlus,
};

/** The Edit group's items and the separator after them. A dimmed item keeps `aria-disabled` so the
 * arrow keys still reach it, and its press does nothing (`0178` UX notes section 2). */
function EditItems({ group, held }: { group: EditGroup; held: HeldCopy }) {
  return (
    <>
      {editMenuItems({ ...group.input, held }).map((item) => {
        const Glyph = EDIT_GLYPHS[item.act];
        return (
          <ContextMenu.Item
            key={item.act}
            aria-disabled={item.enabled ? undefined : true}
            aria-keyshortcuts={item.ariaKeyShortcuts}
            onSelect={() => {
              if (item.enabled) group.press(item.act);
            }}
            className={`flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-highlighted:bg-muted ${item.enabled ? "" : "opacity-40"}`}
          >
            <Glyph className="size-4" strokeWidth={1.5} aria-hidden />
            {item.label}
            <span className="ml-auto pl-6 text-xs tabular-nums text-[var(--panel-muted-fg)]">{item.keyText}</span>
          </ContextMenu.Item>
        );
      })}
      {/* Both tools have items after the group (Find centre lines or the node items). */}
      <ContextMenu.Separator className="my-1 h-px bg-border" />
    </>
  );
}

interface NodeContextMenuProps {
  state: NodeToolbarState;
  actions: NodeActions;
  select?: SelectMenuItems;
  /** The Node tool's last item, Find centre lines (`specs/0117` UX notes §1); none while its
   * bar is open. */
  centreLines?: { shown: boolean; enabled: boolean; onPress: () => void };
  /** The Edit group at the top (`specs/0178-canvas-context-menu`); absent: no group. */
  edit?: EditGroup;
  children: ReactNode;
  /** The node tool isn't active — the trigger stays mounted (so the
   * canvas it wraps never remounts and loses its attached `wgpu`
   * surface, see this component's own doc comment) but won't open. */
  disabled: boolean;
}

/**
 * The same actions on a right-click context menu over a selected node/
 * segment ("belt-and-suspenders discoverability, no memorization
 * required", same UX notes) — a flat menu (`ToggleGroup` is a toolbar-
 * only control), each item's enabled state mirroring the toolbar's.
 * Wraps the canvas: right-clicking anywhere on it opens the menu.
 *
 * Always mounted around the canvas, `disabled` rather than conditionally
 * rendered: this wrapper sits between the canvas and its parent in the
 * DOM, so swapping it in/out by tool would move the `<canvas>` to a
 * different position in the tree on every switch — React then remounts
 * it as a brand-new element, and the `WasmSession`'s attached `wgpu`
 * surface (tied to the old, now-detached element) goes dark. Keeping one
 * stable wrapper, toggling only `disabled`, is what keeps the canvas
 * itself unmounted exactly once, for the component's whole lifetime.
 */
export function NodeContextMenu({ state, actions, select, centreLines, edit, children, disabled }: NodeContextMenuProps) {
  // Set by the Find centre lines item: the menu closes after the bar mounted, and the focus goes
  // to the bar, not back to the canvas.
  const barRequested = useRef(false);
  // What the window's clipboard holds, read each time the menu opens.
  const [held, setHeld] = useState<HeldCopy>("none");
  return (
    <ContextMenu.Root onOpenChange={(open) => (open && edit ? setHeld(edit.readHeld()) : undefined)}>
      <ContextMenu.Trigger asChild disabled={disabled}>
        {children}
      </ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Content
          className="z-50 min-w-40 rounded-[8px] bg-popover p-1 text-popover-foreground ring-1 ring-foreground/10"
          onCloseAutoFocus={(event) => {
            // Opened from the menu, the centre lines bar takes the focus, not the canvas.
            const requested = barRequested.current;
            barRequested.current = false;
            if (document.querySelector("[data-centre-lines-bar]")) {
              event.preventDefault();
            }
            if (requested || document.querySelector("[data-centre-lines-bar]")) {
              // After the frame: the bar of a press that just opened it has mounted by then.
              focusCentreLinesBar();
            }
          }}
        >
          {edit ? <EditItems group={edit} held={held} /> : null}
          {select?.shown ? (
            <ContextMenu.Item
              aria-disabled={select.centreLinesEnabled ? undefined : true}
              onSelect={() => {
                barRequested.current = true;
                select.onCentreLines();
              }}
              className={`flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-highlighted:bg-muted ${
                select.centreLinesEnabled ? "" : "opacity-40"
              }`}
            >
              <Route className="size-4" strokeWidth={1.5} aria-hidden />
              {CENTRE_LINES_LABEL}
            </ContextMenu.Item>
          ) : null}
          {select?.shown && select.stock && select.stock.state !== "hidden" ? (
            <ContextMenu.Item
              onSelect={select.stock.onToggle}
              className="flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-highlighted:bg-muted"
            >
              <Cuboid className="size-4" strokeWidth={1.5} aria-hidden />
              {stockMenuLabel(select.stock.state)}
            </ContextMenu.Item>
          ) : null}
          {select?.shown ? null : (
            <>
              <NodeMenuItems state={state} actions={actions} />
              {centreLines?.shown ? (
                <>
                  <ContextMenu.Separator className="my-1 h-px bg-border" />
                  <ContextMenu.Item
                    aria-disabled={centreLines.enabled ? undefined : true}
                    onSelect={centreLines.onPress}
                    className={`flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-highlighted:bg-muted ${centreLines.enabled ? "" : "opacity-40"}`}
                  >
                    <Route className="size-4" strokeWidth={1.5} aria-hidden />
                    {CENTRE_LINES_LABEL}
                  </ContextMenu.Item>
                </>
              ) : null}
            </>
          )}
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}

/** The Node tool's items of the context menu. */
function NodeMenuItems({ state, actions }: { state: NodeToolbarState; actions: NodeActions }) {
  return (
    <>
      {KIND_ACTIONS.map((kind) => (
        <ContextMenu.Item
          key={kind.key}
          disabled={!kind.enabled(state)}
          onSelect={() => actions.convertSelected(kind.key)}
          className="flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-disabled:pointer-events-none data-disabled:opacity-40 data-highlighted:bg-muted"
        >
          {kind.icon}
          {kind.label}
        </ContextMenu.Item>
      ))}
      <ContextMenu.Separator className="my-1 h-px bg-border" />
      {OTHER_ACTIONS.map((action) => (
        <Fragment key={action.key}>
          <ContextMenu.Item
            disabled={!action.enabled(state)}
            onSelect={() => action.run(actions)}
            className="flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-disabled:pointer-events-none data-disabled:opacity-40 data-highlighted:bg-muted"
          >
            {action.icon}
            {action.key === "insert" && actions.insertNodes ? "Insert nodes" : action.label}
          </ContextMenu.Item>
          {/* After Delete node and after Make curve, as in the bar (`0172` UX notes 17). */}
          {action.key === "delete" && actions.deleteKeepShape ? (
            <ContextMenu.Item
              disabled={!state.canDelete}
              onSelect={() => actions.deleteKeepShape?.()}
              className="flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-disabled:pointer-events-none data-disabled:opacity-40 data-highlighted:bg-muted"
            >
              <SquareMinus {...GLYPH} aria-hidden />
              Delete, keep shape
            </ContextMenu.Item>
          ) : null}
          {action.key === "make-curve" && actions.roundCorners ? (
            <ContextMenu.Item
              aria-disabled={actions.roundCorners.enabled ? undefined : true}
              onSelect={() => {
                if (actions.roundCorners?.enabled) actions.roundCorners.open();
              }}
              className={`flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-highlighted:bg-muted ${actions.roundCorners.enabled ? "" : "opacity-40"}`}
            >
              <SquareRoundCorner {...GLYPH} aria-hidden />
              Round corners…
            </ContextMenu.Item>
          ) : null}
        </Fragment>
      ))}
      <ContextMenu.Separator className="my-1 h-px bg-border" />
      <ContextMenu.Item
        aria-disabled={actions.direction.reverseEnabled ? undefined : true}
        onSelect={() => {
          if (actions.direction.reverseEnabled) actions.direction.reverse();
        }}
        className={`flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-highlighted:bg-muted ${actions.direction.reverseEnabled ? "" : "opacity-40"}`}
      >
        <ArrowRightLeft {...GLYPH} aria-hidden />
        Reverse direction
      </ContextMenu.Item>
      {actions.reduce ? (
        <ContextMenu.Item
          aria-disabled={actions.reduce.simplifyEnabled ? undefined : true}
          onSelect={() => {
            if (actions.reduce?.simplifyEnabled) actions.reduce.simplify();
          }}
          className={`flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-highlighted:bg-muted ${actions.reduce.simplifyEnabled ? "" : "opacity-40"}`}
        >
          <Waypoints {...GLYPH} aria-hidden />
          Simplify…
        </ContextMenu.Item>
      ) : null}
      {actions.reduce ? (
        <ContextMenu.Item
          aria-disabled={actions.reduce.smartEnabled ? undefined : true}
          onSelect={() => {
            if (actions.reduce?.smartEnabled) actions.reduce.smart();
          }}
          className={`flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-highlighted:bg-muted ${actions.reduce.smartEnabled ? "" : "opacity-40"}`}
        >
          <Gauge {...GLYPH} aria-hidden />
          Smart simplify…
        </ContextMenu.Item>
      ) : null}
      {actions.reduce ? (
        <ContextMenu.Item
          aria-disabled={actions.reduce.smallPathsEnabled ? undefined : true}
          onSelect={() => {
            if (actions.reduce?.smallPathsEnabled) actions.reduce.smallPaths();
          }}
          className={`flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-highlighted:bg-muted ${actions.reduce.smallPathsEnabled ? "" : "opacity-40"}`}
        >
          <BrushCleaning {...GLYPH} aria-hidden />
          Remove small paths…
        </ContextMenu.Item>
      ) : null}
      {actions.reduce?.cleanUp ? (
        <ContextMenu.Item
          aria-disabled={actions.reduce.cleanUpShown ? undefined : true}
          onSelect={() => {
            if (actions.reduce?.cleanUpShown) actions.reduce.cleanUp?.();
          }}
          className={`flex items-center gap-2 rounded-[5px] px-2 py-1.5 text-sm outline-none data-highlighted:bg-muted ${actions.reduce.cleanUpShown ? "" : "opacity-40"}`}
        >
          <CopyX {...GLYPH} aria-hidden />
          Clean up
        </ContextMenu.Item>
      ) : null}
    </>
  );
}
