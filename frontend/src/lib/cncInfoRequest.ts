import { createContext, useEffect, useState } from "react";

/**
 * Where the About CNC materials page was opened from (`specs/hhhm-cnc-materials` `ux-notes.md`
 * 6.1): the panel replaces the tab body while the page shows, so the (i) press that opened it is
 * remembered here and the tab body takes its focus back when the page is left by Escape.
 */

/** What a press on an (i) asks the panel for: the page at `entry`, remembering where it came from. */
type OpenInfo = (entry: string, origin: string) => void;

/** The panel provides it; outside a panel an (i) does nothing. */
export const CncInfoContext = createContext<OpenInfo>(() => undefined);

/** The (i) press that opened the page, until the page is left: the entry's term and the origin key. */
let request: { entry: string; origin: string } | null = null;

/** Remembers the press (called by the panel's provider before it shows the tab). */
export function rememberCncInfo(entry: string, origin: string): void {
  request = { entry, origin };
}

/** Whether the page was opened by an (i) press: Escape then returns to its field. */
export function cncInfoHasOrigin(): boolean {
  return request?.origin !== undefined && request.origin !== "";
}

/** Forgets the press (the page was opened from the strip, or the keyboard is back). */
export function forgetCncInfo(): void {
  request = null;
}

/** The origin key of a Materials row field: "material:<id>:<entry>". */
export const materialOrigin = (id: string, entry: string) => `material:${id}:${entry}`;
/** The origin key of an operation row field: "operation:<id>:<entry>". */
export const operationOrigin = (id: string, entry: string) => `operation:${id}:${entry}`;

/** The material id an origin key names, `null` for another origin. */
export function originMaterial(origin: string | null): string | null {
  const parts = origin?.split(":") ?? [];
  return parts[0] === "material" && parts[1] ? parts[1] : null;
}


/** The (i) press that opened the page, `null` when it was opened from the strip. */
export function getCncInfoRequest(): { entry: string; origin: string } | null {
  return request;
}

/** After the page was left by Escape, focuses the (i) it came from, once its tab body is back. */
export function useRestoreInfoFocus(): string | null {
  const [origin] = useState(() => (cncInfoHasOrigin() ? (request?.origin ?? null) : null));
  useEffect(() => {
    if (origin === null) return;
    const button = Array.from(document.querySelectorAll<HTMLElement>("[data-info-origin]")).find((b) => b.dataset.infoOrigin === origin);
    button?.focus();
    forgetCncInfo();
  }, [origin]);
  return origin;
}

