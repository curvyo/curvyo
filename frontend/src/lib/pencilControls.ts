// The slice 3 controls the Pencil bar and the Pen strip share (`specs/0158-pen-display` slice 3
// criteria 1, 13, 25; UX notes 12.1, 12.2): the Stabiliser field, Erase Object | Segment and the
// tooltips.
import type { TraceParam } from "@/lib/traceText";

/** The Stabiliser (`specs/0158-pen-display` slice 3 criterion 1, UX notes 12.1): screen px of rope,
 * 0 to 100, no decimals. */
export const STABILISER_PARAM: TraceParam = {
  name: "smooth",
  label: "Stabiliser",
  kind: "integer",
  unit: "px",
  min: 0,
  max: 100,
  default: 0,
  step: 1,
  big_step: 10,
  fine_step: 1,
  group: "pencil",
  advanced: false,
  choices: [],
};

/** Erase: Object or Segment (slice 3 criterion 25, UX notes 12.1). */
export type EraseModeName = "object" | "segment";
export const ERASE_MODES: readonly { value: EraseModeName; label: string; tooltip: string; icon: string; width: number }[] = [
  { value: "object", label: "Object", tooltip: "Erase whole objects", icon: "Object", width: 64 },
  { value: "segment", label: "Segment", tooltip: "Erase up to the nearest crossings", icon: "Segment", width: 64 },
];
export const STABILISER_TOOLTIP = "Stabiliser: the line trails the pen on a string of this length";
export const EDIT_SELECTED_TOOLTIP =
  "Edit selected path: a stroke from its end continues it, a stroke from its line back to its line redraws that part";
