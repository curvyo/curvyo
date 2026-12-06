/**
 * The sentences of the node edit overhaul (`specs/0172-node-edit-overhaul/ux-notes.md` section 11),
 * written once. Rust sends counts, the words are here (the `penText.ts` pattern).
 */

import type { BarLength } from "@/lib/barLength";

function plural(count: number, one: string, many: string): string {
  return count === 1 ? `1 ${one}` : `${count} ${many}`;
}

/** What Reverse direction (or a later operation) skipped. */
export interface SkippedCounts {
  locked: number;
  hidden: number;
  notPaths: number;
}

/** "Skipped: 1 locked path, 3 shapes (not paths)." Parts at zero are left out; `null` when nothing
 * was skipped (a clean command has no notice). */
export function skippedNoticeText(counts: SkippedCounts): string | null {
  const parts: string[] = [];
  if (counts.locked > 0) parts.push(plural(counts.locked, "locked path", "locked paths"));
  if (counts.hidden > 0) parts.push(plural(counts.hidden, "hidden path", "hidden paths"));
  if (counts.notPaths > 0) parts.push(`${plural(counts.notPaths, "shape", "shapes")} (not paths)`);
  return parts.length === 0 ? null : `Skipped: ${parts.join(", ")}.`;
}

/** The tooltip of the Reverse direction button: the muted second line, or the reason when dimmed. */
export function reverseTooltipNote(enabled: boolean): string {
  return enabled ? "Start and end swap; the shape stays." : "Select a path.";
}

/** The Simplify tolerance field (`0172` criterion 35): millimetres, 0.001 to 10, a log track. */
export const SIMPLIFY_FIELD = {
  key: "tolerance",
  label: "Tolerance",
  name: "Tolerance, millimetres",
  unit: "mm",
  min: 0.001,
  max: 10,
  typedMax: 10,
  step: 0.01,
  bigStep: 0.1,
  fineStep: 0.001,
  digits: 3,
  log: true,
} as const;

/** The tolerance a Simplify bar opens with, millimetres. */
export const SIMPLIFY_DEFAULT_MM = 0.1;

/** A typed tolerance kept inside the range; `limited` when it had to be clamped (the field then
 * shows "limited" for a moment). `null` for no number. */
export function clampTolerance(text: string): { value: number; limited: boolean } | null {
  const typed = Number(text.replace(",", ".").replace(/mm\s*$/i, "").trim());
  if (text.trim() === "" || !Number.isFinite(typed)) return null;
  const value = Math.min(SIMPLIFY_FIELD.max, Math.max(SIMPLIFY_FIELD.min, typed));
  return { value, limited: value !== typed };
}

/** "Nodes 240 to 38". */
export function nodesReadout(before: number, after: number): string {
  return `Nodes ${before} to ${after}`;
}

/** "Max deviation 0.070 mm"; three decimals. */
export function deviationReadout(mm: number, length?: BarLength): string {
  return `Max deviation ${length ? `${length.text(mm)} ${length.symbol}` : `${mm.toFixed(3)} mm`}`;
}

/** "2 unchanged" for the readout; `null` at zero. */
export function unchangedReadout(unchanged: number): string | null {
  return unchanged > 0 ? `${unchanged} unchanged` : null;
}

/** The Simplify readout items for paths that stayed, each reason its own item (criterion 95):
 * "2 unchanged: the area would change", "1 unchanged: it would cross itself", the rest "3 unchanged".
 * With one path that did not change at all it reads "Unchanged: the area would change". */
export function unchangedReasonReadouts(counts: { unchanged: number; area: number; crossing: number; nothingChanged: boolean }): string[] {
  const other = counts.unchanged - counts.area - counts.crossing;
  const only = counts.unchanged === 1 && counts.nothingChanged;
  const items: string[] = [];
  const item = (count: number, reason: string | null) => {
    if (count <= 0) return;
    const lead = only ? "Unchanged" : `${count} unchanged`;
    items.push(reason === null ? lead : `${lead}: ${reason}`);
  };
  item(counts.area, "the area would change");
  item(counts.crossing, "it would cross itself");
  item(other, null);
  return items;
}

