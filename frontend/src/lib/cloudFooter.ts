// The Machine controls footer's facts about the cloud path (`specs/yccg-cloud` ux-notes 22.6;
// criteria 69, 90, 92). No React and no `@/` import, so the tests load it
// without a bundler.

/** Which way a profile's connector goes: through the cloud, on the local network, or `null` for a
 * machine whose connector is not enrolled. */
export type FooterPath = "cloud" | "lan" | null;

/** The word key of the path word at the right of the footer's heading, `null` for none: only for
 * an enrolled connector's machine and only while it is reachable (a status read, not lost). */
export function footerPathKey(path: FooterPath, entry: { link: string; status: unknown; lost: boolean }): "path-cloud" | "path-lan" | null {
  if (path === null || entry.link !== "paired" || entry.status === null || entry.lost) return null;
  return path === "cloud" ? "path-cloud" : "path-lan";
}

/** Whether this build reaches a machine's connector: the desktop always, the browser only through
 * an enrolled connector (`room` its machine room, "" for by address). */
export function linkUsable(desktop: boolean, room: string): boolean {
  return desktop || room !== "";
}
