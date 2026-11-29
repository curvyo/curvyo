// The Handwriting mode's frontend (`specs/0158-pen-display` slice 6 criteria 1, 7, 8, 15, 17):
// the Pause, the job runner over the pool, the reads that keep one entry per line, the pen rail's
// Handwriting tool and the same-origin weights.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { HANDWRITING_DEFAULTS, PAUSE_PARAM, clampPause, pauseDisplay } from "../src/lib/handwriting.ts";
import { HANDWRITING_WORKERS, HandwritingJobs, type HandwritingSession } from "../src/lib/handwritingJobs.ts";
import { mergeAllReads, mergeReads } from "../src/lib/ocrPool.ts";
import { pressGoesToPencil } from "../src/lib/pencilPress.ts";
import { ocrWeights } from "../src/lib/traceJobs.ts";
import { stepOnGrid, valueText } from "../src/lib/traceText.ts";
import { type PenLayoutActions, type PenLayoutState, penControls } from "../src/pen/penLayout.ts";
import { PenSampleFeed, type PointerLike } from "../src/platform/penSamples.ts";

const src = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");

test("criterion 1: Pause is 1.5 s by default, 0 to 5 in halves, 0 shows Off", () => {
  assert.equal(HANDWRITING_DEFAULTS.pause, 1.5);
  assert.equal(HANDWRITING_DEFAULTS.on, false);
  assert.equal(PAUSE_PARAM.min, 0);
  assert.equal(PAUSE_PARAM.max, 5);
  assert.equal(clampPause(1.26), 1.5);
  assert.equal(clampPause(9), 5);
  assert.equal(clampPause(-1), 0);
  assert.equal(pauseDisplay(0), "Off");
  assert.equal(pauseDisplay(1.5), undefined);
  assert.equal(valueText(PAUSE_PARAM, 1.5), "1.5");
  assert.equal(stepOnGrid(PAUSE_PARAM, 1.5, 1, "normal"), 2);
});

test("criterion 1: the controls have their names, Convert is dimmed while no ink waits", () => {
  const controls = src("components/HandwritingControls.tsx");
  assert.match(controls, /label="Text mode"/);
  assert.match(controls, /name="Handwriting pause"/);
  assert.match(controls, /aria-label="Convert handwriting"/);
  assert.match(controls, /aria-disabled=\{hasInk \? undefined : true\}/);
  assert.match(controls, />\s*Experimental\s*</);
  const bar = src("components/TextBar.tsx");
  assert.match(bar, /hideSize=\{writing\}/);
  assert.match(bar, /<TextModeGroup/);
});

/** A session with one waiting job whose reads are recorded. */
function fakeSession(): HandwritingSession & { results: [number, string][]; failed: number[]; busy: boolean } {
  let job: { id: number; crops: { lines: string; samples: Float32Array } } | undefined = {
    id: 7,
    crops: { lines: '{"lines":[]}', samples: new Float32Array() },
  };
  const s = {
    results: [] as [number, string][],
    failed: [] as number[],
    busy: true,
    handwriting_busy: () => s.busy,
    handwriting_job: () => {
      const taken = job;
      job = undefined;
      return taken;
    },
    handwriting_result: (id: number, reads: string) => {
      s.results.push([id, reads]);
      s.busy = false;
      return true;
    },
    handwriting_failed: (id: number) => {
      s.failed.push(id);
      s.busy = false;
    },
  };
  return s;
}

const WEIGHTS = { detector: new Uint8Array(), recogniser: new Uint8Array(), alphabet: "" };

test("criteria 7, 8: a job is read once on the pool and its reads go back with one entry per line", async () => {
  const session = fakeSession();
  let reads = 0;
  const jobs = new HandwritingJobs(
    () => ({
      readCrops: async () => {
        reads += 1;
        return [{ text: "Haus", confidence: [0.9] }, null];
      },
    }),
    async () => WEIGHTS,
  );
  const written: boolean[] = [];
  jobs.frame(session, (w) => written.push(w), () => undefined);
  jobs.frame(session, (w) => written.push(w), () => undefined);
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.equal(reads, 1);
  assert.deepEqual(session.results, [[7, '[{"text":"Haus","confidence":[0.9]},null]']]);
  assert.deepEqual(written, [true]);
  assert.equal(HANDWRITING_WORKERS, 2);
});

