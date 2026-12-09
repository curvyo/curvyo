// A long address cut in the middle, the full text in the tooltip (`specs/yccg-cloud/ux-notes.md`
// 2.1): the start names the scheme and host, the end the port, so both stay readable.

/** `text` as it stands when longer than `max` characters: its start and its end around "…". */
export function cutMiddle(text: string, max = 36): string {
  const chars = [...text];
  if (chars.length <= max) {
    return text;
  }
  const keep = max - 1;
  const head = Math.ceil(keep / 2);
  const tail = keep - head;
  return `${chars.slice(0, head).join("")}\u2026${chars.slice(chars.length - tail).join("")}`;
}
