// The phases of an invite join that Cancel has to end in the session (`specs/yccg-cloud` a4).

/** A join that still runs or was refused keeps its state in the session until it is left; a
 * refused one (a link whose room was deleted while the joiner waited) otherwise keeps the form
 * open with its sentence. */
export function cancelLeavesSession(phase: string): boolean {
  return (
    phase === "connecting" || phase === "waiting" || phase === "downloading" || phase === "refused"
  );
}
