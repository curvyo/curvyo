// A length in an operation bar field shown in the display unit and typed in it
// (`specs/0172-node-edit-overhaul` criterion 99). The number logic is Rust's
// (`curvyo-ui-core/src/bar_length.rs`); this holds the unit's words and the shape the bars pass on.

/** What a bar field needs to show and read a length in millimetres in the display unit. */
export interface BarLength {
  /** "mm", "cm" or "in". */
  symbol: string;
  /** The value as the field shows it, without the symbol. */
  text: (mm: number) => string;
  /** Typed text as millimetres kept inside the range; `null` for no number. */
  parse: (text: string, minMm: number, maxMm: number) => { mm: number; limited: boolean } | null;
}

/** The unit spelled out for an accessible name ("Tolerance, millimetres"). */
export function unitWord(symbol: string): string {
  return symbol === "cm" ? "centimetres" : symbol === "in" ? "inches" : "millimetres";
}

/** `name` of a millimetre field with the unit word of `symbol`. */
export function nameInUnit(name: string, symbol: string): string {
  return name.replace("millimetres", unitWord(symbol));
}

/** The plain millimetre display, before a session exists and in tests. */
export const MILLIMETRES: BarLength = {
  symbol: "mm",
  text: (mm) => String(Number(mm.toFixed(3))),
  parse: (text, minMm, maxMm) => {
    const typed = Number(text.replace(",", ".").replace(/mm\s*$/i, "").trim());
    if (text.trim() === "" || !Number.isFinite(typed)) return null;
    const mm = Math.min(maxMm, Math.max(minMm, typed));
    return { mm, limited: mm !== typed };
  },
};

/** The display unit of `session` as a [`BarLength`]. */
export function barLengthOf(session: { display_unit: () => string; bar_length_text: (mm: number) => string; bar_length_parse: (text: string, min: number, max: number) => { valid: boolean; mm: number; limited: boolean; free: () => void } }): BarLength {
  return {
    symbol: session.display_unit(),
    text: (mm) => session.bar_length_text(mm),
    parse: (text, minMm, maxMm) => {
      const view = session.bar_length_parse(text, minMm, maxMm);
      const result = view.valid ? { mm: view.mm, limited: view.limited } : null;
      view.free();
      return result;
    },
  };
}
