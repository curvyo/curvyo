// `specs/yccg-cloud` c1: the File tab's cloud sections as rules (`ux-notes.md` 18), and New
// workspace's order (answer A4).
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  buildRows,
  compareNames,
  defaultPick,
  downloadCopyOffered,
  firstFree,
  keysStepShown,
  keysStepStays,
  nameProblem,
  newWorkspaceReason,
  pickRows,
  saveToCloud,
  sections,
  summaryJson,
} from "../src/lib/cloudList.ts";
import {
  DELETE_TIMEOUT_MS,
  MAKE_TIMEOUT_MS,
  type MakeDeps,
  NewWorkspaceAttempt,
  type RoomLink,
  type Verdict,
  deleteRoomOf,
} from "../src/lib/newWorkspaceFlow.ts";
import { SWEEP_DELETE_MS, deletionStep, unfinished } from "../src/lib/heldSweepRules.ts";
import { deletionKey, recordsOf } from "../src/lib/workspaceRecords.ts";

const NOT_HERE = "Not on this computer";
const base = {
  held: new Set<string>(),
  ended: new Map<string, string>(),
  openId: "",
  states: new Map(),
  sharedWith: new Map<string, number>(),
  desktop: false,
  notOnThisComputer: NOT_HERE,
  servers: new Map<string, string>(),
  groupServer: "wss://cloud.lan",
};
const ws = (id: string, name: string, extra = {}) => ({ id, name, on: true, left: false, summary: null, ...extra });

test("rows are the group's switched-on workspaces by name, natural and case aside (criterion 45)", () => {
  const rows = buildRows({
    ...base,
    workspaces: [ws("c", "lid 10"), ws("a", "Box job"), ws("b", "Lid 2"), ws("d", "Old", { on: false }), ws("e", "Gone", { left: true })],
  });
  assert.deepEqual(
    rows.map((r) => r.name),
    ["Box job", "Lid 2", "lid 10"],
  );
  assert.ok(compareNames("a", "B") < 0);
  assert.ok(rows.every((r) => r.place === "cloud" && r.openable));
});

test("a row never carries a value the summary lacks (criterion 45c)", () => {
  const [row] = buildRows({ ...base, workspaces: [ws("a", "Box job", { summary: { modified: null, bytes: null, documents: 3 } })] });
  assert.equal(row?.summaryJson, '{"modified":null,"bytes":null,"documents":3}');
  assert.equal(summaryJson(null), "");
  const [bare] = buildRows({ ...base, workspaces: [ws("a", "Box job")] });
  assert.equal(bare?.summaryJson, "");
});

test("the open workspace, a state and a held workspace whose share ended", () => {
  const states = new Map([
    ["a", { text: "Receiving 7 of 20", opens: false }],
    ["b", { text: "Server full, 3 changes waiting", opens: true }],
  ]);
  const rows = buildRows({
    ...base,
    openId: "b",
    states,
    held: new Set(["z"]),
    ended: new Map([["z", "Poster"]]),
    workspaces: [ws("a", "Lid kit"), ws("b", "Box job")],
  });
  const by = Object.fromEntries(rows.map((r) => [r.name, r]));
  assert.equal(by["Lid kit"]?.place, "Receiving 7 of 20");
  assert.equal(by["Lid kit"]?.openable, false, "a press on an arriving row does nothing");
  assert.equal(by["Box job"]?.open, true);
  assert.equal(by["Box job"]?.openable, true);
  assert.equal(by["Poster"]?.place, "device-only");
});

test("a share that ended in a held workspace the group still lists is the group's row (criterion 45a)", () => {
  const rows = buildRows({ ...base, held: new Set(["a"]), ended: new Map([["a", "Box job"]]), workspaces: [ws("a", "Box job")] });
  assert.equal(rows.length, 1);
  assert.equal(rows[0]?.place, "cloud");
});

