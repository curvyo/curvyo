// Which presses of a start open the safety checklist (`specs/bjx3-safety-notices` criteria 16 to
// 24, ux-notes 13.1): the press that moves the machine for a job or the focus pulse, never a
// Resume, never a member's request. Pure, so the tests load it without a bundler.

import type { FocusPulse } from "@/lib/focusPoint";

/** Whether the toolbar's Start press asks first: a start (also "Start <job>", the Start after a
 * held send or a Stop, an owner's "Confirm start") does; a Resume after a Pause or a tool change
 * and a member's request do not (criteria 17, 19, 22). */
export function startAsks(startName: string, role: string | undefined): boolean {
  return startName !== "Resume" && startName !== "Confirm resume" && role !== "Member";
}

/** Whether a Focus point press asks first: the profile's pulse is on and this mode has not been
 * confirmed yet (criteria 20, 23). */
export function pulseAsks(pulse: FocusPulse | null, confirmed: boolean): boolean {
  return pulse !== null && !confirmed;
}
