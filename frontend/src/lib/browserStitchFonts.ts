// Ink/Stitch fonts in the browser's Add font (`specs/0160-embroidery` criterion 161, UX notes
// 27.3, `adrs.md` EM59): a zip of a font folder, or a dropped folder zipped by the engine, is
// checked by wasm (format and ADR 0099's licence list) and kept whole, as one file, in a database
// of its own, so a build before E14 never lists it. Its one face is listed in the Curvyo block
// with kind "stitch".
import { type BrowserListedFace, isQuota, request, sha256 } from "@/lib/browserFonts";
import { stitch_folder_zip, stitch_font_check } from "@/wasm-bindings/curvyo_editor_wasm.js";

const DB_NAME = "curvyo-stitch-fonts";
const DB_VERSION = 1;
/** The zips, by file name. */
const FILES = "files";
/** The family, length and SHA-256 of each zip, by file name. */
const FACES = "faces";
/** The host id prefix of an Ink/Stitch font in this store. */
export const STITCH_FONT_PREFIX = "idbs:";
/** The longest name a notice shows (UX notes 27.3). */
const MAX_SHOWN = 24;

interface StoredStitch {
  name: string;
  family: string;
  length: number;
  sha256: string;
}

interface Checked {
  stitch: boolean;
  family?: string;
  refused?: string | null;
}

/** What Add did with the Ink/Stitch fonts among the files: their notices and the files that are
 * no Ink/Stitch font (left to the other paths). */
export interface StitchAddResult {
  notices: { kind: "success" | "refusal"; text: string }[];
  rest: File[];
}

let opened: Promise<IDBDatabase> | null = null;

function database(): Promise<IDBDatabase> {
  opened ??= new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      for (const store of [FILES, FACES]) {
        if (!req.result.objectStoreNames.contains(store)) {
          req.result.createObjectStore(store, { keyPath: "name" });
        }
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => {
      opened = null;
      reject(req.error);
    };
  });
  return opened;
}

function shown(name: string): string {
  return [...name].length <= MAX_SHOWN ? name : `${[...name].slice(0, MAX_SHOWN - 1).join("")}…`;
}

async function stored(): Promise<StoredStitch[]> {
  const db = await database();
  return request(db.transaction(FACES).objectStore(FACES).getAll() as IDBRequest<StoredStitch[]>);
}

/** Keeps one checked zip; `"present"` when the same bytes are kept already. */
async function keep(name: string, family: string, bytes: Uint8Array): Promise<"written" | "present" | "full" | "failed"> {
  const buffer = bytes.slice().buffer;
  const hash = await sha256(buffer);
  const known = await stored().catch(() => []);
  if (known.some((s) => s.sha256 === hash)) {
    return "present";
  }
  try {
    const db = await database();
    await new Promise<void>((resolve, reject) => {
      const tx = db.transaction([FILES, FACES], "readwrite");
      tx.objectStore(FILES).put({ name, bytes: buffer });
      tx.objectStore(FACES).put({ name, family, length: bytes.byteLength, sha256: hash } satisfies StoredStitch);
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
      tx.onabort = () => reject(tx.error);
    });
    return "written";
  } catch (error) {
    return isQuota(error) ? "full" : "failed";
  }
}

/** The notice of one Ink/Stitch zip Add font checked: kept (`"added"`, no words: the new row
 * is the confirmation, no success notices, Frage MF-STITCH-NOTICE A), `"present"` already,
 * `"refused"` with the check's notice, or not kept for lack of room (`"failed"`). The same words
 * on both hosts. */
export function stitchNotice(
  name: string,
  outcome: "added" | "present" | "refused" | "failed",
  notice?: string | null,
): StitchAddResult["notices"][number] {
  switch (outcome) {
    case "added":
      return { kind: "success", text: "" };
    case "present":
      return { kind: "success", text: `${shown(name)}: already there.` };
    case "refused":
      return { kind: "refusal", text: notice ?? `${shown(name)}: Nothing was added.` };
    default:
      return { kind: "refusal", text: `${shown(name)}: there is no room to keep it. Nothing was added.` };
  }
}

/** Checks and keeps the zip `bytes` named `name`; `null` when it holds no Ink/Stitch font. */
async function addOne(name: string, bytes: Uint8Array): Promise<StitchAddResult["notices"][number] | null> {
  const checked = JSON.parse(stitch_font_check(bytes, name)) as Checked;
  if (!checked.stitch) {
    return null;
  }
  if (checked.refused) {
    return stitchNotice(name, "refused", checked.refused);
  }
  const written = await keep(name, checked.family ?? name, bytes);
  return stitchNotice(name, written === "written" ? "added" : written === "present" ? "present" : "failed");
}

