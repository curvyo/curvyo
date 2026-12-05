// `specs/0170-qr-studio` slice 4 (criterion 52, ADR 0108 amendment A3): the page's side of the scan
// worker. One test at a time, a newer request ends the running one by terminating the worker, a
// worker that errs is never asked again, and the worker instantiates the same wasm module.

import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { ScanCancelled, ScanRunner, type ScanRequest, type ScanResponse, type ScanWorkerLike } from "../src/lib/scanJobs.ts";

class FakeWorker implements ScanWorkerLike {
  onmessage: ((event: MessageEvent<ScanResponse>) => void) | null = null;
  onerror: ((event: ErrorEvent) => void) | null = null;
  sent: ScanRequest[] = [];
  terminated = false;
  /** Answer `init` at once; a scan waits for `answer`. */
  postMessage(message: ScanRequest): void {
    this.sent.push(message);
    if (message.type === "init") {
      queueMicrotask(() => this.reply({ id: 0, kind: "ready", error: "" }));
    }
  }
  terminate(): void {
    this.terminated = true;
  }
  reply(response: ScanResponse): void {
    if (!this.terminated) {
      this.onmessage?.({ data: response } as MessageEvent<ScanResponse>);
    }
  }
  scans(): { id: number; text: string }[] {
    return this.sent.flatMap((m) => (m.type === "scan" ? [{ id: m.id, text: m.text }] : []));
  }
}

const module = {} as WebAssembly.Module;

function runner() {
  const workers: FakeWorker[] = [];
  const made = new ScanRunner(
    () => {
      const worker = new FakeWorker();
      workers.push(worker);
      return worker;
    },
    () => Promise.resolve(module),
  );
  return { made, workers };
}

const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

test("a run instantiates the module in a worker made on the first run and answers with its report", async () => {
  const { made, workers } = runner();
  assert.equal(workers.length, 0, "no worker before the first run");
  const run = made.run("request");
  await tick();
  assert.equal(workers.length, 1);
  assert.deepEqual(workers[0].sent[0], { type: "init", module });
  const [scan] = workers[0].scans();
  assert.equal(scan.text, "request");
  assert.equal(made.busy, true);
  workers[0].reply({ id: scan.id, kind: "report", text: "report" });
  assert.equal(await run, "report");
  assert.equal(made.busy, false);
  // the next run reuses the worker
  const again = made.run("second");
  await tick();
  assert.equal(workers.length, 1);
  workers[0].reply({ id: workers[0].scans()[1].id, kind: "report", text: "two" });
  assert.equal(await again, "two");
});

test("a newer request terminates the running test and starts a fresh worker", async () => {
  const { made, workers } = runner();
  const first = made.run("one");
  await tick();
  const second = made.run("two");
  await assert.rejects(first, ScanCancelled);
  assert.equal(workers[0].terminated, true);
  await tick();
  assert.equal(workers.length, 2);
  // a late answer of the ended worker is never read
  workers[0].reply({ id: workers[0].scans()[0].id, kind: "report", text: "stale" });
  workers[1].reply({ id: workers[1].scans()[0].id, kind: "report", text: "fresh" });
  assert.equal(await second, "fresh");
});

test("cancel ends the running test", async () => {
  const { made, workers } = runner();
  const run = made.run("one");
  await tick();
  made.cancel();
  await assert.rejects(run, ScanCancelled);
  assert.equal(workers[0].terminated, true);
  assert.equal(made.busy, false);
});

test("a worker that answers an error is ended and the next run starts a fresh one", async () => {
  const { made, workers } = runner();
  const run = made.run("one");
  await tick();
  workers[0].reply({ id: workers[0].scans()[0].id, kind: "error", message: "trap" });
  await assert.rejects(run, /trap/);
  assert.equal(workers[0].terminated, true);
  const next = made.run("two");
  await tick();
  assert.equal(workers.length, 2);
  workers[1].reply({ id: workers[1].scans()[0].id, kind: "report", text: "ok" });
  assert.equal(await next, "ok");
});

test("the scan worker loads the same wasm module as the trace worker and fetches nothing", () => {
  const scan = readFileSync(new URL("../src/workers/scanWorker.ts", import.meta.url), "utf8");
  const trace = readFileSync(new URL("../src/workers/traceWorker.ts", import.meta.url), "utf8");
  for (const text of [scan, trace]) {
    assert.match(text, /from "@\/wasm-bindings\/curvyo_editor_wasm\.js"/);
    assert.match(text, /initSync\(\{ module: request\.module \}\)/);
  }
  // nothing leaves the page: no network call in the worker or its runner (criterion 59)
  const jobs = readFileSync(new URL("../src/lib/scanJobs.ts", import.meta.url), "utf8");
  for (const text of [scan, jobs.replace(/editorModule/g, "")]) {
    assert.doesNotMatch(text, /fetch\(|XMLHttpRequest|WebSocket|sendBeacon|EventSource/);
  }
  assert.match(jobs, /import \{ editorModule \} from "\.\/traceJobs\.ts"/);
});
