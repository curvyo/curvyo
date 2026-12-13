// Where a page served by a Curvyo cloud stands (`specs/yccg-cloud` W3, ux-notes 5.1 to 5.3): the
// relay address of its own origin, decided by the transport rule of the wasm module (R-SYS-015,
// no second rule here), and what the cloud's `/.well-known/curvyo-cloud` says about it.

/** The page as the Share tab shows it. */
export type CloudPlace =
  /** Not on a cloud's origin (the desktop app, the Pages demo, a dev server). */
  | { kind: "none" }
  /** A browser page that is not a secure context: nothing of the cloud can work here. */
  | { kind: "insecure" }
  /** On the cloud's own origin: its relay address is the page's. */
  | { kind: "cloud"; address: string }
  /** The cloud names another public URL: the maker opens it there. */
  | { kind: "elsewhere"; url: string; address: string };

export const NO_CLOUD: CloudPlace = { kind: "none" };

/** Where the cloud describes itself, on the page's own origin (ADR 1zr0 decision 2). */
export const WELL_KNOWN_PATH = "/.well-known/curvyo-cloud";

/** The transport rule as the wasm module answers it. */
export interface AddressRule {
  /** `normalize_server_address`: the normal form, "" when not an address. */
  normalize: (text: string) => string;
  /** `check_server_address`: the refusal text, "" when the address may be dialled. */
  refusal: (address: string) => string;
}

/** The parts of `window.location` the rule needs. */
export interface PageLocation {
  protocol: string;
  hostname: string;
  port: string;
}

/** The relay address of the page's origin (`https` → `wss`, `http` on loopback → `ws`), or ""
 * when the rule refuses it (a plain page on a LAN address) or it is no address. The port is
 * written out, because a bare host means 8787 on loopback and the origin's own default otherwise. */
export function originAddress(page: PageLocation, rule: AddressRule): string {
  if (page.protocol !== "https:" && page.protocol !== "http:") {
    return "";
  }
  const port = page.port !== "" ? page.port : page.protocol === "https:" ? "443" : "80";
  const address = rule.normalize(`${page.protocol}//${page.hostname}:${port}`);
  return address !== "" && rule.refusal(address) === "" ? address : "";
}

/** What `/.well-known/curvyo-cloud` holds that the page uses; `null` when it is not the cloud's
 * document (a 404 page of a static host, broken JSON). */
export interface WellKnown {
  publicUrl: string;
}

export function readWellKnown(text: string): WellKnown | null {
  try {
    const parsed: unknown = JSON.parse(text);
    if (parsed === null || typeof parsed !== "object") {
      return null;
    }
    const fields = parsed as Record<string, unknown>;
    if (typeof fields.name !== "string" || !Array.isArray(fields.protocols)) {
      return null;
    }
    return { publicUrl: typeof fields.public_url === "string" ? fields.public_url : "" };
  } catch {
    return null;
  }
}

/** Whether the page asks its origin for the well-known document at all: a browser page whose
 * own address the rule accepts (`https`, or `http` on this computer). */
export function asksWellKnown(desktop: boolean, secure: boolean, own: string): boolean {
  return !desktop && secure && own !== "";
}

/** The place of the page from what it knows: `own` its origin's relay address
 * ([`originAddress`]), `known` the well-known document or `null`. */
export function cloudPlace(
  desktop: boolean,
  secure: boolean,
  own: string,
  known: WellKnown | null,
  rule: AddressRule,
): CloudPlace {
  if (desktop) {
    return NO_CLOUD;
  }
  if (!secure) {
    return { kind: "insecure" };
  }
  if (own === "" || known === null) {
    return NO_CLOUD;
  }
  if (known.publicUrl === "") {
    return { kind: "cloud", address: own };
  }
  // The public URL's relay address, by the same rule; one the rule refuses is not followed.
  const named = rule.normalize(known.publicUrl);
  if (named === "" || rule.refusal(named) !== "" || named === own) {
    return { kind: "cloud", address: own };
  }
  return { kind: "elsewhere", url: known.publicUrl, address: named };
}

/** The `https` origin of `url`, or "" for any other URL (a link is drawn only to that). */
export function httpsOrigin(url: string): string {
  try {
    const parsed = new URL(url);
    return parsed.protocol === "https:" ? parsed.origin : "";
  } catch {
    return "";
  }
}

/** Where the one line of an `elsewhere` place links to: the public URL's `https` origin, or ""
 * when it is not https (the line then names the address without a link, ux-notes 5.3). */
export function elsewhereLink(place: CloudPlace): string {
  return place.kind === "elsewhere" ? httpsOrigin(place.url) : "";
}

/** Whether the page opens no relay socket at all (ux-notes 5.2, 5.3): an insecure page, or a
 * cloud that names another address, where nothing is paired or synced from this origin. */
export function holdsSockets(place: CloudPlace): boolean {
  return place.kind === "insecure" || place.kind === "elsewhere";
}

/** The side of the code in pixels: whole pixels per module, the largest that stays within 160
 * (37 modules: 4 px each, 148 px; a fractional module size draws uneven modules). */
export function qrSide(modules: number): number {
  return modules * Math.max(1, Math.floor(160 / modules));
}