/** Adds the zips among `files` that hold an Ink/Stitch font; the other files are `rest`. */
export async function addStitchZips(files: File[]): Promise<StitchAddResult> {
  const result: StitchAddResult = { notices: [], rest: [] };
  for (const file of files) {
    const bytes = file.name.toLowerCase().endsWith(".zip")
      ? await file.arrayBuffer().then((b) => new Uint8Array(b)).catch(() => null)
      : null;
    const notice = bytes ? await addOne(file.name, bytes) : null;
    if (notice) {
      result.notices.push(notice);
    } else {
      result.rest.push(file);
    }
  }
  return result;
}

/** The zip of a dropped folder `folder` whose `files` hold an Ink/Stitch font (a `font.json`
 * among them), zipped by the engine the same way on every device; `null` when it is no such
 * folder. */
export async function zipStitchFolder(folder: string, files: { path: string; file: File }[]): Promise<Uint8Array | null> {
  if (!files.some((f) => f.path === "font.json")) {
    return null;
  }
  const blobs = await Promise.all(files.map((f) => f.file.arrayBuffer()));
  const lengths = new Uint32Array(blobs.map((b) => b.byteLength));
  const joined = new Uint8Array(lengths.reduce((sum, n) => sum + n, 0));
  let at = 0;
  for (const blob of blobs) {
    joined.set(new Uint8Array(blob), at);
    at += blob.byteLength;
  }
  const zip = stitch_folder_zip(folder, files.map((f) => f.path).join("\n"), lengths, joined);
  return zip.length === 0 ? null : zip;
}

/** The refusal of a dropped folder that holds no Ink/Stitch font (UX notes 27.3). */
export function notAStitchFolder(folder: string): StitchAddResult["notices"][number] {
  return { kind: "refusal", text: `${folder}: not an Ink/Stitch font folder. Nothing was added.` };
}

/** Adds a dropped folder `folder` whose `files` hold an Ink/Stitch font. `null` when it is no
 * such folder. */
export async function addStitchFolder(
  folder: string,
  files: { path: string; file: File }[],
): Promise<StitchAddResult["notices"][number] | null> {
  const zip = await zipStitchFolder(folder, files);
  return zip === null ? null : addOne(`${folder}.zip`, zip);
}

/** The Curvyo block's Ink/Stitch faces: one per kept zip, kind "stitch". */
export async function listStitchFonts(): Promise<BrowserListedFace[]> {
  const files = await stored().catch(() => []);
  return files.map((file) => ({
    id: `${STITCH_FONT_PREFIX}${file.name}`,
    family: file.family,
    style: "Regular",
    index: 0,
    os2: null,
    kind: "stitch",
    stamp: `${file.length}-${file.sha256}`,
    file: file.name,
    size: file.length,
  }));
}

/** The bytes of the kept zip behind host id `id`. */
export async function stitchFontBytes(id: string): Promise<ArrayBuffer> {
  const db = await database();
  const name = id.slice(STITCH_FONT_PREFIX.length);
  const file = await request(db.transaction(FILES).objectStore(FILES).get(name) as IDBRequest<{ bytes: ArrayBuffer } | undefined>);
  if (!file) {
    throw new Error("this font is no longer listed");
  }
  return file.bytes;
}

/** Keeps Ink/Stitch zips that arrived from the maker's other devices (`adrs.md` EM59): one
 * outcome per zip, `"written"`, `"present"` or `"refused"` (no Ink/Stitch font, or no room). */
export async function addSyncedStitchFonts(fonts: { file_name: string; bytes: Uint8Array | number[] }[]): Promise<string[]> {
  const outcomes: string[] = [];
  for (const font of fonts) {
    const bytes = font.bytes instanceof Uint8Array ? font.bytes : Uint8Array.from(font.bytes);
    const checked = JSON.parse(stitch_font_check(bytes, font.file_name)) as Checked;
    if (!checked.stitch || checked.refused || !/^[^/\\\0]+\.zip$/i.test(font.file_name)) {
      outcomes.push("refused");
      continue;
    }
    const written = await keep(font.file_name, checked.family ?? font.file_name, bytes);
    outcomes.push(written === "written" || written === "present" ? written : "refused");
  }
  return outcomes;
}

/** Deletes the kept zips behind the Ink/Stitch host ids among `ids`; their names. */
export async function removeStitchFonts(ids: string[]): Promise<string[]> {
  const names = ids.filter((id) => id.startsWith(STITCH_FONT_PREFIX)).map((id) => id.slice(STITCH_FONT_PREFIX.length));
  if (names.length === 0) {
    return [];
  }
  const db = await database();
  const tx = db.transaction([FILES, FACES], "readwrite");
  for (const name of names) {
    tx.objectStore(FILES).delete(name);
    tx.objectStore(FACES).delete(name);
  }
  await new Promise<void>((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
  return names;
}