test("on the desktop a switched-on workspace not held is 'Not on this computer' and does not open (A6)", () => {
  const rows = buildRows({ ...base, desktop: true, held: new Set(["a"]), workspaces: [ws("a", "Here"), ws("b", "There")] });
  const there = rows.find((r) => r.name === "There");
  assert.equal(there?.place, NOT_HERE);
  assert.equal(there?.openable, false);
  assert.equal(rows.find((r) => r.name === "Here")?.openable, true);
});

test("a row lives in its own workspace's cloud, not the group's (criterion 66)", () => {
  const rows = buildRows({
    ...base,
    desktop: true,
    held: new Set(["a", "b"]),
    servers: new Map([["b", "wss://friend.example.org"]]),
    workspaces: [ws("a", "Mine"), ws("b", "Friend's")],
  });
  assert.deepEqual(
    rows.map((r) => [r.name, r.server]),
    [
      ["Friend's", "wss://friend.example.org"],
      ["Mine", "wss://cloud.lan"],
    ],
  );
});

const shown = (a: string) => a.replace("wss://", "");

test("sections: the browser has one, the desktop one per cloud with a row, the group's first (18.1)", () => {
  const input = { desktop: false, groupServer: "wss://cloud.lan", originServer: "", rowServers: [], shown };
  assert.deepEqual(sections(input), [{ server: "wss://cloud.lan", shown: "cloud.lan" }]);
  assert.deepEqual(sections({ ...input, groupServer: "", originServer: "wss://home.lan" }), [{ server: "wss://home.lan", shown: "home.lan" }]);
  assert.deepEqual(sections({ ...input, groupServer: "", originServer: "" }), [], "no cloud configured: no section (criterion 62)");
  const desktop = { ...input, desktop: true, rowServers: ["wss://zeta.example", "wss://cloud.lan", "wss://alpha.example", "wss://cloud.lan"] };
  assert.deepEqual(
    sections(desktop).map((s) => s.shown),
    ["cloud.lan", "alpha.example", "zeta.example"],
  );
  assert.deepEqual(sections({ ...desktop, rowServers: [] }), [], "a desktop section with no row is a heading over nothing");
});

test("New workspace is greyed with the words of its cause, in the notes' order (18.4)", () => {
  const grey = { inGroup: true, cannotStart: "Pair first.", block: "", otherTab: false, otherTabText: "Other tab." };
  assert.equal(newWorkspaceReason(grey), "");
  assert.equal(newWorkspaceReason({ ...grey, inGroup: false, block: "Not connected." }), "Pair first.");
  assert.equal(newWorkspaceReason({ ...grey, otherTab: true, block: "Not connected." }), "Other tab.", "a tab without the device lock makes nothing");
  assert.equal(newWorkspaceReason({ ...grey, block: "Your devices removed each other earlier." }), "Your devices removed each other earlier.");
});

test("Save to cloud: shown for a project outside a workspace, greyed by the causes but not by being offline (18.6)", () => {
  const input = {
    projectOutsideWorkspace: true,
    inGroup: true,
    block: "",
    notConnectedText: "Not connected.",
    pickable: 2,
    browser: true,
    noWorkspaceYet: "Make a workspace with New workspace first.",
    otherTab: false,
    otherTabText: "Other tab.",
  };
  assert.deepEqual(saveToCloud(input), { shown: true, reason: "" });
  assert.deepEqual(saveToCloud({ ...input, projectOutsideWorkspace: false }), { shown: false, reason: "" });
  assert.deepEqual(saveToCloud({ ...input, inGroup: false }), { shown: false, reason: "" }, "no group: not shown");
  assert.deepEqual(saveToCloud({ ...input, block: "Not connected." }), { shown: true, reason: "" }, "offline saves and syncs later");
  assert.deepEqual(saveToCloud({ ...input, block: "Account disabled" }), { shown: true, reason: "Account disabled" });
  assert.deepEqual(saveToCloud({ ...input, pickable: 0 }), { shown: true, reason: input.noWorkspaceYet });
  assert.deepEqual(saveToCloud({ ...input, pickable: 0, browser: false }), { shown: false, reason: "" }, "a desktop section without a held workspace");
  assert.deepEqual(saveToCloud({ ...input, otherTab: true }), { shown: true, reason: "Other tab." });
});

