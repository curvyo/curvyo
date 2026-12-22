// The workspace switch as one state machine (`specs/yccg-cloud` c1 fix round 4, UX pass 4 N12, N14,
// N18): the failing runs of UX passes 3 and 4 replayed as event sequences, then a randomized walk
// over event orders that checks the rules after every step.

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  type Effect,
  type Place,
  type SwitchEvent,
  type SwitchState,
  initialSwitch,
  switchStep,
  switchView,
} from "../src/lib/workspaceSwitch.ts";

/** A machine with its trace. */
class Run {
  state: SwitchState = initialSwitch();
  effects: Effect[] = [];
  send(...events: SwitchEvent[]): Effect[] {
    const out: Effect[] = [];
    for (const event of events) {
      const step = switchStep(this.state, event);
      this.state = step.state;
      out.push(...step.effects);
    }
    this.effects.push(...out);
    return out;
  }
  count(kind: Effect["kind"]): number {
    return this.effects.filter((e) => e.kind === kind).length;
  }
  opens(): Extract<Effect, { kind: "open" }>[] {
    return this.effects.filter((e): e is Extract<Effect, { kind: "open" }> => e.kind === "open");
  }
  binds(): Place[] {
    return this.effects.filter((e): e is Extract<Effect, { kind: "bind" }> => e.kind === "bind").map((e) => e.place);
  }
}

const at = (id: string, path: string[] | null = ["Untitled.curvyo"]): Place => ({ id, path });

/** A run bound to workspace `id` with its document open, clean. */
function boundTo(id: string): Run {
  const run = new Run();
  run.send({ kind: "press", place: at(id), ticket: 1, dirty: false });
  run.send({ kind: "opened", place: at(id) });
  run.effects = [];
  return run;
}

test("K3, K7, K10: New workspace, Save answered, Ctrl+S twice during the making: the new workspace is bound", () => {
  const run = boundTo("K2");
  run.send({ kind: "dirtied" });
  assert.deepEqual(run.send({ kind: "make", ticket: 2, dirty: true }), [{ kind: "ask", ticket: 2 }]);
  // The check's Save, then its answer.
  run.send({ kind: "save-started" }, { kind: "save-done", ok: true }, { kind: "answer", how: "save" });
  assert.equal(run.count("make"), 1);
  // Ctrl+S twice during "Making workspace...": the second one ends after the making.
  run.send({ kind: "dirtied" }, { kind: "save-started" }, { kind: "save-done", ok: true });
  run.send({ kind: "save-started" }, { kind: "made", id: "K3", path: ["Untitled.curvyo"] });
  assert.equal(run.opens().length, 0, "the old project's save ends first");
  run.send({ kind: "save-done", ok: true });
  assert.deepEqual(run.opens(), [{ kind: "open", place: at("K3"), ticket: 2, release: true }]);
  run.send({ kind: "opened", place: at("K3") });
  assert.deepEqual(run.binds(), [at("K3")]);
  assert.equal(run.count("ask"), 1);
  assert.deepEqual(switchView(run.state), { selected: "K3", header: "K3", switching: false });
});

test("N14: New workspace answered Discard asks once; the making opens without a second question", () => {
  const run = boundTo("D2");
  run.send({ kind: "dirtied" }, { kind: "make", ticket: 2, dirty: true }, { kind: "answer", how: "discard" });
  run.send({ kind: "made", id: "D3", path: ["Untitled.curvyo"] });
  assert.equal(run.count("ask"), 1);
  assert.equal(run.opens()[0]?.place.id, "D3");
});

test("N14: Save to cloud never asks, with or without a workspace open", () => {
  for (const run of [new Run(), boundTo("W")]) {
    run.send({ kind: "dirtied" }, { kind: "cloud-save", id: "Lang", ticket: 7 });
    run.send({ kind: "stored", path: ["RauschenL.curvyo"] });
    run.send({ kind: "opened", place: at("Lang", ["RauschenL.curvyo"]) });
    assert.equal(run.count("ask"), 0);
    assert.deepEqual(run.binds(), [at("Lang", ["RauschenL.curvyo"])]);
  }
});

