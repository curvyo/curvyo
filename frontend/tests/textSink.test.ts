// The sink's mirror (`lib/textSink.ts`): scalar positions become UTF-16 offsets, and the string
// is written only when it differs.
import assert from "node:assert/strict";
import { test } from "node:test";

import { samePoints, utf16Offset, writeSinkValue } from "../src/lib/textSink.ts";

test("a scalar position is the UTF-16 offset of the characters before it", () => {
  assert.equal(utf16Offset("abc", 0), 0);
  assert.equal(utf16Offset("abc", 2), 2);
  assert.equal(utf16Offset("a😀b", 2), 3);
  assert.equal(utf16Offset("a😀b", 3), 4);
  assert.equal(utf16Offset("a😀b", 9), 4);
  for (const text of ["", "Grüße", "a😀b𝄞c", "éx"]) {
    for (let scalars = 0; scalars <= 7; scalars += 1) {
      assert.equal(utf16Offset(text, scalars), Array.from(text).slice(0, scalars).join("").length);
    }
  }
});

function field(value: string) {
  const writes: string[] = [];
  let held = value;
  let range: [number, number] = [0, 0];
  return {
    writes,
    range: () => range,
    sink: {
      get value() {
        return held;
      },
      set value(next: string) {
        writes.push(next);
        held = next;
      },
      setSelectionRange: (start: number, end: number) => {
        range = [start, end];
      },
    },
  };
}

test("the mirror writes a new string and the selection", () => {
  const f = field("");
  writeSinkValue(f.sink, { text: "a😀b", start: 2, end: 3 });
  assert.deepEqual(f.writes, ["a😀b"]);
  assert.deepEqual(f.range(), [3, 4]);
});

test("the mirror leaves an equal string alone and still sets the selection", () => {
  const f = field("abc");
  writeSinkValue(f.sink, { text: "abc", start: 1, end: 1 });
  assert.deepEqual(f.writes, []);
  assert.deepEqual(f.range(), [1, 1]);
});

test("point lists compare by their points", () => {
  assert.ok(samePoints([], []));
  assert.ok(samePoints([{ x: 1, y: 2 }], [{ x: 1, y: 2 }]));
  assert.ok(!samePoints([{ x: 1, y: 2 }], [{ x: 1, y: 3 }]));
  assert.ok(!samePoints([{ x: 1, y: 2 }], []));
});