test("the first free name and the field refusals (18.4)", () => {
  assert.equal(firstFree("Untitled", []), "Untitled");
  assert.equal(firstFree("Untitled", ["untitled", "Untitled 2"]), "Untitled 3");
  assert.equal(nameProblem("Enter a name.", true, "Exists."), "Enter a name.");
  assert.equal(nameProblem("", true, "Exists."), "Exists.");
  assert.equal(nameProblem("", false, "Exists."), "");
});

test("the keys step: no other holder, no own backup, once per group (18.5, A7)", () => {
  assert.equal(keysStepShown("no", false, false), true);
  assert.equal(keysStepShown("yes", false, false), false, "a desktop, a code or another browser exists");
  assert.equal(keysStepShown("no", true, false), false, "this browser's passkey backup");
  assert.equal(keysStepShown("no", false, true), false, "never twice for the group");
  assert.equal(keysStepShown("unknown", false, false), false, "it cannot know: not shown, flag stays unset");
  assert.equal(keysStepStays("no", false), true);
  assert.equal(keysStepStays("yes", false), false, "leaves by itself when a holder appears");
  assert.equal(keysStepStays("unknown", true), false);
});

test("Save to cloud preselects the most recently changed workspace that can take a document (18.6)", () => {
  assert.equal(
    defaultPick([
      { id: "a", name: "Old", modified: 10, reason: "" },
      { id: "b", name: "New", modified: 20, reason: "" },
      { id: "c", name: "Newest", modified: 30, reason: "View only" },
    ]),
    "b",
  );
  assert.equal(defaultPick([{ id: "a", name: "A", modified: null, reason: "Receiving 7 of 20" }]), null);
  assert.equal(defaultPick([]), null);
});

test("Download a copy is the browser's, while a cloud document is open (criterion 51)", () => {
  assert.equal(downloadCopyOffered(true, true), true);
  assert.equal(downloadCopyOffered(true, false), false, "a disk file or a new project: Save downloads it");
  assert.equal(downloadCopyOffered(false, true), false);
});

// ---- New workspace's order -------------------------------------------------------------------

function fake(overrides: Partial<MakeDeps> & { verdicts?: Verdict[] } = {}) {
  const log: string[] = [];
  let clock = 0;
  let draws = 0;
  const verdicts = overrides.verdicts ?? ["stored"];
  const deps: MakeDeps = {
    random: (n) => new Uint8Array(n).fill(++draws),
    hex: (b) => Array.from(b, (x) => x.toString(16).padStart(2, "0")).join(""),
    sleep: async (ms) => {
      clock += ms;
    },
    now: () => clock,
    start: async () => void log.push("start"),
    storeKey: async () => {
      log.push("storeKey");
      return true;
    },
    connect: async () => void log.push("connect"),
    verdict: () => {
      log.push("verdict");
      return verdicts.length > 1 ? (verdicts.shift() as Verdict) : (verdicts[0] as Verdict);
    },
    retry: () => void log.push("retry"),
    admitted: () => true,
    commit: async () => {
      log.push("commit");
      return true;
    },
    finish: async () => void log.push("finish"),
    deleteRoom: async () => {
      log.push("deleteRoom");
      return true;
    },
    discard: async (keep) => void log.push(keep ? "discard-keep" : "discard"),
    ...overrides,
  };
  return { deps, log };
}

const steps = (log: string[]) => log.filter((entry) => entry !== "verdict");

