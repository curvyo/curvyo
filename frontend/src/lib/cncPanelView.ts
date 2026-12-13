// The CNC 3D preview pane's view as the session writes it (`specs/aavx-cnc-3d-preview-panel`
// criteria 1, 3, 7, 9). Pure, so the tests load it without a bundler.

/** A warning's marker in surface CSS px. */
export interface PanelMarker {
  x: number;
  y: number;
  text: string;
  move: number;
}

/** The pane's view; `null` where the Operations tab has no 3D preview toggle. */
export interface CncPanelView {
  open: boolean;
  /** "<page name> · 3 operations". */
  subject: string;
  fraction: number;
  playing: boolean;
  enabled: boolean;
  readout: string;
  toolLine: string | null;
  removed: string | null;
  building: boolean;
  /** The stock's label at its corner, surface CSS px; `null` without a stock or while hidden. */
  label: { text: string; x: number; y: number } | null;
  markers: PanelMarker[];
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function finite(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function marker(value: unknown): PanelMarker | null {
  if (!isObject(value) || !finite(value.x) || !finite(value.y) || typeof value.text !== "string") return null;
  if (!Number.isSafeInteger(value.move) || (value.move as number) < 0) return null;
  return { x: value.x, y: value.y, text: value.text, move: value.move as number };
}

/** The pane's view of a JSON value. */
export function decodeCncPanelView(value: unknown): CncPanelView | null {
  if (!isObject(value) || typeof value.open !== "boolean") return null;
  const text = (v: unknown) => (typeof v === "string" ? v : null);
  const label = value.label;
  return {
    open: value.open,
    subject: text(value.subject) ?? "",
    fraction: finite(value.fraction) ? Math.min(1, Math.max(0, value.fraction)) : 1,
    playing: value.playing === true,
    enabled: value.enabled === true,
    readout: text(value.readout) ?? "",
    toolLine: text(value.toolLine),
    removed: text(value.removed),
    building: value.building === true,
    label:
      isObject(label) && typeof label.text === "string" && finite(label.x) && finite(label.y)
        ? { text: label.text, x: label.x, y: label.y }
        : null,
    markers: Array.isArray(value.markers)
      ? value.markers.map(marker).filter((m): m is PanelMarker => m !== null)
      : [],
  };
}

/** [`decodeCncPanelView`] of a JSON text. */
export function decodeCncPanelViewText(text: string): CncPanelView | null {
  try {
    return decodeCncPanelView(JSON.parse(text));
  } catch {
    return null;
  }
}

/** The 3D preview's pane and drawing minimums (criterion 1, T1). */
export const CNC_PANE_MINIMUMS = { pane: 360, drawing: 652 };

/** From this pane width the footer takes two lines, under it three (UX §4). */
export const TWO_LINE_FOOTER_PX = 520;

/** Where the label's text sits: its left edge 4 px right of the anchor, its baseline 4 px above
 * it (UX §7). */
export function labelPlace(anchor: { x: number; y: number }): { left: number; bottom: number } {
  return { left: anchor.x + 4, bottom: anchor.y - 4 };
}
