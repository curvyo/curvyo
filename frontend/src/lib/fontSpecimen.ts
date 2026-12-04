// A catalogue font's specimen (`specs/0160-embroidery` UX notes 28.2): the converter's SVG of the
// font's name in whole font units. Only its `viewBox` and path data are read and drawn again as
// our own markup, so nothing else of a fetched file ever enters the page.
import { onlineFontPicture } from "@/lib/onlineApi";

/** The drawable part of a specimen. */
export interface Specimen {
  viewBox: [number, number, number, number];
  paths: string[];
}

const held = new Map<string, Promise<Specimen | null>>();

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

/** The specimen of the font at `path` of source `key`, fetched once per session. */
export function fontSpecimen(key: string, path: string): Promise<Specimen | null> {
  const id = `${key}\u001f${path}`;
  let found = held.get(id);
  if (!found) {
    found = onlineFontPicture(key, path, "specimen").then(
      (bytes) => (bytes.length === 0 ? null : readSpecimen(new TextDecoder().decode(bytes))),
      () => null,
    );
    held.set(id, found);
  }
  return found;
}