test("the steps run in A4's order: key before socket, record after the verdict, the list entry last", async () => {
  const { deps, log } = fake();
  const attempt = new NewWorkspaceAttempt(deps, "Untitled");
  const result = await attempt.run();
  assert.deepEqual(steps(log), ["start", "storeKey", "connect", "commit", "finish"]);
  assert.deepEqual(result, { kind: "made", workspace: attempt.workspace, document: attempt.document });
  assert.equal(attempt.workspace.length, 32);
  assert.notEqual(attempt.workspace, attempt.document);
});

test("the ids are drawn once: a retry reuses the session and the ids, no second start", async () => {
  const { deps, log } = fake({ verdicts: ["cloud-full", "stored"] });
  const attempt = new NewWorkspaceAttempt(deps, "Untitled");
  const id = attempt.workspace;
  assert.deepEqual(await attempt.run(), { kind: "not-made", reason: "cloud-full" });
  assert.deepEqual(steps(log), ["start", "storeKey", "connect"], "nothing is committed or listed after a refusal");
  const second = await attempt.run();
  assert.equal(second.kind, "made");
  assert.deepEqual(steps(log), ["start", "storeKey", "connect", "retry", "commit", "finish"]);
  assert.equal(attempt.workspace, id);
});

test("no answer in 30 s is 'did not answer in time', and 'made' is never said before the verdict", async () => {
  const { deps, log } = fake({ verdicts: ["waiting"] });
  const attempt = new NewWorkspaceAttempt(deps, "Untitled");
  assert.deepEqual(await attempt.run(), { kind: "not-made", reason: "no-answer" });
  assert.ok(!log.includes("commit") && !log.includes("finish"));
  assert.ok(log.filter((e) => e === "verdict").length >= MAKE_TIMEOUT_MS / 100);
});

test("a full browser store is 'not made' and the retry commits again without a second session", async () => {
  let full = true;
  const { deps, log } = fake({
    commit: async () => {
      log.push("commit");
      return !full;
    },
  });
  const attempt = new NewWorkspaceAttempt(deps, "Untitled");
  assert.deepEqual(await attempt.run(), { kind: "not-made", reason: "storage-full" });
  assert.ok(!log.includes("finish"));
  full = false;
  assert.equal((await attempt.run()).kind, "made");
  assert.equal(log.filter((e) => e === "start").length, 1);
});

test("a refused key store stops before the socket opens", async () => {
  const { deps, log } = fake({ storeKey: async () => false });
  assert.deepEqual(await new NewWorkspaceAttempt(deps, "Untitled").run(), { kind: "not-made", reason: "storage-full" });
  assert.ok(!log.includes("connect"));
});

test("login required and a disabled account meanwhile are their own reasons", async () => {
  for (const verdict of ["login-required", "account-disabled", "refused"] as const) {
    const { deps } = fake({ verdicts: [verdict] });
    assert.deepEqual(await new NewWorkspaceAttempt(deps, "U").run(), { kind: "not-made", reason: verdict });
  }
});

test("Cancel after a refusal deletes an admitted room first, then forgets everything", async () => {
  const { deps, log } = fake({ verdicts: ["cloud-full"] });
  const attempt = new NewWorkspaceAttempt(deps, "Untitled");
  await attempt.run();
  await attempt.cancel();
  assert.deepEqual(steps(log).slice(-2), ["deleteRoom", "discard"]);
  const refused = fake({ verdicts: ["login-required"], admitted: () => false });
  const other = new NewWorkspaceAttempt(refused.deps, "Untitled");
  await other.run();
  await other.cancel();
  assert.ok(!refused.log.includes("deleteRoom"), "nothing was admitted: nothing on the server");
  assert.ok(refused.log.includes("discard"));
});

test("Cancel before anything started does nothing, and after Done it leaves the workspace alone", async () => {
  const idle = fake();
  await new NewWorkspaceAttempt(idle.deps, "Untitled").cancel();
  assert.deepEqual(idle.log, []);
  const done = fake();
  const attempt = new NewWorkspaceAttempt(done.deps, "Untitled");
  await attempt.run();
  await attempt.cancel();
  assert.ok(!done.log.includes("deleteRoom") && !done.log.includes("discard"));
});

