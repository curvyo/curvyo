// The thread pick's hex text (`0160` ux-notes 5.3): "#RRGGBB" and the packed colour.

/** The packed colour of "#RRGGBB", `null` when it does not read. */
export function rgbOfHex(hex: string): number | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  return m ? Number.parseInt(m[1], 16) : null;
}

/** "#RRGGBB" of a packed colour. */
export function hexOfRgb(rgb: number): string {
  return `#${(rgb & 0xffffff).toString(16).padStart(6, "0").toUpperCase()}`;
}
