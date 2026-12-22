// Acceptance tests of `specs/yccg-cloud` c1 for the rules the File tab decides in
// `frontend/src/lib/cloudList.ts` and `frontend/src/lib/newWorkspaceFlow.ts`: criteria 44 (a, e),
// 45 (a, c), 51 (c), 60, 62, 66. Written from the specification before the production code was
// read; the function names come from the modules' exports. Runs against: the pure rules and the
// New workspace attempt with injected effects (no server, no browser, no wasm).
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  buildRows,
  downloadCopyOffered,
  keysStepShown,
  keysStepStays,
  newWorkspaceReason,
  saveToCloud,
  sections,
  summaryJson,
} from "../src/lib/cloudList.ts";
import { MAKE_TIMEOUT_MS, NewWorkspaceAttempt } from "../src/lib/newWorkspaceFlow.ts";

const EMPTY_ROWS = {
  workspaces: [],
  held: new Set<string>(),
  ended: new Map<string, string>(),
  openId: "",
  states: new Map(),
  sharedWith: new Map<string, number>(),
  desktop: false,
  notOnThisComputer: "Not on this computer",
  servers: new Map<string, string>(),
  groupServer: "wss://a.lan/",
};

// Criterion 62: no cloud configured, the browser has no section, no list, no New workspace step.
test("c1_62 with no cloud configured the browser has no section at all", () => {
  const none = sections({ desktop: false, groupServer: "", originServer: "", rowServers: [], shown: (s) => s });
  assert.deepEqual(none, []);
});

// Criterion 66: a browser on a cloud's own origin shows only that cloud's section.
test("c1_66 a browser shows one section, the origin's cloud, and nothing of another cloud", () => {
  const one = sections({
    desktop: false,
    groupServer: "",
    originServer: "https://a.lan/",
    rowServers: ["wss://b.test/"],
    shown: (s) => s,
  });
  assert.equal(one.length, 1);
  assert.equal(one[0]?.server, "https://a.lan/");
});

// Criterion 66: a desktop shows two clouds as two sections, the group's first; never one merged list.
test("c1_66 a desktop shows each cloud as its own section, the group's cloud first", () => {
  const two = sections({
    desktop: true,
    groupServer: "wss://a.lan/",
    originServer: "",
    rowServers: ["wss://b.test/", "wss://a.lan/", "wss://a.lan/"],
    shown: (s) => s,
  });
  assert.equal(two.length, 2, JSON.stringify(two));
  assert.equal(two[0]?.server, "wss://a.lan/");
  assert.equal(two[1]?.server, "wss://b.test/");
});

// Criterion 66: a row with no cloud address makes no section on the desktop.
test("c1_66 an empty server address makes no section on the desktop", () => {
  const none = sections({ desktop: true, groupServer: "", originServer: "", rowServers: [""], shown: (s) => s });
  assert.deepEqual(none, []);
});

// Criterion 44 a: a browser in no device group is refused with today's words, nothing else added.
test("c1_44a a browser outside a device group is refused with the pairing words", () => {
  const words = "Pair this device from a desktop device first.";
  const reason = newWorkspaceReason({ inGroup: false, cannotStart: words, block: "", otherTab: false, otherTabText: "" });
  assert.equal(reason, words);
});

// Criterion 44: inside a group New workspace runs when nothing blocks it, and names the block otherwise.
test("c1_44 inside a group New workspace is free, or greyed with the block's reason", () => {
  const free = newWorkspaceReason({ inGroup: true, cannotStart: "", block: "", otherTab: false, otherTabText: "" });
  assert.equal(free, "");
  const blocked = newWorkspaceReason({ inGroup: true, cannotStart: "", block: "Your devices removed each other earlier.", otherTab: false, otherTabText: "" });
  assert.equal(blocked, "Your devices removed each other earlier.");
});

// Criterion 44 e: the keys step shows once, when this browser is the only key holder.
test("c1_44e the keys step shows once, only while no other key holder exists", () => {
  assert.equal(keysStepShown("no", false, false), true);
  assert.equal(keysStepShown("yes", false, false), false);
  assert.equal(keysStepShown("no", false, true), false, "shown again after Not now");
  assert.equal(keysStepShown("no", true, false), false, "shown with a backup of its own");
});

// Criterion 44 e: the keys step leaves by itself when another key holder appears.
test("c1_44e the keys step leaves when another key holder appears", () => {
  assert.equal(keysStepStays("yes", false), false);
  assert.equal(keysStepStays("no", false), true);
  assert.equal(keysStepStays("no", true), false);
});

// Criterion 51 c: "Download a copy" is offered for a cloud document open in the browser only.
test("c1_51c Download a copy is offered only in the browser with a workspace document open", () => {
  assert.equal(downloadCopyOffered(true, true), true);
  assert.equal(downloadCopyOffered(true, false), false);
  assert.equal(downloadCopyOffered(false, true), false);
});

// Criterion 60: Save to cloud is a choice for a document opened from disk, offered on the desktop
// when a workspace can take it.
test("c1_60 Save to cloud is offered for a disk file on the desktop when a workspace can take it", () => {
  const shown = saveToCloud({
    projectOutsideWorkspace: true,
    inGroup: true,
    block: "",
    notConnectedText: "",
    pickable: 1,
    browser: false,
    noWorkspaceYet: "",
    otherTab: false,
    otherTabText: "",
  });
  assert.deepEqual(shown, { shown: true, reason: "" });
});

// Criterion 60: a document that is already a workspace document has no Save to cloud entry.
test("c1_60 a document of a workspace has no Save to cloud entry", () => {
  const shown = saveToCloud({
    projectOutsideWorkspace: false,
    inGroup: true,
    block: "",
    notConnectedText: "",
    pickable: 1,
    browser: false,
    noWorkspaceYet: "",
    otherTab: false,
    otherTabText: "",
  });
  assert.equal(shown.shown, false);
});

// Criterion 45 a: a switched-on workspace the device holds is a row "in the cloud" in its cloud's
// section, with the group's cloud as its server.
test("c1_45a a switched-on workspace held here is a cloud row of the group's cloud", () => {
  const rows = buildRows({
    ...EMPTY_ROWS,
    workspaces: [{ id: "w1", name: "Box job", on: true, left: false, summary: null }],
    held: new Set(["w1"]),
  });
  assert.equal(rows.length, 1, JSON.stringify(rows));
  assert.equal(rows[0]?.name, "Box job");
  assert.equal(rows[0]?.place, "cloud");
  assert.equal(rows[0]?.server, "wss://a.lan/");
});

// Criterion 45 c: a workspace nobody has saved has no summary JSON value at all and no zero.
test("c1_45c a summary with no values gives no zero in the row's summary", () => {
  assert.equal(summaryJson(null), "");
  const json = summaryJson({ modified: null, bytes: null, documents: null });
  assert.doesNotMatch(json, /:\s*0\b/, json);
});