test("Cancel while making stops the attempt: nothing is written after it, the room goes, then the records", async () => {
  let release: (verdict: Verdict) => void = () => undefined;
  const gate = new Promise<Verdict>((resolve) => {
    release = resolve;
  });
  let verdict: Verdict = "waiting";
  void gate.then((v) => {
    verdict = v;
  });
  const { deps, log } = fake({
    verdict: () => verdict,
    sleep: async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    },
  });
  const attempt = new NewWorkspaceAttempt(deps, "Untitled");
  const running = attempt.run();
  await new Promise((resolve) => setTimeout(resolve, 5));
  const cancelled = attempt.cancel();
  release("stored");
  assert.deepEqual(await running, { kind: "not-made", reason: "refused" });
  assert.equal(await cancelled, "clean");
  assert.deepEqual(steps(log), ["start", "storeKey", "connect", "deleteRoom", "discard"], "no commit and no list entry after Cancel");
});

test("Cancel during a commit in flight waits for it, and its records go with the discard (R2, R3)", async () => {
  let finishCommit: () => void = () => undefined;
  const { deps, log } = fake({
    commit: () =>
      new Promise<boolean>((resolve) => {
        log.push("commit");
        finishCommit = () => {
          log.push("committed");
          resolve(true);
        };
      }),
  });
  const attempt = new NewWorkspaceAttempt(deps, "Untitled");
  const running = attempt.run();
  await new Promise((resolve) => setTimeout(resolve, 0));
  const cancelled = attempt.cancel();
  finishCommit();
  assert.equal((await running).kind, "not-made", "'made' is never said for a cancelled attempt");
  await cancelled;
  assert.deepEqual(steps(log).slice(-4), ["commit", "committed", "deleteRoom", "discard"]);
  assert.ok(!log.includes("finish"));
});

test("a deletion the relay did not confirm keeps the key and marker for the next start (R1)", async () => {
  const { deps, log } = fake({
    verdicts: ["waiting"],
    deleteRoom: async () => {
      log.push("deleteRoom");
      return false;
    },
  });
  const attempt = new NewWorkspaceAttempt(deps, "Untitled");
  await attempt.run();
  assert.equal(await attempt.cancel(), "kept");
  assert.equal(steps(log).at(-1), "discard-keep");
});

test("a start that throws is 'refused' and the next Create starts again (S3)", async () => {
  let fails = 1;
  const { deps, log } = fake({
    start: async () => {
      log.push("start");
      if (fails-- > 0) {
        throw new Error("no device keys");
      }
    },
  });
  const attempt = new NewWorkspaceAttempt(deps, "Untitled");
  assert.deepEqual(await attempt.run(), { kind: "not-made", reason: "refused" });
  assert.ok(!log.includes("storeKey"));
  assert.equal((await attempt.run()).kind, "made");
  assert.equal(log.filter((e) => e === "start").length, 2);
  assert.equal(await new NewWorkspaceAttempt(fake({ start: async () => Promise.reject(new Error("x")) }).deps, "U").cancel(), "clean");
});

function link(script: { connectAfter?: number; deletedAfter?: number; failed?: boolean; refuses?: boolean }) {
  const log: string[] = [];
  let clock = 0;
  let sentAt = -1;
  const room: RoomLink = {
    connected: () => clock >= (script.connectAfter ?? 0),
    reconnect: () => void log.push("reconnect"),
    requestDelete: () => {
      log.push("delete");
      if (script.refuses) {
        return false;
      }
      sentAt = clock;
      return true;
    },
    deleted: () => sentAt >= 0 && script.deletedAfter !== undefined && clock - sentAt >= script.deletedAfter,
    failed: () => sentAt >= 0 && (script.failed ?? false),
  };
  const timer = {
    sleep: async (ms: number) => {
      clock += ms;
    },
    now: () => clock,
  };
  return { room, timer, log };
}