test("N18 (d): Save to cloud into another workspace with Ctrl+S twice opens the picked one", () => {
  const run = boundTo("K4");
  run.send({ kind: "dirtied" }, { kind: "cloud-save", id: "K5", ticket: 3 });
  run.send({ kind: "save-started" }, { kind: "stored", path: ["S3.curvyo"] }, { kind: "save-started" });
  assert.equal(run.opens().length, 0);
  run.send({ kind: "save-done", ok: true });
  assert.deepEqual(
    run.effects.filter((e) => e.kind === "store" || e.kind === "open"),
    [
      { kind: "store", id: "K5", ticket: 3 },
      { kind: "open", place: at("K5", ["S3.curvyo"]), ticket: 3, release: true },
    ],
  );
  run.send({ kind: "opened", place: at("K5", ["S3.curvyo"]) });
  assert.equal(switchView(run.state).selected, "K5");
});

test("N18 (a): a row press right after Ctrl+S waits for the save, then switches", () => {
  const run = boundTo("H5");
  run.send({ kind: "dirtied" }, { kind: "save-started" });
  assert.deepEqual(run.send({ kind: "press", place: at("H6", null), ticket: 6, dirty: true }), []);
  run.send({ kind: "save-done", ok: true });
  assert.equal(run.count("ask"), 0, "saved: no question");
  assert.deepEqual(run.opens(), [{ kind: "open", place: at("H6", null), ticket: 6, release: true }]);
  run.send({ kind: "opened", place: at("H6", null) });
  assert.deepEqual(switchView(run.state), { selected: "H6", header: "H6", switching: false });
});

test("N18 (a): presses during a switch are queued, the latest runs, none is silently dropped", () => {
  const run = boundTo("H5");
  run.send({ kind: "press", place: at("H6", null), ticket: 2, dirty: false });
  run.send({ kind: "press", place: at("H5", null), ticket: 3, dirty: false });
  run.send({ kind: "press", place: at("H7", null), ticket: 4, dirty: false });
  assert.deepEqual(run.effects.filter((e) => e.kind === "settled"), [{ kind: "settled", ticket: 3, ok: false }]);
  run.send({ kind: "opened", place: at("H6", null) });
  assert.deepEqual(run.opens().map((o) => o.place.id), ["H6", "H7"]);
  run.send({ kind: "opened", place: at("H7", null) });
  assert.deepEqual(
    run.effects.filter((e) => e.kind === "settled"),
    [
      { kind: "settled", ticket: 3, ok: false },
      { kind: "settled", ticket: 2, ok: true },
      { kind: "settled", ticket: 4, ok: true },
    ],
  );
});

test("N18 (c): after a reload in the half-switched state the next press binds its workspace", () => {
  const run = boundTo("H5");
  run.send({ kind: "save-started" }, { kind: "press", place: at("H6", null), ticket: 2, dirty: true });
  run.send({ kind: "reload" });
  assert.deepEqual(switchView(run.state), { selected: "", header: "", switching: false });
  run.send({ kind: "press", place: at("H6", null), ticket: 3, dirty: false });
  assert.equal(run.opens().at(-1)?.release, false, "nothing bound after a reload");
  run.send({ kind: "opened", place: at("H6", null) });
  assert.deepEqual(run.binds().at(-1), at("H6", null));
});

test("after Close workspace a press on the workspace that was open opens it again", () => {
  const run = boundTo("A");
  run.send({ kind: "closed" }, { kind: "press", place: at("A"), ticket: 2, dirty: false });
  assert.deepEqual(run.opens(), [{ kind: "open", place: at("A"), ticket: 2, release: false }]);
});

