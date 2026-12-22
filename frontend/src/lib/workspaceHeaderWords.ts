// The header line of the open workspace in a browser while it is being opened and linked
// (`specs/yccg-cloud` c1 UX pass 2, N1): the line is announced, so it says the true state or
// nothing. Before the link of THIS workspace is up, the link view still belongs to the workspace
// that was open before (or to none), and the local line "1 document" is not the state of a cloud
// workspace; while my devices are not known, "Shared, 3 people" would count them as people. Pure
// and free of imports so the node tests run it.

export interface HeaderFacts {
  /** The name of the workspace the page opened (`WorkspaceApi.name`). */
  openName: string;
  /** The name the link's view reports, `undefined` while no link view exists. Names are unique
   * within one cloud (the New workspace form refuses a taken name), so equal names are the same
   * workspace. */
  viewName: string | undefined;
  /** "Synced, 3 devices" when every member is one of my devices and the session's one state is
   * settled (`syncedHeader`). */
  synced: string | undefined;
  /** The link's own words ("Shared, 3 people", "Offline, 1 change waiting", "Server full"). */
  shared: string | undefined;
  /** The room's members are matched against my devices (both are known). */
  membersMatched: boolean;
  /** Every member of the room is one of my devices or my recovery code. */
  ownRoom: boolean;
  /** "Syncing 2 of 5 documents" from the link's view, for my own room while not settled. */
  syncing: string | undefined;
  /** The device group's state word "Offline" while this device's cloud is unreachable, else "":
   * the group notices a cut before a quiet workspace socket does (c1 UX pass 5). */
  offline: string;
}

/** Whether the link's view is the open workspace's own. */
export function viewIsOpens(facts: Pick<HeaderFacts, "openName" | "viewName">): boolean {
  return facts.viewName !== undefined && facts.viewName === facts.openName;
}

/** The header line of a cloud workspace: "" (nothing) until the true state is known; "Synced"
 * only when settled (`specs/yccg-cloud/adrs.md` note 2026-12-17, S7). */
export function cloudHeaderWords(facts: HeaderFacts): string {
  if (!viewIsOpens(facts)) {
    return "";
  }
  // Offline is the state of the whole cloud: never "Syncing 2 of 2" or "Synced" under it; the
  // link's own offline and blocked words ("Offline, 2 changes waiting", "Server full") say more.
  if (facts.offline !== "" && (facts.shared === undefined || /^Shared, /.test(facts.shared))) {
    return facts.offline;
  }
  if (facts.synced !== undefined) {
    return facts.synced;
  }
  if (facts.shared === undefined) {
    return "";
  }
  // The link's other states (offline, full, cannot store, receiving) are true as they are.
  if (!/^Shared, /.test(facts.shared)) {
    return facts.shared;
  }
  // "Shared, n people" counts my devices as people before they are matched, and a room of my
  // devices is never "shared": it is syncing until settled.
  if (!facts.membersMatched) {
    return "";
  }
  return facts.ownRoom ? (facts.syncing ?? "") : facts.shared;
}