test("Cancel's deletion dials a dropped link again, sends DeleteRoom once and waits for Deleted (R1)", async () => {
  const down = link({ connectAfter: 2_000, deletedAfter: 300 });
  assert.equal(await deleteRoomOf(down.room, down.timer), true);
  assert.deepEqual(down.log, ["reconnect", "delete"]);
  const failed = link({ deletedAfter: undefined, failed: true });
  assert.equal(await deleteRoomOf(failed.room, failed.timer), false);
  const silent = link({ connectAfter: DELETE_TIMEOUT_MS * 2 });
  assert.equal(await deleteRoomOf(silent.room, silent.timer), false, "no answer within the limit is not deleted");
  assert.deepEqual(silent.log, ["reconnect"]);
});

test("Cancel's discard removes every record of the workspace, and keeps only the marker for a pending deletion (R3)", () => {
  const id = "ab".repeat(16);
  const other = "cd".repeat(16);
  const keys = [
    `w|${id}`,
    `${id}|e|Untitled.curvyo`,
    `${id}|i`,
    `${id}|d|0011`,
    `${id}|m|share.json`,
    `${id}|m|keyring.log`,
    `${id}|m|list.loro`,
    `${id}|m|share.ended.json`,
    `w|${other}`,
    `${other}|e|Lid.curvyo`,
    "group",
    deletionKey(id),
  ];
  assert.deepEqual(recordsOf(keys, id, false), keys.slice(0, 8));
  assert.deepEqual(recordsOf(keys, id, true), [`w|${id}`, `${id}|e|Untitled.curvyo`, `${id}|i`, `${id}|d|0011`, `${id}|m|share.ended.json`]);
  assert.equal(deletionKey(id), `p|${id}`);
});

test("at the next start a held workspace the devices list lacks is finished, a switched-off one is not (R4, A4)", () => {
  const held = [
    { id: "made", name: "Box job" },
    { id: "off", name: "Old" },
    { id: "member", name: "Friend's" },
    { id: "running", name: "Lid" },
  ];
  const listed = new Set(["off"]);
  const admin = (id: string) => id !== "member";
  assert.deepEqual(
    unfinished(held, listed, new Set(["running"]), admin).map((w) => w.id),
    ["made"],
    "absent from the list is not 'switched off'; a member only and a running one wait",
  );
});

test("a pending deletion sends DeleteRoom once admitted and is done at Deleted or when no room is left (R1)", () => {
  const look = { state: "", ended: "", sent: false, elapsed: 0 };
  assert.equal(deletionStep(look), "wait");
  assert.equal(deletionStep({ ...look, state: "connected" }), "send");
  assert.equal(deletionStep({ ...look, state: "connected", sent: true }), "wait");
  assert.equal(deletionStep({ ...look, ended: "deleted", sent: true }), "done");
  assert.equal(deletionStep({ ...look, ended: "refused" }), "done", "the relay knows no such room for this device");
  assert.equal(deletionStep({ ...look, elapsed: SWEEP_DELETE_MS }), "later", "kept for the start after");
  assert.equal(deletionStep({ ...look, ended: "removed" }), "later");
});

test("Save to cloud's pick greys a row that cannot take a cloud document, with its reason (R6, 18.6)", () => {
  const rows = buildRows({
    ...base,
    desktop: true,
    held: new Set(["a", "z"]),
    ended: new Map([["z", "Poster"]]),
    states: new Map([["r", { text: "Receiving 7 of 20", opens: false }]]),
    workspaces: [ws("a", "Box job"), ws("b", "There"), ws("r", "Lid kit")],
  });
  const pick = pickRows(rows, "On this device only", () => null, (row) => row.place);
  const by = Object.fromEntries(pick.map((p) => [p.name, p.reason]));
  assert.deepEqual(by, { "Box job": "", There: NOT_HERE, "Lid kit": "Receiving 7 of 20", Poster: "On this device only" });
  assert.equal(defaultPick(pick), "a");
});