test("the question cancelled ends the switch; the queued press asks again", () => {
  const run = boundTo("A");
  run.send({ kind: "dirtied" }, { kind: "press", place: at("B"), ticket: 2, dirty: true });
  run.send({ kind: "press", place: at("C"), ticket: 3, dirty: true }, { kind: "answer", how: "cancel" });
  assert.deepEqual(
    run.effects.filter((e) => e.kind === "ask" || e.kind === "settled"),
    [
      { kind: "ask", ticket: 2 },
      { kind: "settled", ticket: 2, ok: false },
      { kind: "ask", ticket: 3 },
    ],
  );
});

test("a Ctrl+S while the question shows: the question stays until it is answered, once", () => {
  const run = boundTo("A");
  run.send({ kind: "dirtied" }, { kind: "press", place: at("B"), ticket: 2, dirty: true });
  run.send({ kind: "save-started" }, { kind: "save-done", ok: true });
  assert.equal(run.opens().length, 0);
  run.send({ kind: "answer", how: "discard" });
  assert.equal(run.count("ask"), 1);
  assert.equal(run.opens()[0]?.place.id, "B");
});

test("edits after the answer Save are saved once more before the release (Proposal)", () => {
  const run = boundTo("A");
  run.send({ kind: "dirtied" }, { kind: "make", ticket: 2, dirty: true });
  run.send({ kind: "save-started" }, { kind: "save-done", ok: true }, { kind: "answer", how: "save" });
  run.send({ kind: "dirtied" }, { kind: "made", id: "B", path: ["Untitled.curvyo"] });
  assert.deepEqual(run.effects.at(-1), { kind: "save" });
  run.send({ kind: "save-started" }, { kind: "save-done", ok: false });
  assert.equal(run.opens().length, 1, "a failed save does not hold the switch for good");
});

// ---- the randomized walk ----------------------------------------------------------------------

