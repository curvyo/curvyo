// Whether this device knows itself as an admin of a machine room (`specs/yccg-cloud` adrs.md §d.7,
// Frage 7zr0: B): one flag per cloud server and room in the browser's local storage. The channel sets
// it only from a verified, pin-checked keyring; a wrong flag can only make a dial send a ticket,
// the machine room's own admin check still gates the `Link`. No wasm and no React import.

/** The key prefix of the flags; the rest is `<server>|<room>`. */
export const OWNER_FLAG_PREFIX = "curvyo.machineRoomOwner:";

/** The flag of `room` on `server`, kept in `storage` (`null` where the browser has none: the flag is then never set). */
export function ownerFlag(storage: Pick<Storage, "getItem" | "setItem" | "removeItem"> | null, server: string, room: string) {
  const key = `${OWNER_FLAG_PREFIX}${server}|${room}`;
  return {
    get(): boolean {
      try {
        return storage?.getItem(key) === "1";
      } catch {
        return false;
      }
    },
    set(owner: boolean): void {
      try {
        if (owner) storage?.setItem(key, "1");
        else storage?.removeItem(key);
      } catch {
        // No storage (a private window): the owner links from the next session that has it.
      }
    },
  };
}