/** The notice after Apply: only skipped or unchanged items, "2 unchanged, 1 locked skipped"; `null`
 * for a clean Apply (the numbers were in the bar). */
export function simplifyNoticeText(counts: SkippedCounts & { unchanged: number }): string | null {
  const parts: string[] = [];
  if (counts.unchanged > 0) parts.push(`${counts.unchanged} unchanged`);
  if (counts.locked > 0) parts.push(`${counts.locked} locked skipped`);
  if (counts.hidden > 0) parts.push(`${counts.hidden} hidden skipped`);
  if (counts.notPaths > 0) parts.push(`${counts.notPaths} not ${counts.notPaths === 1 ? "a path" : "paths"} skipped`);
  return parts.length === 0 ? null : parts.join(", ");
}

/** Whether Ctrl+L (Cmd+L) opens Simplify: the Node or Select tool, once per press, no other
 * modifier, never while typing in a field, a drag, or a chip. */
export function simplifyChordAllowed(event: { key: string; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean; altKey: boolean; repeat: boolean }, context: { tool: string; typing: boolean; dragging: boolean; chipOpen: boolean }): boolean {
  const chord = (event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "l";
  return chord && !event.repeat && (context.tool === "node" || context.tool === "select") && !context.typing && !context.dragging && !context.chipOpen;
}

/** The accessible name and tooltip title of the Reduce buttons (ux-notes section 11). */
export const SIMPLIFY_BUTTON_NAME = "Simplify… (Ctrl+L)";
export const SMART_BUTTON_NAME = "Smart simplify…";
export const SMALL_PATHS_BUTTON_NAME = "Remove small paths…";

/** Whether a readout item is the corner warning, which carries a `TriangleAlert` glyph. */
export function readoutIsWarning(part: string): boolean {
  return part.endsWith("had to be removed.") || /^(Radius|Distance) limited to /.test(part);
}

/** Milliseconds the screen-reader status waits after the last readout change (ux-notes 6.1). */
export const STATUS_DELAY_MS = 500;

/** The tooltip note of the Simplify button: the shortcut, or the reason when dimmed. */
export function simplifyTooltipNote(enabled: boolean): string {
  return enabled ? "Fewer nodes within a tolerance." : "Select a path.";
}

/** The Remove small paths field (`0172` criterion 48): millimetres, 0.001 to 1000, a log track. */
export const SMALL_PATHS_FIELD = {
  key: "smaller",
  label: "Smaller than",
  name: "Smaller than, millimetres",
  unit: "mm",
  min: 0.001,
  max: 1000,
  typedMax: 1000,
  step: 0.1,
  bigStep: 1,
  fineStep: 0.01,
  digits: 3,
  log: true,
} as const;

/** The threshold a Remove small paths bar opens with, millimetres. */
export const SMALL_PATHS_DEFAULT_MM = 0.5;

/** "Removes 14 of 212 paths"; "Nothing smaller than 0.500 mm" when no path is under the limit. */
export function smallPathsReadout(removed: number, total: number, thresholdMm: number, length?: BarLength): string {
  if (removed === 0) return `Nothing smaller than ${length ? `${length.text(thresholdMm)} ${length.symbol}` : `${thresholdMm.toFixed(3)} mm`}`;
  return `Removes ${removed} of ${plural(total, "path", "paths")}`;
}

/** "3 locked or hidden skipped" for the readout; `null` at zero. */
export function lockedOrHiddenReadout(count: number): string | null {
  return count > 0 ? `${count} locked or hidden skipped` : null;
}

/** The notice after Apply: only skipped items or a side effect, "3 locked or hidden skipped, 1 empty
 * group removed"; `null` for a clean Apply. */
export function smallPathsNoticeText(counts: { lockedOrHidden: number; groupsEmptied: number }): string | null {
  const parts: string[] = [];
  const skipped = lockedOrHiddenReadout(counts.lockedOrHidden);
  if (skipped !== null) parts.push(skipped);
  if (counts.groupsEmptied > 0) parts.push(`${plural(counts.groupsEmptied, "empty group", "empty groups")} removed`);
  return parts.length === 0 ? null : parts.join(", ");
}

/** The tooltip note of the Remove small paths button: what it does, or the reason when dimmed. */
export function smallPathsTooltipNote(enabled: boolean): string {
  return enabled ? "Deletes selected paths smaller than a size." : "Select objects, or Select all (Ctrl+A) first.";
}

/** The Smart simplify Amount field (`0172` criterion 61): percent of the nodes to remove, a linear
 * track from 0 to 100. */
export const SMART_AMOUNT_FIELD = {
  key: "amount",
  label: "Amount",
  name: "Amount, percent of the nodes to remove",
  unit: "%",
  min: 0,
  max: 100,
  typedMax: 100,
  step: 1,
  bigStep: 10,
  fineStep: 0.1,
  digits: 0,
  log: false,
} as const;

/** The Smart simplify Corner angle field (criterion 61): degrees, 5 to 90. */
export const SMART_ANGLE_FIELD = {
  key: "angle",
  label: "Angle",
  name: "Corner angle, degrees",
  unit: "°",
  min: 5,
  max: 90,
  typedMax: 90,
  step: 1,
  bigStep: 10,
  fineStep: 1,
  digits: 0,
  log: false,
} as const;

/** The amount a Smart simplify bar opens with, percent. */
export const SMART_DEFAULT_PERCENT = 30;
/** The corner angle a Smart simplify bar opens with, degrees. */
export const SMART_DEFAULT_ANGLE = 35;

/** The Nodes field of a path of `before` nodes that can go down to `floor`: whole nodes, the track
 * from the fewest to all. */
export function smartNodesField(before: number, floor: number) {
  const min = Math.min(floor, before);
  return {
    key: "nodes" as const,
    label: "Nodes",
    name: "Nodes to leave",
    unit: "",
    min,
    max: Math.max(before, min + 1),
    typedMax: Math.max(before, min + 1),
    step: 1,
    bigStep: 10,
    fineStep: 1,
    digits: 0,
    log: false,
  };
}

/** The highest amount the slider reaches, percent: 100 unless spans that would cross stop it short. */
export function smartAmountMax(before: number, reachable: number): number {
  if (before <= 0) return 100;
  return Math.min(100, Math.max(0, ((before - reachable) / before) * 100));
}

/** The facts the Smart simplify readout is made of. */
export interface SmartReadoutFacts {
  working: boolean;
  tooFew: boolean;
  onlyCorners: boolean;
  cornerDegrees: number;
  nodesBefore: number;
  nodesAfter: number;
  maxDeviationMm: number;
  reachableNodes: number;
  floorNodes: number;
  cornersRemoved: number;
  unchanged: number;
}

/** "2 corners had to be removed."; `null` at zero. */
export function cornersRemovedReadout(count: number): string | null {
  return count > 0 ? `${plural(count, "corner", "corners")} had to be removed.` : null;
}

/** The readout parts of the Smart simplify bar, in order: "Nodes 240 to 168", "Max deviation 0.120 mm",
 * "Reaches 40 nodes" when the slider stops short, the corner sentences and "2 unchanged". The single
 * sentences "Working…", "Too few nodes to reduce." and "Nothing to do" stand alone. */
export function smartReadoutParts(facts: SmartReadoutFacts, length?: BarLength): string[] {
  if (facts.working) return ["Working…"];
  if (facts.tooFew) return ["Too few nodes to reduce."];
  const parts: string[] = [];
  if (facts.nodesAfter === facts.nodesBefore) parts.push("Nothing to do");
  else parts.push(nodesReadout(facts.nodesBefore, facts.nodesAfter), deviationReadout(facts.maxDeviationMm, length));
  if (facts.reachableNodes > facts.floorNodes) parts.push(`Reaches ${facts.reachableNodes} nodes (crossing)`);
  // "All nodes are corners" says why the corners had to go, so it replaces the count.
  const corners = cornersRemovedReadout(facts.cornersRemoved);
  if (facts.onlyCorners) parts.push(`All nodes are corners at ${facts.cornerDegrees}°.`);
  else if (corners !== null) parts.push(corners);
  const unchanged = unchangedReadout(facts.unchanged);
  if (unchanged !== null && facts.nodesAfter !== facts.nodesBefore) parts.push(unchanged);
  return parts;
}

/** The notice after Apply: skipped items and "2 corners had to be removed"; `null` for a clean Apply. */
export function smartNoticeText(counts: SkippedCounts & { unchanged: number; cornersRemoved: number }): string | null {
  const parts: string[] = [];
  const corners = cornersRemovedReadout(counts.cornersRemoved);
  if (corners !== null) parts.push(corners.replace(/\.$/, ""));
  const rest = simplifyNoticeText(counts);
  if (rest !== null) parts.push(rest);
  return parts.length === 0 ? null : parts.join(", ");
}

/** The tooltip note of the Smart simplify button: what it does, or the reason when dimmed. */
export function smartTooltipNote(enabled: boolean): string {
  return enabled ? "Removes a share of the nodes, corners kept." : "Select a path.";
}

/** The X and Y fields of the Node bar (`0172` UX notes 18.1, 23.3). */
export const POSITION_NUMBER_MESSAGE = "Enter a number";
export const POSITION_FAR_MESSAGE = "Too far from the document.";
export const POSITION_DIMMED_NOTE = "Select a node.";

/** The accessible name of the X or Y field: "Node X, millimetres". */
export function positionFieldName(axis: "x" | "y", unitWord: string): string {
  return `Node ${axis.toUpperCase()}, ${unitWord}`;
}

/** The tooltip's muted line for several nodes: "Centre of 3 nodes."; `null` for one or none. */
export function positionCentreNote(count: number): string | null {
  return count > 1 ? `Centre of ${count} nodes.` : null;
}

/** `aria-description` with several nodes: "Centre of 3 selected nodes". */
export function positionDescription(count: number): string | undefined {
  return count > 1 ? `Centre of ${count} selected nodes` : undefined;
}

/** The message under a refused X or Y text; `null` for an answer that is no refusal. */
export function positionRefusalText(result: string): string | null {
  if (result === "invalid:number") return POSITION_NUMBER_MESSAGE;
  if (result === "invalid:far") return POSITION_FAR_MESSAGE;
  return null;
}

/** The canvas description in the Node tool (screen readers only, `0172` UX notes 18.4). */
export const NODE_CANVAS_DESCRIPTION = "Tab moves between nodes. Enter edits the position.";

/** The Divide into field (`0172` criterion 85): a whole number from 2 to 20. */
export const DIVIDE_RANGE = { min: 2, max: 20 } as const;

/** The messages under the Divide into field; `null` for the answer "ok" (`node_divide_set`). */
export function divideRefusalText(result: string): string | null {
  // One message for both refusals (`0172` UX notes 19.1): it names what is accepted.
  if (result === "invalid:number" || result === "invalid:range") return `Enter a whole number from ${DIVIDE_RANGE.min} to ${DIVIDE_RANGE.max}`;
  return null;
}

/** The muted tooltip line of Insert nodes: what a press does, or why it is dimmed. */
export function insertNodesNote(enabled: boolean, parts: number): string {
  return enabled ? `Divides into ${parts} parts.` : "Select a segment, or two or more neighbouring nodes.";
}

/** The key of Delete, keep shape in its tooltip. */
export function keepShapeKeyName(mac: boolean): string {
  return mac ? "Cmd+Backspace" : "Ctrl+Delete";
}

/** Whether the page runs on macOS (the one place the key of Delete, keep shape differs). */
export function isMac(): boolean {
  return typeof navigator !== "undefined" && /Mac/i.test(navigator.platform);
}

/** The tooltip line of Delete, keep shape when it is dimmed. */
export const KEEP_SHAPE_DIMMED_NOTE = "Select a node.";

const KEEP_SHAPE_UNITS: Record<string, { factor: number; digits: number; word: string }> = {
  mm: { factor: 1, digits: 2, word: "mm" },
  cm: { factor: 0.1, digits: 2, word: "cm" },
  in: { factor: 1 / 25.4, digits: 3, word: "in" },
};

/**
 * What Delete, keep shape tells (`0172` UX 19.2) from the session's codes joined by ";":
 * "deviation:<mm>", "refused:open", "refused:closed", "kept:<n>". Distances are in the display
 * unit. `null` when there is nothing to say.
 */
export function keepShapeNoticeText(codes: string, unit: string): string | null {
  const parts: string[] = [];
  for (const code of codes.split(";")) {
    const [name, value] = code.split(":");
    if (name === "deviation") {
      const u = KEEP_SHAPE_UNITS[unit] ?? KEEP_SHAPE_UNITS.mm;
      parts.push(`Shape changed by up to ${(Number(value) * u.factor).toFixed(u.digits)} ${u.word}.`);
    } else if (name === "refused") {
      parts.push(
        value === "closed"
          ? "Not deleted: a closed path keeps at least 3 nodes."
          : "Not deleted: a path keeps at least 2 nodes.",
      );
    } else if (name === "kept") {
      const count = Number(value);
      parts.push(count === 1 ? "1 path kept its nodes." : `${count} paths kept their nodes.`);
    }
  }
  return parts.length === 0 ? null : parts.join(" ");
}

/** The notice of an empty Clean up (`0172` criterion 87). */
export const CLEAN_UP_NOTHING = "Nothing to clean up.";

/** The tooltip of Clean up. */
export const CLEAN_UP_NOTE = "Merges duplicate nodes and removes stray points.";

/** The tooltip of a dimmed Clean up in the Node bar (`0172` UX notes 19.3). */
export const CLEAN_UP_DIMMED_NOTE = "Select a path.";

/**
 * What a Clean up press tells, from the session's "<changed|nothing|refused>;locked:<n>;hidden:<n>":
 * no success notice and no counts of what came out, only "Nothing to clean up." and what was
 * skipped. `null` when there is nothing to say.
 */
export function cleanUpNoticeText(result: string): string | null {
  const [word, ...rest] = result.split(";");
  if (word === "refused") return null;
  const count = (name: string) => Number(rest.find((part) => part.startsWith(`${name}:`))?.split(":")[1] ?? 0);
  const skipped = skippedNoticeText({ locked: count("locked"), hidden: count("hidden"), notPaths: 0 });
  if (word === "nothing") return skipped === null ? CLEAN_UP_NOTHING : `${CLEAN_UP_NOTHING} ${skipped}`;
  return skipped;
}

/** The Round corners opener (`0172` UX 20). */
export const ROUND_CORNERS_BUTTON_NAME = "Round corners…";

/** The tooltip note of the opener: what it does, or the reason when dimmed. */
export function roundCornersTooltipNote(enabled: boolean): string {
  return enabled ? "Rounds or chamfers the selected corners." : "Select a corner node.";
}

/** The Round corners value field (`0172` criterion 90, UX 20, D15): the label inside is Radius, or
 * Distance with Chamfer on; the accessible name says which. One number, one log track. */
export function cornerRoundField(chamfer: boolean) {
  return {
    key: "cornerRadius",
    label: chamfer ? "Distance" : "Radius",
    name: chamfer ? "Chamfer distance, millimetres" : "Corner radius, millimetres",
    unit: "mm",
    min: 0.01,
    max: 1000,
    typedMax: 1000,
    step: 0.1,
    bigStep: 1,
    fineStep: 0.01,
    digits: 2,
    log: true,
  } as const;
}

/** The radius a bar opens with, millimetres. */
export const CORNER_ROUND_DEFAULT_MM = 2;

/** What the Round corners bar counts. */
export interface CornerRoundCounts {
  rounded: number;
  limited: number;
  smallestLimitedMm: number;
  tooShort: number;
  notCorners: number;
  shapesSkipped: number;
}

function cornerLength(mm: number, length?: BarLength): string {
  return length ? `${length.text(mm)} ${length.symbol}` : `${Number(mm.toFixed(2))} mm`;
}

/** "Radius limited to 3.2 mm at 2 corners" ("Distance limited to ..." with Chamfer); `null` when no
 * corner had to shrink. */
export function cornerLimitedReadout(counts: CornerRoundCounts, chamfer: boolean, length?: BarLength): string | null {
  if (counts.limited === 0) return null;
  return `${chamfer ? "Distance" : "Radius"} limited to ${cornerLength(counts.smallestLimitedMm, length)} at ${plural(counts.limited, "corner", "corners")}`;
}

/** The skipped items: "1 corner too short", "3 not corners", "2 shapes skipped (not paths)". */
function cornerSkippedItems(counts: CornerRoundCounts): string[] {
  const items: string[] = [];
  if (counts.tooShort > 0) items.push(`${plural(counts.tooShort, "corner", "corners")} too short`);
  if (counts.notCorners > 0) items.push(`${counts.notCorners} not ${counts.notCorners === 1 ? "corner" : "corners"}`);
  if (counts.shapesSkipped > 0) items.push(`${plural(counts.shapesSkipped, "shape", "shapes")} skipped (not ${counts.shapesSkipped === 1 ? "a path" : "paths"})`);
  return items;
}

/** The readout items in order (UX 20): "Rounds 4 corners", the limit warning, then the skipped
 * items; nothing to round is the single item "Nothing to round". */
export function cornerRoundReadoutParts(counts: CornerRoundCounts, chamfer: boolean, length?: BarLength): string[] {
  if (counts.rounded === 0) return ["Nothing to round"];
  const parts = [`${chamfer ? "Chamfers" : "Rounds"} ${plural(counts.rounded, "corner", "corners")}`];
  const limited = cornerLimitedReadout(counts, chamfer, length);
  if (limited !== null) parts.push(limited);
  return [...parts, ...cornerSkippedItems(counts)];
}

/** The notice after Apply: what the readout warned of, "Radius limited to 3.2 mm at 2 corners.
 * Skipped: 1 corner too short, 3 not corners."; `null` for a clean Apply. */
export function cornerRoundNoticeText(counts: CornerRoundCounts, chamfer: boolean, length?: BarLength): string | null {
  const sentences: string[] = [];
  const limited = cornerLimitedReadout(counts, chamfer, length);
  if (limited !== null) sentences.push(`${limited}.`);
  const skipped = cornerSkippedItems(counts);
  if (skipped.length > 0) sentences.push(`Skipped: ${skipped.join(", ")}.`);
  return sentences.length === 0 ? null : sentences.join(" ");
}

/** Whether an operation bar (Simplify, Smart simplify, Remove small paths, Round corners) is open
 * (`specs/0172-node-edit-overhaul` criterion 98, UX notes D12): the canvas context menu stays closed. */
export function operationBarOpen(bars: { simplify: boolean; smartSimplify: boolean; smallPaths: boolean; roundCorners: boolean }): boolean {
  return bars.simplify || bars.smartSimplify || bars.smallPaths || bars.roundCorners;
}
