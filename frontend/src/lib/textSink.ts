// The hidden input sink's mirror of the edited text (ADR 0020 §5): the string and the selection
// the session holds, written to the textarea for screen readers and IMEs.

/** What the sink mirrors: the string and its selection as Unicode scalar positions. */
export interface SinkValue {
  text: string;
  start: number;
  end: number;
}

/** The part of a textarea the mirror writes. */
export interface SinkField {
  value: string;
  setSelectionRange: (start: number, end: number) => void;
}

/** The UTF-16 offset of the scalar position `scalars` in `text` (its length when beyond). */
export function utf16Offset(text: string, scalars: number): number {
  let units = 0;
  let seen = 0;
  for (const scalar of text) {
    if (seen >= scalars) {
      break;
    }
    units += scalar.length;
    seen += 1;
  }
  return units;
}

/** Writes `value` to `sink`. The string is set only when it differs: WebKitGTK puts the caret
 * back at 0 on every write, and sends no Backspace to a field it believes empty. */
export function writeSinkValue(sink: SinkField, value: SinkValue): void {
  if (sink.value !== value.text) {
    sink.value = value.text;
  }
  sink.setSelectionRange(utf16Offset(value.text, value.start), utf16Offset(value.text, value.end));
}

/** Whether two lists of points are the same points in the same order. */
export function samePoints(a: readonly { x: number; y: number }[], b: readonly { x: number; y: number }[]): boolean {
  return a.length === b.length && a.every((point, index) => point.x === b[index].x && point.y === b[index].y);
}
