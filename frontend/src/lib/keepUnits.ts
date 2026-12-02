// A number and its unit never part at a line break (UX review 2026-12 P2 13). Pure, so the tests
// load it without a bundler.

/** `text` with the space between a number and the unit after it a non-breaking space
 * ("thread 14.2 m" keeps "14.2 m" together). */
export function keepUnits(text: string): string {
  return text.replace(/(\d) (?=[A-Za-zµ°%²³×])/g, "$1 ");
}
