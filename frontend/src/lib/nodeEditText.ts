/**
 * The sentences of the node edit overhaul (`specs/0172-node-edit-overhaul/ux-notes.md` section 11),
 * written once. Rust sends counts, the words are here (the `penText.ts` pattern).
 */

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
