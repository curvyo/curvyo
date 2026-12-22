// Whose founding it is (`specs/yccg-cloud` criterion 133 b, architect review of fix round 2, P1 to P3):
// a founding belongs to the person who was signed in when the cloud was asked, and links the new
// group only with a ticket of the account that opened its first connection.
import assert from "node:assert/strict";
import { test } from "node:test";

import { mayFound } from "../src/lib/founding.ts";
import { FoundingLink } from "../src/lib/foundingLink.ts";
import { lastPerson, samePerson, stillPerson } from "../src/lib/person.ts";
import { keepRetry } from "../src/lib/startHere.ts";

const ADA = { providerId: "keycloak", name: "ada" };
const BEN = { providerId: "keycloak", name: "ben" };
const signedIn = (who: typeof ADA) => ({ signedIn: true as const, provider: "Keycloak", admin: false, ...who });
const OUT = { signedIn: false as const, providers: [] };

test("P1: nothing is founded before the saved group was read, nor in a tab that is not the device", () => {
  assert.equal(mayFound({ deviceTab: "mine", groupKnown: true }), true);
  assert.equal(mayFound({ deviceTab: "mine", groupKnown: false }), false, "the lock came, the saved group is still read");
  assert.equal(mayFound({ deviceTab: "other", groupKnown: true }), false);
  assert.equal(mayFound({ deviceTab: "pending", groupKnown: false }), false);
});

test("P2: an unread /api/me keeps the person who was read last, so a later change is seen", () => {
  // Ada asks, /api/me fails, the 200 arrives, then the page reads Ben.
  const asked = lastPerson(null, signedIn(ADA));
  const at200 = lastPerson(asked, null);
  assert.deepEqual(at200, ADA);
  assert.equal(samePerson(asked, at200), true);
  assert.equal(keepRetry({ kind: "confirmed", at: 1, who: at200 ?? BEN }, signedIn(BEN)), false, "the hidden group goes");
});

test("P2: a 200 for the person who asked founds nothing once the page read another one or none", () => {
  assert.equal(samePerson(ADA, lastPerson(ADA, signedIn(BEN))), false);
  assert.equal(samePerson(ADA, lastPerson(ADA, OUT)), false);
  assert.equal(samePerson(null, null), false, "nobody is no person");
});

test("P2: the Link of a founding goes only with the account that opened the group's first connection", () => {
  const a = new Uint8Array(16).fill(1);
  const b = new Uint8Array(16).fill(2);
  const group = {};
  const link = new FoundingLink();
  link.opens(group, a);
  link.bind(group);
  assert.equal(link.mayLink(group), true);
  // The connection dropped and came back with another person's ticket.
  link.opens(group, b);
  assert.equal(link.mayLink(group), false);
  link.opens(group, new Uint8Array(0));
  assert.equal(link.mayLink(group), false, "without a ticket nothing is linked");
  link.opens(group, a);
  assert.equal(link.mayLink(group), true, "the founder is back");
  // The person presses Link to my account: his own decision, for his own account.
  link.opens(group, b);
  link.bind(null);
  assert.equal(link.mayLink(group), true);
  assert.equal(link.mayLink({}), true, "any other group is not bound");
});

test("P3: a line for one person does not stand for the next", () => {
  assert.equal(stillPerson(ADA, signedIn(ADA)), true);
  assert.equal(stillPerson(ADA, null), true, "no answer says nothing of the person");
  assert.equal(stillPerson(ADA, signedIn(BEN)), false);
  assert.equal(stillPerson(ADA, OUT), false);
});
