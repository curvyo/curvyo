/** The part of a CNC page's view (`cnc` of `manufacturing_view_json`, `specs/0161`) the Tools tab
 * reads: the tools (ADR 0098; the rest is the shared output page's, its fixtures the laser's). */
export interface CncView {
  tools: CncTool[];
  /** The Materials group's rows (`specs/hhhm-cnc-materials` criterion 12). */
  materials: CncMaterial[];
}

/** One row of the Materials group: a starter, an own material, the copy a page keeps ("project"),
 * or a damaged or newer record (`specs/hhhm-cnc-materials` criteria 3 to 5). */
export interface CncMaterial {
  id: string;
  name: string;
  section: "starter" | "own" | "project" | "damaged" | "newer";
  /** "250–500 m/min · 0.050–0.600 mm", "Not in your library", or the damage. */
  line2: string;
  /** The cutting speed range in m/min and the feed per tooth range in mm as shown ("0.050"). */
  cutting: [number, number] | [];
  fz: [string, string] | [];
  note: string;
  /** The source line of a starter, `null` on the others. */
  source: string | null;
  /** "= 24,000 rpm, 2,943 mm/min for Flat 3.175 mm" at the page's safe range; `null` without one. */
  result: string | null;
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
  /** "= 24,000 rpm, 2,943 mm/min on MDF / HDF at 25 %" while the page's CNC material gives the tool its numbers. */
  result: string | null;
  numbers: {
    kind: "flat" | "ball" | "v_bit" | "drill";
    diameter_mm: number;
    /** Flutes on every kind; a V-bit and a drill store them only when they are not 2. */
    flutes?: number;
    /** `straight` when absent; a drill has none. */
    flute_form?: "straight" | "upcut" | "downcut";
    /** `true` when absent; stored only on a flat end mill, as `false`. */
    centre_cutting?: boolean;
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
