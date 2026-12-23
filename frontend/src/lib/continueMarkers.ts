// The labels of the Continue job's reference markers as the session sends them
// (`specs/x0k2-continue-job` ux-notes 6). Pure, so the tests load it without a bundler.

/** One label: its text, its lower-left corner in screen CSS px and whether its confirm is next. */
export interface JobReferenceLabel {
  text: string;
  x: number;
  y: number;
  next: boolean;
}

/** The labels of `job_reference_marker_labels_json`; nothing for malformed text. */
export function readJobReferenceLabels(text: string): JobReferenceLabel[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return [];
  }
  if (!Array.isArray(parsed)) return [];
  return parsed.filter(
    (v): v is JobReferenceLabel =>
      typeof v === "object" &&
      v !== null &&
      typeof (v as JobReferenceLabel).text === "string" &&
      typeof (v as JobReferenceLabel).x === "number" &&
      typeof (v as JobReferenceLabel).y === "number" &&
      typeof (v as JobReferenceLabel).next === "boolean",
  );
}

/** The session's places for the entry points (`place_job_points_json`): `[x, y]` or `null` each. */
export function placedOf(text: string): ([number, number] | null)[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return [];
  }
  if (!Array.isArray(parsed)) return [];
  return parsed.map((v) =>
    Array.isArray(v) && v.length === 2 && typeof v[0] === "number" && typeof v[1] === "number" ? [v[0], v[1]] : null,
  );
}

/** The entry ring's centre in screen CSS px (`entry_ring_screen_json`); `null` for none or malformed text. */
export function screenOf(text: string): [number, number] | null {
  const [x, y] = placedOf(`[${text}]`)[0] ?? [];
  return x === undefined || y === undefined ? null : [x, y];
}

/** The work XY pairs the session takes, flattened, from the step's reference point. */
export function markerPoints(points: [number, number][]): number[] {
  return points.flatMap((p) => [p[0], p[1]]);
}
