// The browser that lost the founding race drops the device group it just made (`specs/yccg-cloud`
// criterion 133 e, `ux-notes.md` 19.6): it asks the cloud to delete the group's empty room, waits a
// moment for the deletion, then lets the group go and forgets its record and keys. The effects are
// passed in, so `tests/dropFounded.test.ts` runs the order without a cloud.

/** How long the deletion may take before the group is let go without it (ms). */
export const DROP_MS = 5_000;
/** How often the page looks whether the room is deleted (ms). */
const LOOK_MS = 50;

/** What must hold before a group may be dropped with its room. */
export interface DropFacts {
  /** The relay's answer to the group's `Link`. */
  word: string;
  /** This page made the group itself since it was loaded, and it is still the one it holds: never a
   * group read from storage. */
  foundedHere: boolean;
  /** Its keyring names no other member than this browser. */
  alone: boolean;
}

/** Whether the group may be dropped: only the loser's own, empty, unlinked group. */
export function mayDrop(f: DropFacts): boolean {
  return f.word === "linked-account" && f.foundedHere && f.alone;
}

export interface DropDeps {
  facts: () => DropFacts;
  /** Sends `DeleteRoom`; `""` when it went out. */
  askDelete: () => string;
  deleted: () => boolean;
  /** Takes the group off the page: nothing is sent or saved for it afterwards. */
  letGo: () => void;
  /** Forgets the group's record and its room's keys in this browser. */
  forget: () => Promise<void>;
  now: () => number;
  sleep: (ms: number) => Promise<void>;
}

/** `refused`: nothing was touched. `dropped`: the group is forgotten here; `deleted` says whether
 * the cloud deleted its room in time (a room that stays is empty and opened by nobody). */
export type Dropped = { kind: "refused" } | { kind: "dropped"; deleted: boolean };

export async function dropFounded(deps: DropDeps): Promise<Dropped> {
  if (!mayDrop(deps.facts())) {
    return { kind: "refused" };
  }
  if (deps.askDelete() === "") {
    for (const began = deps.now(); !deps.deleted() && deps.now() - began < DROP_MS; ) {
      await deps.sleep(LOOK_MS);
    }
  }
  const deleted = deps.deleted();
  deps.letGo();
  await deps.forget();
  return { kind: "dropped", deleted };
}