test("criterion 15: a reader that fails ends the job in the session", async () => {
  const session = fakeSession();
  const jobs = new HandwritingJobs(
    () => ({
      readCrops: async () => {
        throw new Error("no worker");
      },
    }),
    async () => WEIGHTS,
  );
  jobs.frame(session, () => undefined, () => undefined);
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.deepEqual(session.failed, [7]);
  assert.deepEqual(session.results, []);
});

test("criterion 8: a job that runs past a second is announced once", async () => {
  const session = fakeSession();
  let now = 0;
  let release: (value: unknown[]) => void = () => undefined;
  const jobs = new HandwritingJobs(
    () => ({ readCrops: () => new Promise<unknown[]>((resolve) => (release = resolve)) }),
    async () => WEIGHTS,
    () => now,
  );
  let announced = 0;
  jobs.frame(session, () => undefined, () => (announced += 1));
  now = 1500;
  jobs.frame(session, () => undefined, () => (announced += 1));
  jobs.frame(session, () => undefined, () => (announced += 1));
  assert.equal(announced, 1);
  release([]);
});

test("ADR 0095 W4: the handwriting reads keep a null per unread line, Trace's drop them", () => {
  const shares = [[0, 2], [1]];
  const reads = [["a", null], ["b"]];
  assert.deepEqual(mergeAllReads(shares, reads), ["a", "b", null]);
  assert.deepEqual(mergeReads(shares, reads), ["a", "b"]);
});

