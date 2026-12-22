// Who is signed in, as far as the page can tell (`specs/yccg-cloud` criterion 133 b): what a founding
// and its retry belong to. Pure, so `tests/foundingPerson.test.ts` covers it without a bundler.

import type { Me } from "./account.ts";

/** Who is signed in, as far as `GET /api/me` tells a page: it holds no account id, so two accounts of
 * one provider with one display name look the same here. */
export interface Person {
  providerId: string;
  name: string;
}

/** Whether both are the same person; nobody is no person. */
export function samePerson(a: Person | null, b: Person | null): boolean {
  return a !== null && b !== null && a.providerId === b.providerId && a.name === b.name;
}

/** The person the page read last: an unread `/api/me` (`null`) says nothing of who it is. */
export function lastPerson(last: Person | null, me: Me | null): Person | null {
  if (me === null) {
    return last;
  }
  return me.signedIn ? { providerId: me.providerId, name: me.name } : null;
}

/** Whether what was given to `who` stands after the page read `me`: not once that is nobody or
 * another person. */
export function stillPerson(who: Person, me: Me | null): boolean {
  return samePerson(who, lastPerson(who, me));
}
