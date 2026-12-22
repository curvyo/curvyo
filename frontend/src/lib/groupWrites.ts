// The order in which a device group's keys and files are stored on this device, and what stays due
// after a write that failed (`specs/yccg-cloud` ux-notes 19.3, criterion 133). The effects are
// passed in, so `tests/groupWrites.test.ts` runs the order without a store.

/** What a failed write left to store; `""` for nothing. */
export interface DueWrites {
  keys: string;
  files: string;
}

export const NOTHING_DUE: DueWrites = { keys: "", files: "" };

export interface GroupWriteDeps {
  /** The group's keys and files when they changed; the group offers each change once. */
  takeKeys: () => string;
  takeFiles: () => string;
  /** Each answers `false` when the store refused. */
  writeKeys: (keys: string) => Promise<boolean>;
  writeFiles: (files: string) => Promise<boolean>;
  /** The group is still the one this device holds (it may be let go and freed during a write). */
  held: () => boolean;
  /** What a refused key write means for the record. `store` it: it holds what no other place has (the
   * folders, list changes the cloud has not acknowledged), and its keyring hands this device every
   * key again. `withhold` it for the hidden group of an unfinished Start in this browser: a reload
   * would resume the group from it, though the page said that nothing was kept. */
  withoutKeys: "withhold" | "store";
}

/** Stores the keys, then the files. What was not stored is due at the next call; withheld files
 * stay offered by the group, or due, until the keys are stored. `stored` is `true` when nothing is
 * left to store, for a group let go meanwhile too. */
export async function writeGroup(due: DueWrites, deps: GroupWriteDeps): Promise<{ stored: boolean; due: DueWrites }> {
  const keys = deps.takeKeys() || due.keys;
  const keysStored = keys === "" || (await deps.writeKeys(keys));
  if (!keysStored && deps.withoutKeys === "withhold") {
    return { stored: false, due: { keys, files: due.files } };
  }
  if (!deps.held()) {
    return { stored: true, due: NOTHING_DUE };
  }
  const files = deps.takeFiles() || due.files;
  const written = files === "" || (await deps.writeFiles(files));
  return { stored: keysStored && written, due: { keys: keysStored ? "" : keys, files: written ? "" : files } };
}

/** Whether a group the cloud refused may be built again from its files after a write: not while the
 * files are due (what is stored is older than the group). Due keys do not matter: the stored keyring
 * wraps every key of the group for this device. */
export function mayRevive(due: DueWrites): boolean {
  return due.files === "";
}
