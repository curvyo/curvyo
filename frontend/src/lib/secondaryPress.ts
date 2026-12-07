/**
 * Which tools ignore a secondary (right) press on the canvas: it creates, places, measures and
 * arms nothing and starts no placement (`0052` criterion 7, the Measure tool after PR #243, the
 * Generators tool by the customer's decision of 2026-11-28, `specs/0151`).
 */
const IGNORING = new Set(["rectangle", "ellipse", "polygon-star", "measure", "generators", "qr-code"]);

/** Whether a press with `button` in the tool `tool` is dropped before any tool sees it. */
export function secondaryPressIgnored(tool: string, button: number): boolean {
  return button === 2 && IGNORING.has(tool);
}
