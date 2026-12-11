import type { ReactNode } from "react";
import { Layers, Plus } from "lucide-react";

import type { NumberField } from "@/components/panel/FamilyBody";
import { PocketPasses } from "@/components/panel/PocketPasses";
import { pocketPassesOf } from "@/lib/pocketPasses";
import { PresetStrip } from "@/components/panel/PresetStrip";
import { Button } from "@/components/ui/button";
import { ToggleButton } from "@/components/ui/toggle-button";

const MM = "millimetres";
const PER_MIN = "millimetres per minute";
// `0161` 29.1, 28.1: a Pocket's Offset and the Clearing's own numbers.
const OFFSET: NumberField = { key: "offset_mm", label: "Offset", unit: "mm", unitWords: MM, width: 228 };
const ENGAGEMENT: NumberField = { key: "engagement_percent", label: "Engagement", unit: "%", unitWords: "percent", width: 228 };
const SPACING: NumberField = { key: "spacing_percent", label: "Spacing", unit: "%", unitWords: "percent", width: 112 };
// `0161` 30.3: a pass's Depth (its bar ends at the operation's), Step-down, Feed and Plunge.
const PASS_FIELDS: Record<PassKey, NumberField> = {
  depth_mm: { key: "depth_mm", label: "Depth", unit: "mm", unitWords: MM, width: 228 },
  step_down_mm: { key: "step_down_mm", label: "Step-down", unit: "mm", unitWords: MM, width: 228 },
  feed_mm_min: { key: "feed_mm_min", label: "Feed", unit: "mm/min", unitWords: PER_MIN, width: 228 },
  plunge_mm_min: { key: "plunge_mm_min", label: "Plunge", unit: "mm/min", unitWords: PER_MIN, width: 228 },
};
/** Each override's typed flag and the tool's own value, for the typed line "Tool 1200" (N5). */
const TYPED: Record<PassKey, [string, string] | null> = {
  depth_mm: null,
  step_down_mm: ["stepDownTyped", "toolStepDown"],
  feed_mm_min: ["feedTyped", "toolFeed"],
  plunge_mm_min: ["plungeTyped", "toolPlunge"],
};
const CLEARINGS = [
  { id: "rings", label: "Rings", tooltip: "Rings", content: "Rings" },
  { id: "adaptive", label: "Adaptive", tooltip: "Adaptive", content: "Adaptive" },
  { id: "plunge", label: "Plunge", tooltip: "Plunge", content: "Plunge" },
];
const PATTERNS = [
  { id: "grid", label: "Grid", tooltip: "Grid", content: "Grid" },
  { id: "staggered", label: "Staggered", tooltip: "Staggered", content: "Staggered" },
];

/** `0161` 18.6: a Pocket's (and Face's, Dogbone slot's) Step-over. */
export const STEP_OVER: NumberField = { key: "step_over_pct", label: "Step-over", unit: "%", unitWords: "percent", width: 228 };
/** `0161` 28.1: a Pocket's (and Bore's) Leave. */
export const LEAVE: NumberField = { key: "leave_mm", label: "Leave", unit: "mm", unitWords: MM, width: 228 };

type PassKey = "depth_mm" | "step_down_mm" | "feed_mm_min" | "plunge_mm_min";
type Edit = (key: string, text: string) => string;

function text(value: unknown): string {
  return value === null || value === undefined ? "" : String(value);
}

export interface PocketPartsProps {
  values: Record<string, unknown>;
  /** The row's number field; with `edit` it commits through it instead of the row's edit. */
  field: (f: NumberField, values: Record<string, unknown>, line?: string | null, edit?: Edit) => ReactNode;
  /** The row's Direction strip. */
  direction: ReactNode;
  onEdit: Edit;
  onReturnFocus: () => void;
}

/**
 * A Pocket's part of its unfolded row (`0161` UX 28.1, 29.1, 30.1): with one pass its Offset,
 * Clearing strip, the chosen clearing's fields (the others hidden with their values kept, N58),
 * Leave, Direction and + Pass; with two or more passes only the Direction and the pass list, and
 * `multiPass` tells the row to leave out its Tool pick, Feed, Plunge and Step-down.
 */
export function pocketParts({ values, field, direction, onEdit, onReturnFocus }: PocketPartsProps): { fields: ReactNode; multiPass: boolean } {
  const clearFields = (v: Record<string, unknown>, edit: Edit, depth: ReactNode, withDirection: boolean) => {
    const clearing = text(v.clearing) || "rings";
    const finish = v.finish !== false;
    const rings = clearing === "rings" || (clearing === "plunge" && finish);
    const own = edit === onEdit ? undefined : edit;
    return (
      <>
        {field(OFFSET, v, undefined, own)}
        {depth}
        <PresetStrip label="Clearing" cells={CLEARINGS} value={clearing} onPress={(id) => edit("clearing", id)} onReturnFocus={onReturnFocus} width="w-[228px]" />
        {rings ? field(STEP_OVER, v, undefined, own) : null}
        {clearing === "adaptive" ? field(ENGAGEMENT, v, undefined, own) : null}
        {clearing === "plunge" ? (
          <>
            {field(SPACING, v, undefined, own)}
            {/* "Grid" and "Staggered" do not fit side by side in 112 px: the strip takes its own line. */}
            <PresetStrip label="Pattern" cells={PATTERNS} value={text(v.pattern) || "grid"} onPress={(id) => edit("pattern", id)} onReturnFocus={onReturnFocus} width="w-[228px]" />
            <ToggleButton icon={Layers} label="Finish" pressed={finish} onPressedChange={(on) => edit("finish", on ? "true" : "false")} onReturnFocus={onReturnFocus} />
          </>
        ) : null}
        {field(LEAVE, v, undefined, own)}
        {withDirection && (clearing === "adaptive" || rings) ? direction : null}
      </>
    );
  };
  const passField = (key: PassKey, v: Record<string, unknown>, edit: Edit) => {
    const typed = TYPED[key];
    const line = typed !== null && v[typed[0]] === true ? `Tool ${text(v[typed[1]])}` : null;
    return field(PASS_FIELDS[key], v, line, edit);
  };
  const passes = pocketPassesOf(values.passList);
  if (passes.length > 1) {
    return {
      multiPass: true,
      fields: (
        <>
          {direction}
          <PocketPasses
            passes={passes}
            onEdit={onEdit}
            onReturnFocus={onReturnFocus}
            clearFields={(v, edit, depth) => clearFields(v, edit, depth, false)}
            offsetField={(v, edit) => field(OFFSET, v, undefined, edit)}
            passField={passField}
          />
        </>
      ),
    };
  }
  return {
    multiPass: false,
    fields: (
      <>
        {clearFields(values, onEdit, null, true)}
        {/* `0161` 30.1: the first press makes the row's settings pass 1 and adds a copy. */}
        <Button icon={Plus} className="w-[228px]" onClick={() => onEdit("pass_add", "")}>
          Pass
        </Button>
      </>
    ),
  };
}
