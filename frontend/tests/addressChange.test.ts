// "Change address..." writes nothing unless the room probe says same cloud (ADR 7xv5 decision 4,
// criterion 128), and sends nothing to the old plain address.

import assert from "node:assert/strict";
import { test } from "node:test";

import { type ChangeSteps, changeAddress } from "../src/lib/addressChange.ts";
import type { ProbeResult } from "../src/lib/roomProbe.ts";

const OLD = "ws://192.168.1.20:8787";

/** Steps that record every call; `probe` answers `proof`. */
function rig(proof: ProbeResult | "no-room", commit: ChangeSteps["commit"] | null = null) {
  const calls: string[] = [];
  const steps: ChangeSteps = {
    old: OLD,
    normalize: (text) => (text.includes(" ") ? "" : text.includes("://") ? text : `wss://${text}:443`),
    refusal: (address) => (address.startsWith("ws://") ? "Not encrypted" : ""),
    probe: async (address) => {
      calls.push(`probe ${address}`);
      return proof;
    },
    commit:
      commit ??
      (async (address) => {
        calls.push(`commit ${address}`);
        return { ok: true };
      }),
  };
  return { calls, steps };
}

const never = new AbortController().signal;

test("same cloud: probed first, then rewritten", async () => {
  const { calls, steps } = rig("same-cloud");
  assert.deepEqual(await changeAddress("cloud.lan", steps, never), { kind: "done" });
  assert.deepEqual(calls, ["probe wss://cloud.lan:443", "commit wss://cloud.lan:443"]);
});

test("no stored keyring in Used by: no probe verdict is needed, the rewrite goes ahead", async () => {
  const { calls, steps } = rig("no-room");
  assert.deepEqual(await changeAddress("cloud.lan", steps, never), { kind: "done" });
  assert.deepEqual(calls, ["probe wss://cloud.lan:443", "commit wss://cloud.lan:443"]);
});

test("every other verdict writes nothing", async () => {
  const cases: [ProbeResult, string][] = [
    ["not-held", "not-held"],
    ["removed", "removed"],
    ["not-curvyo", "not-curvyo"],
    ["timed-out", "timed-out"],
    ["unanswered", "unreachable"],
    ["refused", "unreachable"],
  ];
  for (const [proof, problem] of cases) {
    const { calls, steps } = rig(proof);
    const outcome = await changeAddress("cloud.lan", steps, never);
    assert.deepEqual(outcome, { kind: "problem", problem, address: "wss://cloud.lan:443", what: "" }, proof);
    assert.deepEqual(calls, ["probe wss://cloud.lan:443"], `${proof}: nothing committed`);
  }
});

test("a typed plain address, the old address and bad text never reach a probe or a socket", async () => {
  for (const [typed, problem] of [
    ["", "empty"],
    ["   ", "empty"],
    ["a b", "not-an-address"],
    ["ws://192.168.1.30:8787", "plain"],
    [OLD, "plain"],
  ] as const) {
    const { calls, steps } = rig("same-cloud");
    const outcome = await changeAddress(typed, steps, never);
    assert.equal(outcome.kind === "problem" && outcome.problem, problem, typed);
    assert.deepEqual(calls, [], `${typed}: no probe, no write`);
  }
});

test("Cancel during the probe writes nothing", async () => {
  const controller = new AbortController();
  const { calls, steps } = rig("same-cloud");
  steps.probe = async (address, signal) => {
    calls.push(`probe ${address}`);
    controller.abort();
    return signal.aborted ? "cancelled" : "same-cloud";
  };
  assert.deepEqual(await changeAddress("cloud.lan", steps, controller.signal), { kind: "cancelled" });
  assert.deepEqual(calls, ["probe wss://cloud.lan:443"]);
});

test("a write the host refuses names what failed and is reported, not hidden", async () => {
  const { steps } = rig("same-cloud", async () => ({ ok: false, what: "Box job" }));
  assert.deepEqual(await changeAddress("cloud.lan", steps, never), {
    kind: "problem",
    problem: "write-refused",
    address: "wss://cloud.lan:443",
    what: "Box job",
  });
});