test("criterion 17: the reader fetches exactly the three bundled files, by relative path", async () => {
  const paths: string[] = [];
  await ocrWeights(async (path) => {
    paths.push(path);
    return new Response(new Uint8Array([1]));
  });
  assert.deepEqual(paths.sort(), [
    "models/paddleocr-latin/det.onnx",
    "models/paddleocr-latin/dict.txt",
    "models/paddleocr-latin/rec.onnx",
  ]);
  for (const path of paths) assert.ok(!/^[a-z]+:\/\//.test(path), path);
});

const STATE: PenLayoutState = {
  tool: "pencil",
  undo: null,
  redo: null,
  canDelete: false,
  panning: false,
  follow: false,
  canvasOnly: false,
};

test("criterion 1: the pen rail's Handwriting tool, a second tap returns to the Pencil", () => {
  const calls: string[] = [];
  const actions = {
    tool: (tool: string) => void calls.push(tool),
  } as unknown as PenLayoutActions;
  const tools = penControls(STATE, actions).filter((c) => c.group === "Tools");
  assert.deepEqual(
    tools.map((c) => c.id),
    ["pencil", "eraser", "shapes", "handwriting", "select", "node"],
  );
  tools.find((c) => c.id === "handwriting")?.press();
  penControls({ ...STATE, tool: "handwriting" }, actions)
    .find((c) => c.id === "handwriting")
    ?.press();
  assert.deepEqual(calls, ["handwriting", "pencil"]);
  assert.match(src("pen/PenApp.tsx"), /useHandwriting\(editor, false\)/);
});

test("criterion 11: the press beside a converted text in edit mode ends the edit and writes from its first sample", () => {
  // A session in the edit a conversion opened: the Pencil does not take samples until it ends.
  let editing = true;
  const fed: number[][] = [];
  const session = {
    handwriting_press_ends_edit: (x: number, y: number) => editing && !(x < 100 && y < 50),
    finish_text_edit: () => {
      editing = false;
      return true;
    },
    pencil_feeds: () => !editing,
    pen_samples: (flat: Float64Array) => fed.push(Array.from(flat)),
    pointer_down: () => assert.fail("the press must not reach the Text tool"),
  };
  const feed = new PenSampleFeed();
  const ev = (type: string, x: number, y: number): PointerLike => ({
    type, pointerType: "pen", clientX: x, clientY: y, pressure: 0.5, tiltX: 0, tiltY: 0,
    buttons: type === "pointerup" ? 0 : 1, timeStamp: 1,
  });
  const rect = { left: 0, top: 0, width: 800, height: 600 };
  // The hook's routing: pointerdown asks the press route, moves and the lift follow pencil_feeds.
  const route = (e: PointerLike) => {
    const toPencil = e.type === "pointerdown"
      ? pressGoesToPencil(session, e.pointerType, e.clientX, e.clientY)
      : session.pencil_feeds();
    if (toPencil) feed.pointer(e, rect);
    else session.pointer_down();
  };
  for (const e of [ev("pointerdown", 300, 300), ev("pointermove", 301, 305), ev("pointermove", 302, 310), ev("pointerup", 302, 310)]) {
    route(e);
  }
  const flush = feed.take();
  assert.ok(flush, "the Pencil took the press");
  session.pen_samples(flush.flat);
  const samples = fed.flat();
  assert.equal(editing, false, "the edit ended");
  assert.equal(samples[0], 300, "the first sample is the press point");
  assert.equal(samples[1], 300);
  assert.ok(flush.ended, "the lift ends the stroke");
  // A press inside the text keeps the edit and goes to the Text tool.
  editing = true;
  assert.equal(pressGoesToPencil(session, "pen", 10, 10), false);
  assert.equal(editing, true);
  // Touch never ends the edit.
  assert.equal(pressGoesToPencil(session, "touch", 300, 300), false);
  assert.equal(editing, true);
});

/** Records every way a page can reach the network or the host while `run` runs. */
async function recordingRequests(run: () => Promise<void>): Promise<{ fetched: string[]; other: string[] }> {
  const g = globalThis as Record<string, unknown>;
  const saved = ["fetch", "XMLHttpRequest", "WebSocket", "navigator", "__TAURI_INTERNALS__"].map(
    (k) => [k, Object.getOwnPropertyDescriptor(g, k)] as const,
  );
  const fetched: string[] = [];
  const other: string[] = [];
  const define = (k: string, value: unknown) => Object.defineProperty(g, k, { value, configurable: true, writable: true });
  define("fetch", async (input: unknown) => {
    fetched.push(String(input));
    return new Response(new Uint8Array([1]));
  });
  define("XMLHttpRequest", class {
    open(_m: string, url: string) {
      other.push(`xhr ${url}`);
    }
    send() {}
  });
  define("WebSocket", class {
    constructor(url: string) {
      other.push(`websocket ${url}`);
    }
  });
  define("navigator", { sendBeacon: (url: string) => (other.push(`beacon ${url}`), true) });
  define("__TAURI_INTERNALS__", { invoke: (cmd: string) => (other.push(`invoke ${cmd}`), Promise.resolve()) });
  try {
    await run();
  } finally {
    for (const [k, d] of saved) {
      if (d) Object.defineProperty(g, k, d);
      else delete g[k];
    }
  }
  return { fetched, other };
}

test("criteria 14, 20 (ADR 0095 W9): a whole conversion requests only the three bundled weights and calls no host command", async () => {
  const session = fakeSession();
  // A fresh module instance: the page fetches the weights once, and an earlier test filled this
  // one's cache.
  const fresh = (await import("../src/lib/traceJobs.ts?fresh-weights")) as typeof import("../src/lib/traceJobs.ts");
  const { fetched, other } = await recordingRequests(async () => {
    const jobs = new HandwritingJobs(
      () => ({ readCrops: async () => [{ text: "Haus", confidence: [0.9] }] }),
      () => fresh.ocrWeights((path) => fetch(path)),
    );
    jobs.prewarm();
    jobs.frame(session, () => undefined, () => undefined);
    for (let i = 0; i < 5; i += 1) await new Promise((resolve) => setTimeout(resolve, 0));
  });
  assert.deepEqual(session.results.length, 1, "the conversion ran to its result");
  assert.deepEqual([...new Set(fetched)].sort(), [
    "models/paddleocr-latin/det.onnx",
    "models/paddleocr-latin/dict.txt",
    "models/paddleocr-latin/rec.onnx",
  ]);
  for (const path of fetched) assert.ok(!/^[a-z]+:\/\//.test(path), path);
  assert.deepEqual(other, [], "no XMLHttpRequest, WebSocket, beacon or host command");
});

test("criteria 14, 20 (ADR 0095 W9): the worker that reads makes no request of its own", () => {
  // The page posts the compiled module and the weights; the worker only instantiates and reads.
  const worker = src("workers/traceWorker.ts");
  for (const call of [/\bfetch\s*\(/, /XMLHttpRequest/, /WebSocket/, /sendBeacon/, /importScripts/, /\binvoke\s*\(/, /EventSource/]) {
    assert.doesNotMatch(worker, call, String(call));
  }
  assert.match(worker, /initSync\(/, "it instantiates the posted module");
  const jobs = src("lib/handwritingJobs.ts");
  assert.match(jobs, /new URL\("\.\.\/workers\/traceWorker\.ts", import\.meta\.url\)/, "the reading worker is that entry");
});
