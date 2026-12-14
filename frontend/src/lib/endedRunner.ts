// What a background workspace whose session no longer holds its link is to do next (architect
// review R2, `specs/yccg-cloud` criterion 12): a room the server deleted is written off in the
// devices list and never dialled again; any other end is tried again after a while.

/** "write-off": switch the workspace off in the list (the group is online), "wait": the server
 * deleted the room but the list cannot be written now, so look again at the next step without
 * dialling, "retry": try again later. */
export type EndedStep = "write-off" | "wait" | "retry" | "retry-slow";

/** The next step for a runner whose link ended with `ended` (the share view's word). A link
 * the cloud refused for a login or a disabled account (`access`, `specs/yccg-cloud` b2) asks
 * again only after `ACCESS_RETRY_MS`, never in a tight loop. */
export function endedStep(ended: string, groupOnline: boolean, access = ""): EndedStep {
  if (access !== "") {
    return "retry-slow";
  }
  if (ended !== "deleted") {
    return "retry";
  }
  return groupOnline ? "write-off" : "wait";
}
