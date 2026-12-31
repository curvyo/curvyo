// `specs/0177` slice 1, the page's part: the rows of the Connector pick, what a rebound profile
// keeps, which jobs the close check stops, and where a removed or unpicked machine is said.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { nextSeed } from "../src/lib/connectorDraft.ts";
import { runningJobs } from "../src/lib/connectorJobs.ts";
import { createLinkStore, type LinkHost, sendLinkOf } from "../src/lib/connectorLink.ts";
import { cloudRows, pickedRow } from "../src/lib/connectorPickRows.ts";
import { rowStateKey } from "../src/lib/connectorRowState.ts";
import type { MachineSummary, StatusMessage, TestAnswer } from "../src/lib/connectorText.ts";
import { connectorKey, machineNamed, pickFacts, profilesOn, representative } from "../src/lib/connectorViews.ts";
import { footerNotice } from "../src/lib/machineControls.ts";
import { sendCauseText } from "../src/lib/sendText.ts";

const source = (rel: string) => readFileSync(new URL(`../src/${rel}`, import.meta.url), "utf8");
const fixture = "../../curvyo-connector-core/tests/fixtures/messages/machines_two.json";
const [laser, router]: MachineSummary[] = JSON.parse(readFileSync(new URL(fixture, import.meta.url), "utf8")).machines;
const profile = (id: string, address: string, machineId: string | null) => ({ id, name: id, address, machineId, room: "" });
const status = (name: string) => ({ type: "Status", state: { name }, job: null, position: null, alarm: null }) as unknown as StatusMessage;

/** A store over a connector that answers `answer` to every Test connection. */
function storeOf(answer: () => Partial<TestAnswer>) {
  const host: LinkHost = {
    invoke: async <T,>() => ({ kind: "connected", controllerInfo: null, connectorName: "Shop", machines: [laser, router], ...answer() }) as T,
    listen: async () => () => undefined,
  };
  return createLinkStore(host);
}

test("c17 an enrolled connector that predates several machines says it needs an update", () => {
  assert.equal(rowStateKey("connectorTooOld", "1", () => true, null), "update-word");
  assert.match(source("components/workbench/ConnectorPick.tsx"), /connectorTooOld: "update-word"/);
});

test("c18 c40 profiles of one connector are told apart by their machines, one pairing for all", () => {
  const profiles = [profile("a", "127.0.0.1", laser.id), profile("b", "localhost:7345", null), profile("c", "shop", null)];
  assert.equal(connectorKey(profiles[0]), connectorKey(profiles[1]));
  assert.deepEqual(profilesOn(connectorKey(profiles[0]), profiles).map((p) => p.id), ["a", "b"]);
  assert.deepEqual(pickFacts("b", profiles), { held: null, othersHold: true, usedBy: { [laser.id]: "a" } });
  assert.equal(representative(profiles.slice(0, 2), [laser, router])?.id, "a");
  // The shared pairing is not forgotten from one profile's block.
  assert.match(source("components/workbench/ConnectorGroup.tsx"), /paired\.thisComputer \|\| shared \? null/);
});

test("c20 a rebound profile shows nothing of the machine it left", async () => {
  let heard = status("Running");
  const store = storeOf(() => ({ status: heard }));
  await store.read("a", "shop");
  assert.equal(store.get("a").status?.state.name, "Running");
  store.rebind("a");
  assert.deepEqual([store.get("a").status, store.get("a").held, store.get("a").jobList], [null, null, null]);
  heard = status("Idle");
  await store.read("a", "shop");
  assert.equal(store.get("a").status?.state.name, "Idle");
});

test("c20 c43 closing the app stops every running machine of the local connector and names it", () => {
  const machines = [{ ...laser, state: { name: "Running" } }, { ...router, state: { name: "Paused" } }] as MachineSummary[];
  const jobs = runningJobs({ profileId: "a", address: "127.0.0.1", machines }, null);
  assert.deepEqual(jobs.map((j) => [j.machineId, j.name]), [[laser.id, laser.name], [router.id, router.name]]);
  assert.deepEqual(runningJobs(null, { profileId: "a", address: "x" }), [{ profileId: "a", address: "x", machineId: null, name: null }]);
  assert.match(source("hooks/useLocalJob.ts"), /command: "stop", \.\.\.\(machineId === null \? \{\} : \{ machineId \}\)/);
  assert.equal(machineNamed([laser], laser.id), null, "one machine is never named");
});

test("c21 c41 a removed or unpicked machine is said in the footer and greys Send", async () => {
  for (const [kind, link, text] of [["machineRemoved", "machine_removed", "Machine removed"], ["noMachinePicked", "no_machine", "No machine picked"]] as const) {
    const store = storeOf(() => ({ status: null, machineError: { kind } }));
    store.patch("a", { link: "paired" });
    await store.read("a", "shop");
    assert.equal(sendLinkOf(store.get("a")), link);
    assert.deepEqual(footerNotice(store.get("a"), true), { ...footerNotice(store.get("a"), true), text, failure: kind === "machineRemoved" });
    assert.equal(sendCauseText({ cause: link } as never), text);
  }
  assert.match(source("components/panel/MachineControls.tsx"), /jobOnly=\{controls === "job"\} removed \/>/);
});

test("c44 an enrolled connector with several machines gives one row per machine", () => {
  const rows = cloudRows([{ room: "r1", label: "Laser PC", machines: [laser, router] }, { room: "r2", label: "Old PC", machines: [laser] }]);
  assert.deepEqual(rows.map((r) => r.name), [`Laser PC · ${laser.name}`, `Laser PC · ${router.name}`, "Old PC"]);
  assert.deepEqual(rows.map((r) => pickedRow(r.id)), [{ room: "r1", machine: laser.id }, { room: "r1", machine: router.id }, { room: "r2", machine: null }]);
});

test("c41 a pick starts the form over, the only machine binding itself keeps typed rows", () => {
  const none = { machineId: null, unbound: false, key: 0 };
  assert.equal(nextSeed(none, laser.id, false).key, 0);
  const picking = nextSeed(none, null, true);
  assert.equal(nextSeed(picking, laser.id, false).key, 1);
  assert.equal(nextSeed({ machineId: laser.id, unbound: false, key: 1 }, router.id, false).key, 2);
  // The form of B is never the one read for A: both hooks read again under the new key.
  assert.match(source("hooks/useLocalConnector.ts"), /\[profileId, seedKey, detect\]/);
  assert.match(source("hooks/useConnectorSetup.ts"), /if \(asked !== null && asked !== machineRef\.current\) return;/);
});

test("c43 the close check reads the list of a profile that has its machine, not a stale one", async () => {
  let heard: Partial<TestAnswer> = { status: null, machineError: { kind: "noMachinePicked" } };
  const store = storeOf(() => heard);
  store.acquire("unpicked", "shop", false);
  store.acquire("watched", "shop", false);
  await store.read("unpicked", "shop");
  heard = { status: status("Idle") };
  await store.read("watched", "shop");
  assert.equal(store.localMachines(() => true)?.profileId, "watched");
});
