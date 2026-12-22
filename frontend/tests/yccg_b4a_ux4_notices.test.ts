// b4a UX fourth pass: the one rule for "only my devices" (M5) and the notice queue (M7).
import assert from "node:assert/strict";
import { test } from "node:test";

import { EMPTY_QUEUE, lineEnded, offerLine, otherTookSlot } from "../src/lib/noticeQueue.ts";
import { foreignParticipants, ownDeviceCount, syncedDeviceCount } from "../src/lib/recoveryCode.ts";

const ME = "aa";
const BR1 = "bb";
const CODE = "cc";
const OLD_CODE = "dd";
const ann = (member: string, self = false) => ({ member, self });

// M5: the code belongs to the maker; it is no person and no device of the count.
test("M5: no code, only my devices", () => {
  const people = [ann(ME, true), ann(BR1)];
  assert.deepEqual(foreignParticipants(people, new Set([ME, BR1]), []), []);
  assert.equal(ownDeviceCount(people, []), 2);
});

test("M5: a code is the maker's own and not counted", () => {
  const people = [ann(ME, true), ann(BR1), ann(CODE)];
  assert.deepEqual(foreignParticipants(people, new Set([ME, BR1]), [CODE]), []);
  assert.equal(ownDeviceCount(people, [CODE]), 2);
});

test("M5: a code plus restored browsers stays the maker's, nine devices are nine devices", () => {
  const browsers = Array.from({ length: 7 }, (_, i) => ann(`r${i}`));
  const people = [ann(ME, true), ann(BR1), ...browsers, ann(CODE)];
  const mine = new Set([ME, BR1, ...browsers.map((b) => b.member)]);
  assert.deepEqual(foreignParticipants(people, mine, [CODE]), []);
  assert.equal(ownDeviceCount(people, [CODE]), 9);
});

test("M5: a removed code still in the history is no person either", () => {
  const people = [ann(ME, true), ann(BR1), ann(OLD_CODE), ann(CODE)];
  assert.deepEqual(foreignParticipants(people, new Set([ME, BR1]), [OLD_CODE, CODE]), []);
  assert.equal(ownDeviceCount(people, [OLD_CODE, CODE]), 2);
});

test("M5: a really shared workspace with a code stays shared", () => {
  const people = [ann(ME, true), ann("zz"), ann(CODE)];
  assert.deepEqual(foreignParticipants(people, new Set([ME]), [CODE]), [ann("zz")]);
});

// M7: "Back online." and the device notices wait for each other.
test("M7: a second queued line waits for the first one's full time", () => {
  const first = offerLine(EMPTY_QUEUE, { text: "Pixel was added to your devices.", ms: 5000 }, 1000);
  assert.equal(first.show?.text, "Pixel was added to your devices.");
  const second = offerLine(first.queue, { text: "Back online.", ms: 3000 }, 1031);
  assert.equal(second.show, null, "not replaced");
  assert.equal(second.queue.waiting.length, 1);
  const ended = lineEnded(second.queue, 6000);
  assert.equal(ended.show?.text, "Back online.");
  const done = lineEnded(ended.queue, 9000);
  assert.equal(done.show, null);
  assert.deepEqual(done.queue, EMPTY_QUEUE);
});

test("M7: three notices within 62 ms are three lines in order", () => {
  let queue = EMPTY_QUEUE;
  const shown: string[] = [];
  for (const [i, at] of [0, 31, 62].entries()) {
    const offer = offerLine(queue, { text: `n${i}`, ms: 5000 }, at);
    queue = offer.queue;
    if (offer.show) shown.push(offer.show.text);
  }
  let now = 5000;
  for (let guard = 0; guard < 5; guard += 1) {
    const next = lineEnded(queue, now);
    queue = next.queue;
    if (next.show) shown.push(next.show.text);
    now += 5000;
  }
  assert.deepEqual(shown, ["n0", "n1", "n2"]);
});

test("M7: a line that arrives after the first ended shows at once", () => {
  const first = offerLine(EMPTY_QUEUE, { text: "a", ms: 3000 }, 0);
  const ended = lineEnded(first.queue, 3000);
  const later = offerLine(ended.queue, { text: "b", ms: 3000 }, 9000);
  assert.equal(later.show?.text, "b");
});

test("M7: another notice taking the slot lets the waiting lines follow after it", () => {
  const first = offerLine(EMPTY_QUEUE, { text: "a", ms: 5000 }, 0);
  const second = offerLine(first.queue, { text: "b", ms: 3000 }, 10);
  const taken = otherTookSlot(second.queue);
  assert.equal(taken.current, null);
  assert.equal(lineEnded(taken, 20).show?.text, "b");
});

const count = (members: string[], mine: string[], codes: string[]) =>
  syncedDeviceCount({
    mine: new Set(mine),
    codes,
    participants: members.map((m, i) => ({ member: m, self: i === 0 })),
    settled: true,
  });

test("M5: the header counts devices without the code, for every case", () => {
  assert.equal(count([ME, BR1], [ME, BR1], []), 2);
  assert.equal(count([ME, BR1, CODE], [ME, BR1], [CODE]), 2);
  assert.equal(count([ME, BR1, "r0", "r1", CODE], [ME, BR1, "r0", "r1"], [CODE]), 4);
  assert.equal(count([ME, BR1, OLD_CODE, CODE], [ME, BR1], [OLD_CODE, CODE]), 2);
  assert.equal(count([ME, "zz", CODE], [ME], [CODE]), undefined);
});

test("M5: not settled (offline, receiving, waiting, refused, unswept) or no synced devices gives no header", () => {
  // `specs/yccg-cloud/adrs.md` note 2026-12-17, S7: the session's one state says settled.
  const base = { mine: new Set([ME]), codes: [], participants: [{ member: ME, self: true }] };
  assert.equal(syncedDeviceCount({ ...base, settled: false }), undefined);
  assert.equal(syncedDeviceCount({ ...base, settled: true }), 1);
  assert.equal(syncedDeviceCount({ ...base, mine: new Set(), settled: true }), undefined);
});
