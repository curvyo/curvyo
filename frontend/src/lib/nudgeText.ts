/** The texts and times of the editing quick wins (`specs/0044-editing-quick-wins/`). */

/** The move readout of a nudge goes this long after the last move (criterion 9). */
export const NUDGE_READOUT_MS = 800;

/** A held key whose repeat events stop for this long has ended its step (criterion 9); the same
 * window as `CONTINUATION_WINDOW_MS` in `curvyo-ui-core`. */
export const NUDGE_RUN_END_MS = 600;

/** The muted line under the Select tool's tooltip (criterion 14). */
export const SELECT_KEYS_TOOLTIP =
  "Arrows nudge 1 mm, Shift 10 mm. Ctrl+A selects all. Alt+drag: lasso.";

/** The muted line under the Node tool's tooltip (`0172` UX notes 18.4; the lasso sentence is
 * `0175` criterion 27). */
export const NODE_KEYS_TOOLTIP =
  "Arrows nudge 1 mm, Shift 10 mm. Tab selects the next node. Ctrl+A selects all. Alt+drag: lasso.";

/** The last, muted line of the Select and Node tool tooltips on Linux only: some window managers
 * take Alt+drag before the page sees it (`0175` criterion 27, UX 5.5; `s4h2` UX notes §6). */
export const LASSO_LINUX_LINE = "Your window manager may take Alt+drag; change it in its settings.";

/** The muted tooltip lines of a lasso tool for `navigator.platform`, the Linux sentence shared. */
function withLinuxLine(line: string, navigatorPlatform: string): string[] {
  return /linux/i.test(navigatorPlatform) ? [line, LASSO_LINUX_LINE] : [line];
}

/** The Select tool's muted tooltip lines for `navigator.platform`. */
export function selectToolMutedLines(navigatorPlatform: string): string[] {
  return withLinuxLine(SELECT_KEYS_TOOLTIP, navigatorPlatform);
}

/** The Node tool's muted tooltip lines for `navigator.platform`. */
export function nodeToolMutedLines(navigatorPlatform: string): string[] {
  return withLinuxLine(NODE_KEYS_TOOLTIP, navigatorPlatform);
}

/** The key hint of a nudge past the coordinate limit (criterion 10). */
export const TOO_FAR_HINT = "Too far from the document. Nothing was changed.";

/** What a screen reader hears after Ctrl+A (criterion 4); nothing for an empty selection. */
export function selectedAnnouncement(count: number): string {
  if (count <= 0) {
    return "";
  }
  return count === 1 ? "Selected 1 object." : `Selected ${count} objects.`;
}
