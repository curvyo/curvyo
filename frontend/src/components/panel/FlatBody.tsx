import type { ReactNode } from "react";

import { PresetStrip } from "@/components/panel/PresetStrip";
import type { NumberField } from "@/components/panel/FamilyBody";

/** `specs/bn46-cnc-flat-and-round-operations` `ux-notes.md` 3.3: the numbers of Face, Bore and
 * Dogbone slot beside the built Depth, Step-over and Leave. */
export const ANGLE: NumberField = { key: "angle_deg", label: "Angle", unit: "°", unitWords: "degrees", width: 228 };
export const RAMP_ANGLE: NumberField = { key: "ramp_angle_deg", label: "Ramp angle", unit: "°", unitWords: "degrees", width: 228 };
export const WIDTH: NumberField = { key: "width_mm", label: "Width", unit: "mm", unitWords: "millimetres", width: 228, describedBy: "chamfer-depth-line" };

const AREAS = [
  { id: "shapes", label: "Shapes", tooltip: "Shapes", content: "Shapes" },
  { id: "work_area", label: "Work area", tooltip: "Work area", content: "Work area" },
];
const ENTRIES = [
  { id: "ramp", label: "Ramp", tooltip: "Ramp", content: "Ramp" },
  { id: "helix", label: "Helix", tooltip: "Helix", content: "Helix" },
  { id: "plunge", label: "Plunge", tooltip: "Plunge", content: "Plunge" },
];
const STYLES = [
  { id: "inline", label: "Inline", tooltip: "Inline", content: "Inline" },
  { id: "side", label: "Side", tooltip: "Side", content: "Side" },
  { id: "minimal", label: "Minimal", tooltip: "Minimal", content: "Minimal" },
];
const CHAMFER_SIDES = [
  { id: "outside", label: "Outside", tooltip: "Outside", content: "Outside" },
  { id: "inside", label: "Inside", tooltip: "Inside", content: "Inside" },
];

interface FlatProps {
  kind: string;
  values: Record<string, unknown>;
  /** The Value field of `NumberField` over `values`. */
  field: (f: NumberField, values: Record<string, unknown>) => ReactNode;
  /** The row of Depth with its count line. */
  depth: ReactNode;
  stepOver: ReactNode;
  leave: ReactNode;
  direction: ReactNode;
  onEdit: (field: string, text: string) => void;
  onReturnFocus: () => void;
}

/** The Entry strip with the cells the kind offers (the ramped one first, Plunge last) and, while
 * the entry is not Plunge, the Ramp angle directly under it (BN8). */
function entry({ values, field, onEdit, onReturnFocus }: FlatProps) {
  const offered = Array.isArray(values.entries) ? values.entries.map(String) : [];
  const cells = ENTRIES.filter((c) => offered.includes(c.id));
  const current = typeof values.entry === "string" ? values.entry : "";
  return (
    <>
      <PresetStrip label="Entry" cells={cells} value={current} onPress={(id) => onEdit("entry", id)} onReturnFocus={onReturnFocus} width="w-[228px]" />
      {current === "plunge" ? null : field(RAMP_ANGLE, values)}
    </>
  );
}

/** The fields of a Face, Bore, Chamfer or Dogbone slot row under its Tool pick, in the order of
 * the UX table; `null` for another kind. */
export function flatFields(props: FlatProps): ReactNode {
  const { kind, values, field, depth, stepOver, leave, direction, onEdit, onReturnFocus } = props;
  const strip = (label: string, cells: typeof AREAS, key: string) => (
    <PresetStrip label={label} cells={cells} value={typeof values[key] === "string" ? String(values[key]) : ""} onPress={(id) => onEdit(key, id)} onReturnFocus={onReturnFocus} width="w-[228px]" />
  );
  switch (kind) {
    case "face":
      return (
        <>
          {strip("Area", AREAS, "area")}
          {depth}
          {stepOver}
          {field(ANGLE, values)}
          {entry(props)}
        </>
      );
    case "bore":
      return (
        <>
          {depth}
          {stepOver}
          {leave}
          {entry(props)}
          {direction}
        </>
      );
    case "chamfer":
      return (
        <>
          {strip("Side", CHAMFER_SIDES, "side")}
          {field(WIDTH, values)}
          <p id="chamfer-depth-line" className="text-[12px] text-[var(--panel-muted-fg)]">
            {typeof values.depthLine === "string" ? values.depthLine : ""}
          </p>
          {direction}
        </>
      );
    case "dogbone":
      return (
        <>
          {strip("Style", STYLES, "style")}
          {depth}
          {stepOver}
          {entry(props)}
          {direction}
        </>
      );
    default:
      return null;
  }
}
