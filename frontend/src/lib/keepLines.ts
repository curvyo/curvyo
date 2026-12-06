// The lines of a hint chip as React state: the array it already holds when the text is the same.

/** `next`, or `previous` itself when both hold the same lines: a state setter given the array it
 * already has renders nothing, so a pointer move over the same hint (or over none) costs no
 * render of the editor. */
export function keepLines(previous: string[], next: string[]): string[] {
  return previous.length === next.length && previous.every((line, index) => line === next[index])
    ? previous
    : next;
}
