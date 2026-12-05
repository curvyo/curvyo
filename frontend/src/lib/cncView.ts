/** The part of a CNC page's view (`cnc` of `manufacturing_view_json`, `specs/0161`) the Tools tab
 * reads: the tools (ADR 0098; the rest is the shared output page's, its fixtures the laser's). */
export interface CncView {
  tools: CncTool[];
}

/** One material row of a tool's Feeds table (`0161` criterion 63); a drill's has no feed or step-down. */
export interface CncFeedRow {
  material: string;
  feed_mm_min?: number;
  plunge_mm_min: number;
  rpm: number;
  step_down_mm?: number;
}

/** One row of the Tools tab (`0161` criteria 35, 48, 61 to 65): a built-in, an own library tool, a
 * copy only this project holds ("In this project"), or a damaged record. */
export interface CncTool {
  id: string;
  section: "builtin" | "own" | "project" | "damaged";
  /** The tool's Feeds rows. */
  feeds: CncFeedRow[];
  /** "Flat 3.175 mm", "Drill 5 mm", "V 90° 12.7 mm". */
  name: string;
  /** "2 flutes · 800 mm/min · 12,000 rpm · 1 mm down". */
  line2: string;
  numbers: {
    kind: "flat" | "ball" | "v_bit" | "drill";
    diameter_mm: number;
    /** A drill has no flutes, feed or step-down; a V-bit no flutes. */
    flutes?: number;
    /** A V-bit's angle and tip. */
    angle_deg?: number;
    tip_mm?: number;
    /** A V-bit's cutting length (`0161` criterion 132). */
    cutting_length_mm?: number;
    feed_mm_min?: number;
    plunge_mm_min: number;
    rpm: number;
    step_down_mm?: number;
  };
}
