// Which records of the browser's workspace store belong to one workspace (`specs/yccg-cloud` c1,
// architect review R3): the rule a New workspace's Cancel removes them by, pure so the node tests
// run it. The store's layout is `platform/browserWorkspaces.ts`'s.

/** The marker's share files: what a session resumes the room from, so they stay for a deletion
 * at the next start. */
const MARKER_SHARE = ["share.json", "keyring.log", "list.loro"];

/** The key of the record that marks workspace `id`'s room for deletion at the next start. */
export function deletionKey(id: string): string {
  return `p|${id}`;
}

/** The keys among `keys` that go when workspace `id` is forgotten: its name record `w|<id>` and
 * every `<id>|...` record (entries, kept copies, index, marker), except the marker's share files
 * when `keepForDeletion` holds them for the room's deletion. */
export function recordsOf(keys: readonly string[], id: string, keepForDeletion: boolean): string[] {
  const kept = new Set(keepForDeletion ? MARKER_SHARE.map((name) => `${id}|m|${name}`) : []);
  return keys.filter((key) => (key === `w|${id}` || key.startsWith(`${id}|`)) && !kept.has(key));
}
