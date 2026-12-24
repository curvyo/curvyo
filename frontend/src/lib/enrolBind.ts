// The Connector pick's "Enrol a connector..." (`specs/yccg-cloud` ux-notes 22.5): which machine an
// enrolment started from the pick binds once it is done. No React and no `@/` import, so the tests
// load it without a bundler.

/** The pick row's id for "Enrol a connector..."; no room is empty. */
export const ENROL_ROW = "enrol";

/** One pending enrolment's machine at a time (the device group enrols one connector at a time). */
export function createEnrolBind(bind: (profileId: string, room: string) => void) {
  let pending: string | null = null;
  return {
    /** The pick of `profileId` opened the enrolment form. */
    startFor(profileId: string): void {
      pending = profileId;
    },
    /** The machine whose pick holds the form open, `null` when none. */
    pendingFor(): string | null {
      return pending;
    },
    /** The form closed without an enrolment. */
    cancel(): void {
      pending = null;
    },
    /** The enrolment of `room` is done: the machine it started from is bound to it. */
    done(room: string): void {
      if (pending !== null) bind(pending, room);
      pending = null;
    },
  };
}
