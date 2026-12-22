// `specs/yccg-cloud` c1 fix round 5 (UX pass 5): N19 (what a row press opens), N20 (writes queued
// for the workspace that was open never land in the next one; a foreign marker is recognised),
// R3 (a tab without the device lock draws the saved group, greyed).
import assert from "node:assert/strict";
import { test } from "node:test";

import { OpenTarget } from "../src/lib/openTarget.ts";
import { foreignMarker, markerRoomOf } from "../src/lib/workspaceResume.ts";
import { documentToOpen } from "../src/lib/workspaceSwitch.ts";
import { tabGroupView } from "../src/lib/restoreSteps.ts";
import { inDeviceGroup, lockedRowReason, newWorkspaceReason } from "../src/lib/cloudList.ts";

const marker = (room: string) => Array.from(new TextEncoder().encode(JSON.stringify({ server: "wss://cloud.lan", room })));

/** The browser host's stand-in: an unaimed write goes to the workspace open when it runs. */
class Host {
  openId = "K9";
  readonly markers = new Map<string, string>();
  readonly indexes = new Map<string, string[]>();
  writeMarker(room: string): void {
    this.markers.set(this.openId, room);
  }
  writeIndex(documents: string[]): void {
    this.indexes.set(this.openId, documents);
  }
}

/** One write chain as the open session's (`writingRef`): queued now, run later. */
class Chain {
  private jobs: (() => void)[] = [];
  queue(job: () => void): void {
    this.jobs.push(job);
  }
  run(): void {
    for (const job of this.jobs.splice(0)) {
      job();
    }
  }
}

test("N20 replay: a save in flight, then a row press: K9's marker and index never land in D1", () => {
  // Before the fix: the pump took K9's marker and queued its write behind the save; the press
  // opened D1 (the host's open workspace moved); the write ran and named K9's room in D1.
  const host = new Host();
  const chain = new Chain();
  const naive = new Chain();
  naive.queue(() => host.writeMarker("K9"));
  naive.queue(() => host.writeIndex([]));
  host.openId = "D1";
  naive.run();
  assert.equal(host.markers.get("D1"), "K9", "the replay shows the old fault");

  // With the open workspace's tickets.
  const fixed = new Host();
  const target = new OpenTarget();
  const ticket = target.ticket();
  chain.queue(() => target.holds(ticket) && fixed.writeMarker("K9"));
  chain.queue(() => target.holds(ticket) && fixed.writeIndex([]));
  const done = target.leave();
  fixed.openId = "D1";
  assert.equal(target.ticket(), null, "nothing is queued while the open workspace is let go");
  chain.run();
  done();
  assert.equal(fixed.markers.get("D1"), undefined);
  assert.equal(fixed.indexes.get("D1"), undefined);
  // The next workspace's own writes run.
  const next = target.ticket();
  chain.queue(() => target.holds(next) && fixed.writeMarker("D1"));
  chain.run();
  assert.equal(fixed.markers.get("D1"), "D1");
});

test("N20: a ticket of a workspace that was left stays void when the next one opens", () => {
  const target = new OpenTarget();
  const first = target.ticket();
  const done = target.leave();
  assert.equal(target.holds(first), false);
  done();
  done();
  assert.equal(target.holds(first), false, "an old ticket never holds again");
  assert.equal(target.holds(target.ticket()), true);
  assert.equal(target.holds(null), false);
});

test("N20: a browser workspace's marker that names another room is foreign", () => {
  assert.equal(markerRoomOf(marker("11136ed1")), "11136ed1");
  assert.equal(markerRoomOf([1, 2, 3]), "");
  assert.equal(foreignMarker(markerRoomOf(marker("11136ed1")), "f0d0388b"), true, "D1 holding K9's marker");
  assert.equal(foreignMarker(markerRoomOf(marker("f0d0388b")), "f0d0388b"), false);
  assert.equal(foreignMarker("", "f0d0388b"), false, "no room: nothing to judge");
  assert.equal(foreignMarker("f0d0388b", ""), false, "opened another way: no id to judge by");
});

test("N19: a row press opens the most recently changed document, never an empty project", () => {
  const entries = [
    { path: ["Untitled.curvyo"], kind: "document", modified: 100 },
    { path: ["Sides"], kind: "folder", modified: 500 },
    { path: ["Sides", "Left.curvyo"], kind: "document", modified: 300 },
    { path: ["Q20.curvyo"], kind: "document", modified: 300 },
  ];
  assert.deepEqual(documentToOpen(entries), ["Q20.curvyo"], "the later one; equals by path");
  assert.deepEqual(documentToOpen(entries.slice(0, 1)), ["Untitled.curvyo"]);
  assert.equal(documentToOpen([{ path: ["Sides"], kind: "folder", modified: 1 }]), null);
  assert.equal(documentToOpen([]), null);
});

test("R3: a tab without the device lock draws the saved group, its rows greyed", () => {
  const live = { rows: ["A"] };
  const saved = { rows: ["A", "W1"] };
  assert.equal(tabGroupView("other", null, saved), saved, "the second tab shows the group");
  assert.equal(tabGroupView("mine", null, saved), null, "the device tab draws only its live group");
  assert.equal(tabGroupView("mine", live, saved), live);
  assert.equal(tabGroupView("pending", null, saved), null);
  // In the File tab it counts as in the group, so New workspace says the other-tab words.
  const inGroup = inDeviceGroup({ groupServer: "wss://cloud.lan", live: false, otherTab: true, drawn: true });
  assert.equal(inGroup, true);
  assert.equal(inDeviceGroup({ groupServer: "wss://cloud.lan", live: false, otherTab: false, drawn: true }), false);
  const reason = newWorkspaceReason({ inGroup, cannotStart: "Pair first.", block: "", otherTab: true, otherTabText: "Other tab." });
  assert.equal(reason, "Other tab.", "not the pairing words");
  assert.equal(lockedRowReason({ place: "cloud" }, "Other tab."), "Other tab.");
});
