// The paste of a position into a coordinate field (`specs/0170-qr-studio` criterion 29): the core
// parses ("52.5200, 13.4050", degrees and minutes, a map link, a `geo:` URI); this file only asks and
// words the pairs `set_generated_values` takes. It never parses a second time.

/** The two fields a pasted position fills: latitude first, one undo step named for the pair. */
export const COORDINATE_KEYS = ["location_lat", "location_lon"] as const;

/** Whether a coordinate field offers the paste: the two fields of a location. */
export function isCoordinateKey(key: string): boolean {
  return (COORDINATE_KEYS as readonly string[]).includes(key);
}

/** The pairs to write for a pasted `text`, `null` when the core finds no pair (the text then pastes as
 * text, the default of the field). */
export function pastePairs(
  text: string,
  parse: (text: string) => { latitude: string; longitude: string } | null,
): [string, string][] | null {
  const found = parse(text);
  return found ? [[COORDINATE_KEYS[0], found.latitude], [COORDINATE_KEYS[1], found.longitude]] : null;
}
