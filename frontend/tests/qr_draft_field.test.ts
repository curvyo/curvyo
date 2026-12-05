// Run with `npm test`. The review of PR #574 (`specs/0170-qr-studio`): a text field keeps a local draft,
// regenerates nothing per key, and writes on blur, Enter and a pause of 400 ms; the text it holds is
// never lost to a stored value that follows it. The idle timer and the write rule are pure, here.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { type Clock, IdleCommit, TYPING_IDLE_MS, draftToWrite } from "../src/lib/draftIdle.ts";
import { textRefusalText } from "../src/lib/textText.ts";

/** A clock the test moves by hand. */
class FakeClock implements Clock {
  now = 0;
  private next = 1;
  private timers = new Map<number, { at: number; run: () => void }>();
  set(run: () => void, ms: number): unknown {
    const id = this.next++;
    this.timers.set(id, { at: this.now + ms, run });
    return id;
  }
  clear(handle: unknown): void {
    this.timers.delete(handle as number);
  }
  advance(ms: number): void {
    this.now += ms;
    for (const [id, timer] of [...this.timers]) {
      if (timer.at <= this.now) {
        this.timers.delete(id);
        timer.run();
      }
    }
  }
}

test("the pause is 400 ms and every keystroke pushes the write back", () => {
  assert.equal(TYPING_IDLE_MS, 400);
  const clock = new FakeClock();
  const idle = new IdleCommit(clock);
  const writes: string[] = [];
  let text = "";
  const type = (next: string) => {
    text = next;
    idle.schedule(() => writes.push(text));
  };
  type("M");
  clock.advance(300);
  type("Ma");
  clock.advance(300);
  assert.deepEqual(writes, [], "typing regenerates nothing per key");
  clock.advance(100);
  assert.deepEqual(writes, ["Ma"], "one write after the pause");
  clock.advance(1000);
  assert.deepEqual(writes, ["Ma"]);
});

test("cancel drops a waiting write (Escape, or the field left and written)", () => {
  const clock = new FakeClock();
  const idle = new IdleCommit(clock);
  let writes = 0;
  idle.schedule(() => writes++);
  assert.equal(idle.pending, true);
  idle.cancel();
  assert.equal(idle.pending, false);
  clock.advance(1000);
  assert.equal(writes, 0);
});

test("a draft is written when it differs from what is stored, valid or not", () => {
  assert.equal(draftToWrite("Maria", ""), "Maria");
  assert.equal(draftToWrite("", ""), null);
  assert.equal(draftToWrite("not a date", "not a date"), null);
  // The cleared field of an invalid form still writes: the maker emptied it.
  assert.equal(draftToWrite("", "Maria"), "");
});

test("no text field of the QR panel previews per key and each uses the draft hook", () => {
  const src = (name: string) => readFileSync(new URL(`../src/components/panel/${name}`, import.meta.url), "utf8");
  for (const file of ["GeneratorTextField.tsx", "QrEntriesRow.tsx", "QrEncodedContent.tsx"]) {
    assert.ok(!/api\.preview\(/.test(src(file)), `${file} previews per key`);
  }
  assert.ok(!/api\.preview\(/.test(src("QrSeriesGroups.tsx")));
  for (const file of ["GeneratorTextField.tsx", "QrEntriesRow.tsx", "QrSeriesGroups.tsx", "GeneratorBlock.tsx"]) {
    assert.ok(src(file).includes("useDraftField("), `${file} keeps a draft`);
  }
});

test("the series refusal of Object to path is shown as the session worded it", () => {
  assert.equal(
    textRefusalText({ kind: "series_refused", face: "2 rows cannot be encoded: 17, 233. Fix or remove them." }),
    "2 rows cannot be encoded: 17, 233. Fix or remove them.",
  );
  assert.equal(textRefusalText({ kind: "series_refused", face: "" }), null);
});
