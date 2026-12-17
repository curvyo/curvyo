// The width of a short UI text at 12 px, for the page label's hide rule (`labelControls`), which
// needs a number and no layout pass. A canvas measures it once per text; without a canvas (a
// test) a character is 6.5 px.
const cache = new Map<string, number>();
let context: CanvasRenderingContext2D | null | undefined;

export function textWidth(text: string, semibold = false): number {
  const key = `${semibold ? 1 : 0}${text}`;
  const known = cache.get(key);
  if (known !== undefined) return known;
  if (context === undefined) {
    try {
      context = typeof document === "undefined" ? null : document.createElement("canvas").getContext("2d");
    } catch {
      context = null;
    }
  }
  let width = text.length * 6.5;
  if (context) {
    context.font = `${semibold ? 600 : 400} 12px ${getComputedStyle(document.body).fontFamily}`;
    width = context.measureText(text).width;
  }
  if (cache.size > 2000) cache.clear();
  cache.set(key, width);
  return width;
}
