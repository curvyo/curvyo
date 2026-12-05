// A catalogue font's specimen (`specs/0160-embroidery` UX notes 28.2): the converter's SVG of the
// font's name in whole font units. Only its `viewBox` and path data are read and drawn again as
// our own markup, so nothing else of a fetched file ever enters the page.
import { onlineFontPicture } from "@/lib/onlineApi";
import { specimenLoader, type Specimen } from "@/lib/specimenLoader";

export type { Specimen };

/** Reads `svg`'s viewBox and path data; `null` when it has none. */
export function readSpecimen(svg: string): Specimen | null {
  const doc = new DOMParser().parseFromString(svg, "image/svg+xml");
  const root = doc.documentElement;
  if (root.localName !== "svg" || doc.querySelector("parsererror")) {
    return null;
  }
  const box = (root.getAttribute("viewBox") ?? "").trim().split(/[\s,]+/).map(Number);
  const paths = [...doc.querySelectorAll("path")]
    .map((p) => p.getAttribute("d") ?? "")
    .filter((d) => /^[MLHVCSQTAZmlhvcsqtaz0-9eE.,\s-]+$/.test(d));
  if (box.length !== 4 || box.some((n) => !Number.isFinite(n)) || box[2] <= 0 || box[3] <= 0 || paths.length === 0) {
    return null;
  }
  return { viewBox: [box[0], box[1], box[2], box[3]], paths };
}

/** The specimen of the font at `path` of source `key`; `null` when it cannot be fetched or read. */
export const fontSpecimen = specimenLoader((key, path) => onlineFontPicture(key, path, "specimen"), readSpecimen);
