// The seam between the Library tab's Install button and the font library record of an installed
// catalogue font (`specs/0160-embroidery` EM66): the record is an entry of the device group's
// library list, so the font sync (which holds the group) registers itself here.
import { type FontAnswer, type InstalledCatalogueFont, getInstalledCatalogueFonts, setInstalledCatalogueFonts } from "@/lib/onlineApi";

type Installed = Extract<FontAnswer, { kind: "installed" }>;

/** Records an installed font in the library; resolves to a notice, or `null` when it went well. */
export type CatalogueRegistrar = (answer: Installed) => Promise<string | null>;

let registrar: CatalogueRegistrar | null = null;
let pairs: InstalledCatalogueFont[] = [];

/** The font sync says how to record an installed font while a device group exists. */
export function setCatalogueRegistrar(next: CatalogueRegistrar | null): void {
  registrar = next;
}

/** Records `answer`; without a registrar the files stay as the host kept them. */
export async function registerInstalledFont(answer: Installed): Promise<string | null> {
  const notice = registrar ? await registrar(answer) : null;
  await refreshInstalledFromHost();
  return notice;
}

type Listener = (fonts: { ttf_sha256: string; stitch_name: string }[]) => void;
const listeners = new Set<Listener>();

/** Tells `listener` the installed catalogue fonts whenever the host record changes (Frage 514 A);
 * it is called once with the present ones. */
export function subscribeInstalled(listener: Listener): () => void {
  listeners.add(listener);
  listener(pairs);
  return () => void listeners.delete(listener);
}

/** Reads the host's record (`catalogue-fonts.json`) and tells the sessions; the record holds the
 * fonts with or without a paired device. */
export async function refreshInstalledFromHost(): Promise<void> {
  const hosted = await getInstalledCatalogueFonts().catch(() => null);
  if (hosted === null) {
    return;
  }
  pairs = hosted.map((font) => ({ ...font, stitch_name: font.stitch_file }));
  for (const listed of listeners) {
    listed(pairs);
  }
}

/** The installed catalogue fonts as the library last said. */
export function installedCatalogueFonts(): InstalledCatalogueFont[] {
  return pairs;
}

/** The library list's installed fonts (a paired device): the host mirrors them into its record. */
export async function rememberInstalledCatalogueFonts(next: InstalledCatalogueFont[]): Promise<void> {
  await setInstalledCatalogueFonts(next).catch(() => undefined);
  await refreshInstalledFromHost();
}
