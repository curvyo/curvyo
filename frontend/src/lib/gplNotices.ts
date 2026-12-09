/**
 * The words of the `.gpl` import report, its refusals and the export notice
 * (`specs/0022-color-management` criteria 31, 35, 37, UX notes U16 to U18): the visible line and the
 * full sentences the status region says. Pure, so a test reads them without a DOM.
 */

/** What a successful import lost, as `import_gpl` reports it. */
export interface ImportReport {
  count: number;
  unreadable: number;
  duplicates: number;
  beyond: number;
  /** Names cut to 40 characters. */
  namesCut: number;
}

/** One notice in the block's slot. */
export interface PaletteNotice {
  /** The visible 12 px text. */
  text: string;
  /** The sentence(s) for the visually hidden status region. */
  spoken: string;
  /** A refusal (`role="alert"` look) rather than a status. */
  refusal: boolean;
}

/** The most entries of a palette (criterion 49), core's `MAX_PALETTE_ENTRIES`. */
export const ENTRY_LIMIT = 512;

const plural = (n: number, one: string, many: string) => (n === 1 ? one : many);

/** The report of an import that skipped something or dropped names; `null` for a clean import. */
export function importNotice(report: ImportReport): PaletteNotice | null {
  const visible: string[] = [];
  const spoken: string[] = [`Imported ${report.count} ${plural(report.count, "color", "colors")}.`];
  if (report.unreadable > 0) {
    visible.push(`${report.unreadable} unreadable`);
    spoken.push(
      `${report.unreadable} ${plural(report.unreadable, "line could not be read.", "lines could not be read.")}`,
    );
  }
  if (report.duplicates > 0) {
    visible.push(`${report.duplicates} ${plural(report.duplicates, "duplicate", "duplicates")}`);
    spoken.push(
      `${report.duplicates} ${plural(report.duplicates, "duplicate color was left out.", "duplicate colors were left out.")}`,
    );
  }
  if (report.beyond > 0) {
    visible.push(`${report.beyond} beyond ${ENTRY_LIMIT}`);
    spoken.push(
      `${report.beyond} ${plural(report.beyond, `color beyond the first ${ENTRY_LIMIT} was left out.`, `colors beyond the first ${ENTRY_LIMIT} were left out.`)}`,
    );
  }
  if (report.namesCut > 0) {
    visible.push(`${report.namesCut} ${plural(report.namesCut, "name cut", "names cut")}`);
    spoken.push(
      `${report.namesCut} ${plural(report.namesCut, "name was cut to 40 characters.", "names were cut to 40 characters.")}`,
    );
  }
  return visible.length === 0 ? null : { text: visible.join(", "), spoken: spoken.join(" "), refusal: false };
}

/** The notice of a colour export that left opacity out; `null` when nothing was left out. */
export function exportNotice(flattened: number): PaletteNotice | null {
  if (flattened <= 0) {
    return null;
  }
  const text = `${flattened} ${plural(flattened, "color", "colors")} flattened onto white`;
  return { text, spoken: `${text}.`, refusal: false };
}

/** A refusal in the slot: the codec's own sentence, "Not read: <cause>." or "Not saved: <cause>.". */
export function refusalNotice(text: string): PaletteNotice {
  return { text, spoken: text, refusal: true };
}

/** "Not read: <cause>." with the system's reason in lower case, without a closing full stop twice. */
export function notReadText(cause: unknown): string {
  const reason = String(cause instanceof Error ? cause.message : cause)
    .trim()
    .replace(/\.$/, "")
    .toLowerCase();
  return `Not read: ${reason || "the file could not be read"}.`;
}

/** "Not saved: <cause>." for a failed export write. */
export function notSavedText(cause: unknown): string {
  const reason = String(cause instanceof Error ? cause.message : cause)
    .trim()
    .replace(/\.$/, "")
    .toLowerCase();
  return `Not saved: ${reason || "the file could not be written"}.`;
}
