// The Machine controls footer's facts about the cloud path (`specs/yccg-cloud` ux-notes 22.6;
// criteria 69, 90, 92; Frage 1tx9 default A). No React and no `@/` import, so the tests load it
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

/** The start warning's memory of one app session (Frage 1tx9 A): which connectors this session
 * already started a job on through the cloud. */
export function createStartWarnings() {
  const warned = new Set<string>();
  return {
    /** Whether a Start or Resume to `room` on `path` arms with the warning instead of acting. */
    due(path: FooterPath, room: string): boolean {
      return path === "cloud" && room !== "" && !warned.has(room);
    },
    /** The armed second press went through: later starts to `room` act at once. */
    started(room: string): void {
      if (room !== "") warned.add(room);
    },
  };
}

/** The page's one app session. */
export const startWarnings = createStartWarnings();
