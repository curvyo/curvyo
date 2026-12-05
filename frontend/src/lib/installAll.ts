// Install all of a stitch font catalogue (`specs/0160-embroidery` criterion 185): the fonts one
// after another, each as a single Install, a failed one skipped and listed at the end, Cancel
// between two fonts. No imports: the caller passes the one-font install in.

/** One font to install. */
export interface InstallItem {
  path: string;
  name: string;
}

/** What a run did. */
export interface InstallAllResult {
  installed: number;
  failed: InstallItem[];
  cancelled: boolean;
}

/** How one font went: `skipped` for one installed meanwhile (by hand), `failed` for a refusal. */
export type InstallOutcome = "installed" | "skipped" | "failed";

/** Runs `install` over `items` in order; `cancelled` is asked before each font, `progress` after
 * each (done count, total). The font being fetched when Cancel is pressed finishes: a fetch cannot
 * be taken back, and half a font is never kept. */
export async function runInstallAll(
  items: readonly InstallItem[],
  install: (item: InstallItem) => Promise<InstallOutcome>,
  cancelled: () => boolean,
  progress: (done: number, total: number) => void,
): Promise<InstallAllResult> {
  const result: InstallAllResult = { installed: 0, failed: [], cancelled: false };
  progress(0, items.length);
  for (const [at, item] of items.entries()) {
    if (cancelled()) {
      result.cancelled = true;
      break;
    }
    let outcome: InstallOutcome;
    try {
      outcome = await install(item);
    } catch {
      outcome = "failed";
    }
    if (outcome === "installed") {
      result.installed += 1;
    } else if (outcome === "failed") {
      result.failed.push(item);
    }
    progress(at + 1, items.length);
  }
  return result;
}

/** The end line: "3 not installed: Abril, Bodoni, Cursive"; empty when nothing failed. */
export function failureLine(failed: readonly InstallItem[]): string {
  return failed.length === 0 ? "" : `${failed.length} not installed: ${failed.map((f) => f.name).join(", ")}`;
}
