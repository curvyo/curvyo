// `specs/yccg-cloud` c1 fix round 8: R4 (an open outside the switch lets the open workspace go
// before the host moves), N33 (a cancelled New workspace keeps the deletion of a room the relay
// may still make).
import assert from "node:assert/strict";
import { test } from "node:test";

import { OpenTarget } from "../src/lib/openTarget.ts";
import { openOutside } from "../src/lib/openOutside.ts";
import { type MakeDeps, NewWorkspaceAttempt } from "../src/lib/newWorkspaceFlow.ts";

/** The desktop host's stand-in: an unaimed write goes to the workspace open when it runs. */
class Host {
  openId = "K9";
  readonly markers = new Map<string, string>();
  writeMarker(room: string): void {
    this.markers.set(this.openId, room);
  }
}

test("R4 replay through an open outside the switch: K9's queued marker never lands in D1", async () => {
  const host = new Host();
  const target = new OpenTarget();
  const queued: (() => void)[] = [];
  const ticket = target.ticket();
  queued.push(() => {
    if (target.holds(ticket)) {
      host.writeMarker("K9");
    }
  });
  const answer = await openOutside({
    leave: () => target.leave(),
    hold: async () => () => undefined,
    ask: async () => {
      // The picker or a recent row: the host's open workspace moves, then the chain runs.
      host.openId = "D1";
      for (const job of queued.splice(0)) {
        job();
      }
      return "opened";
    },
    failed: "refused",
    adopt: async () => undefined,
  });
  assert.equal(answer, "opened");
  assert.equal(host.markers.get("D1"), undefined, "K9's marker stayed out of D1");
  assert.notEqual(target.ticket(), null, "the next workspace's writes run");
});

test("R4: a refused or failed open ends the let-go and the hold all the same", async () => {
  const target = new OpenTarget();
  let held = 0;
  const answer = await openOutside({
    leave: () => target.leave(),
    hold: async () => {
      held += 1;
      return () => {
        held -= 1;
      };
    },
    ask: async () => {
      throw new Error("host gone");
    },
    failed: "refused",
    adopt: async () => undefined,
  });
  assert.equal(answer, "refused");
  assert.equal(held, 0);
  assert.notEqual(target.ticket(), null);
});

test("N33: Cancel while the relay has not answered the new room keeps its deletion for the next start", async () => {
  const log: string[] = [];
  let clock = 0;
  let draws = 0;
  let cancelNow: (() => void) | null = null;
  const deps: MakeDeps = {
    random: (n) => new Uint8Array(n).fill(++draws),
    hex: (b) => Array.from(b, (x) => x.toString(16).padStart(2, "0")).join(""),
    sleep: async (ms) => {
      clock += ms;
      cancelNow?.();
    },
    now: () => clock,
    start: async () => void log.push("start"),
    storeKey: async () => true,
    connect: async () => void log.push("connect"),
    verdict: () => "waiting",
    retry: () => undefined,
    admitted: () => false,
    commit: async () => true,
    finish: async () => undefined,
    deleteRoom: async () => true,
    discard: async (keep) => void log.push(keep ? "discard-keep" : "discard"),
  };
  const attempt = new NewWorkspaceAttempt(deps, "Untitled");
  let cancelled: Promise<unknown> | null = null;
  cancelNow = () => {
    cancelNow = null;
    cancelled = attempt.cancel();
  };
  await attempt.run();
  assert.equal(await cancelled, "kept");
  assert.equal(log.at(-1), "discard-keep", "the room the relay may still make is deleted at the next start");
});
