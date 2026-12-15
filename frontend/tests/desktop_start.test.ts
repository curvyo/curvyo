// b3 UX second pass: the desktop's account start waits for the wasm module, never throws a text
// into a render, keeps a held place on the desktop, and tells a voluntary sign-out from an ended session.

import assert from "node:assert/strict";
import { test } from "node:test";

import { afterReady, endedElsewhere, originStart, safeText } from "../src/lib/desktopStart.ts";
import { RelayCredentials } from "../src/lib/relayCredential.ts";

const ME_IN = { signedIn: true } as never;
const ME_OUT = { signedIn: false } as never;

test("an answer that comes before the module is ready is not used before it is", async () => {
  const log: string[] = [];
  const ready = () =>
    new Promise<void>((resolve) =>
      setTimeout(() => {
        log.push("ready");
        resolve();
      }, 10),
    );
  const answer = Promise.resolve("me").then((value) => {
    log.push("answer");
    return value;
  });
  const got = await afterReady(ready, answer);
  log.push("used");
  assert.equal(got, "me");
  assert.deepEqual(log, ["answer", "ready", "used"]);
});

test("a module that never becomes ready is no answer", async () => {
  assert.equal(await afterReady(() => Promise.reject(new Error("wasm")), Promise.resolve("me")), null);
});

test("a text call that throws gives the fallback", () => {
  assert.equal(
    safeText(() => {
      throw new TypeError("__wbindgen_free");
    }),
    "",
  );
  assert.equal(safeText(() => "Ada"), "Ada");
});

test("only a session that ended on its own counts as ended", () => {
  assert.equal(endedElsewhere(ME_IN, ME_OUT, false), true);
  assert.equal(endedElsewhere(ME_IN, ME_OUT, true), false, "Sign out is the person's own act");
  assert.equal(endedElsewhere(null, ME_OUT, false), false);
  assert.equal(endedElsewhere(ME_OUT, ME_OUT, false), false);
});

test("the desktop leaves its place to the Account block, so the first dial still waits", async () => {
  assert.equal(originStart(true, true), "desktop");
  assert.equal(originStart(true, false), "desktop");
  assert.equal(originStart(false, false), "off");
  assert.equal(originStart(false, true), "ask");
  // What the hold needs: a desktop that held a session and whose place nobody ended is not ready.
  const credentials = new RelayCredentials(
    { fetchTicket: async () => ({ kind: "busy" }), desktop: true, hadSession: () => true, onSignedOut: () => undefined },
    50,
  );
  credentials.setGroup("");
  let released = false;
  void credentials.ready().then(() => {
    released = true;
  });
  await new Promise((resolve) => setTimeout(resolve, 10));
  assert.equal(released, false, "waits for the host's answer");
  credentials.setPlace(true, "wss://cloud.lan");
  credentials.setSession(true);
  await new Promise((resolve) => setTimeout(resolve, 5));
  assert.equal(released, true);
});