/** A small seeded generator (mulberry32). */
function random(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const IDS = ["A", "B", "C"];

/** The events the page and the user could send in `state` (a save does not start while another
 * runs or while the gate is held by an open). */
function possible(state: SwitchState, rnd: () => number, ticket: number, dirty: boolean): SwitchEvent[] {
  const id = IDS[Math.floor(rnd() * IDS.length)] ?? "A";
  const events: SwitchEvent[] = [
    { kind: "press", place: at(id, rnd() < 0.5 ? null : [`${id}.curvyo`]), ticket, dirty },
    { kind: "make", ticket, dirty },
    { kind: "cloud-save", id, ticket },
    { kind: "dirtied" },
  ];
  const step = state.step;
  const gateHeld = step.kind === "opening" && step.started;
  if (!state.saving && !gateHeld) {
    events.push({ kind: "save-started" });
  }
  if (state.saving) {
    events.push({ kind: "save-done", ok: rnd() < 0.8 });
  }
  if (step.kind === "asking") {
    events.push({ kind: "answer", how: (["save", "discard", "cancel"] as const)[Math.floor(rnd() * 3)] ?? "discard" });
  }
  if (step.kind === "making") {
    events.push({ kind: "made", id: `N${ticket}`, path: ["Untitled.curvyo"] }, { kind: "make-failed" });
  }
  if (step.kind === "storing") {
    events.push({ kind: "stored", path: [`S${ticket}.curvyo`] }, { kind: "store-failed" });
  }
  if (gateHeld) {
    events.push({ kind: "opened", place: step.place }, { kind: "open-failed", released: rnd() < 0.5 });
  }
  if (rnd() < 0.02) {
    events.push({ kind: "reload" });
  }
  return events;
}

test("a randomized walk over event orders keeps every rule", () => {
  for (let seed = 1; seed <= 400; seed += 1) {
    const rnd = random(seed);
    let state = initialSwitch();
    let ticket = 100;
    let dirty = false;
    const issued = new Set<number>();
    const settled = new Map<number, number>();
    const cloudTarget = new Map<number, string>();
    let openOut: Extract<Effect, { kind: "open" }> | null = null;
    /** The switches the question was asked for. */
    const asked = new Set<number>();
    let lastBind: Place | null = null;
    for (let n = 0; n < 60; n += 1) {
      const events = possible(state, rnd, ticket, dirty);
      const event = events[Math.floor(rnd() * events.length)] ?? { kind: "dirtied" };
      const before = state;
      if (event.kind === "press" || event.kind === "make" || event.kind === "cloud-save") {
        issued.add(event.ticket);
        ticket += 1;
        if (event.kind === "cloud-save") {
          cloudTarget.set(event.ticket, event.id);
        }
      }
      if (event.kind === "dirtied") {
        dirty = true;
      }
      if (event.kind === "save-done" && event.ok) {
        dirty = false;
      }
      if (event.kind === "reload") {
        // A new page: what was waiting is gone with it.
        issued.clear();
        settled.clear();
        openOut = null;
        lastBind = null;
        dirty = false;
      }
      const result = switchStep(state, event);
      state = result.state;
      const where = `seed ${seed} step ${n} ${JSON.stringify(event)}`;
      for (const effect of result.effects) {
        switch (effect.kind) {
          case "ask":
            assert.equal(before.answered?.project === before.project && state.project === before.project, false, `ask after an answer: ${where}`);
            assert.equal(dirty, true, `ask about a saved project: ${where}`);
            assert.equal(asked.has(effect.ticket), false, `second ask in one switch: ${where}`);
            asked.add(effect.ticket);
            break;
          case "open":
            assert.equal(openOut, null, `two opens at once: ${where}`);
            assert.equal(state.saving, false, `open while a save runs: ${where}`);
            if (cloudTarget.has(effect.ticket)) {
              assert.equal(effect.place.id, cloudTarget.get(effect.ticket), `Save to cloud opened another workspace: ${where}`);
            }
            openOut = effect;
            break;
          case "bind":
            assert.ok(openOut, `bind without an open: ${where}`);
            assert.equal(effect.place.id, openOut?.place.id, `bound another workspace than opened: ${where}`);
            lastBind = effect.place;
            break;
          case "settled":
          case "refused":
            assert.ok(issued.has(effect.ticket), `unknown ticket: ${where}`);
            settled.set(effect.ticket, (settled.get(effect.ticket) ?? 0) + 1);
            if (effect.kind === "settled" && openOut?.ticket === effect.ticket) {
              openOut = null;
            }
            break;
          default:
            break;
        }
      }
      if (event.kind === "opened" || (event.kind === "open-failed" && event.released)) {
        dirty = false;
      }
      if (event.kind === "answer" && event.how === "save") {
        dirty = false;
      }
      const view = switchView(state);
      assert.equal(view.selected, view.header, where);
      assert.equal(view.selected, state.bound?.id ?? "", where);
      if (state.bound) {
        assert.deepEqual(lastBind, state.bound, `the session is not bound to the header's workspace: ${where}`);
      }
    }
    // Drive to the end: every caller learns its outcome exactly once.
    for (let n = 0; n < 50 && (state.step.kind !== "idle" || state.queued || state.saving); n += 1) {
      const step = state.step;
      const event: SwitchEvent = state.saving
        ? { kind: "save-done", ok: true }
        : step.kind === "asking"
          ? { kind: "answer", how: "discard" }
          : step.kind === "making"
            ? { kind: "made", id: "Z", path: ["Untitled.curvyo"] }
            : step.kind === "storing"
              ? { kind: "stored", path: ["Z.curvyo"] }
              : step.kind === "opening" && step.started
                ? { kind: "opened", place: step.place }
                : step.kind === "opening"
                  ? { kind: "save-started" }
                  : { kind: "dirtied" };
      const result = switchStep(state, event);
      state = result.state;
      for (const effect of result.effects) {
        if (effect.kind === "settled" || effect.kind === "refused") {
          settled.set(effect.ticket, (settled.get(effect.ticket) ?? 0) + 1);
        }
      }
    }
    assert.equal(state.step.kind, "idle", `seed ${seed} did not settle`);
    for (const t of issued) {
      assert.equal(settled.get(t), 1, `seed ${seed}: ticket ${t} settled ${settled.get(t) ?? 0} times`);
    }
  }
});
