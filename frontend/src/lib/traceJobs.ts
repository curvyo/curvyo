/**
 * The page's side of the trace worker (`specs/0025-raster-trace` criteria 10, 17 and 58, ADR 0023
 * §5): one worker at a time, fed the compiled wasm module once; a job is a promise; cancelling
 * terminates the worker and the next job starts a fresh one from the cached module, as does a
 * worker that failed (customer 2026-11-10).
 */

import { mergeAllReads, mergeReads, poolPercent, poolSize, readingCost, shareLines } from "./ocrPool.ts";


/** A message to the worker. */
export type TraceRequest =
  | { type: "init"; module: WebAssembly.Module }
  | {
      type: "threshold";
      id: number;
      rgba: Uint8Array;
      width: number;
      height: number;
      /** With a mask (`specs/0094` criterion 9): the map and `{"mask": ...}`; the region's pixels only. */
      map?: number[];
      mask?: string;
    }
  | {
      type: "trace";
      id: number;
      rgba: Uint8Array;
      width: number;
      height: number;
      map: number[];
      /** The settings JSON of `settingsJson` in `traceText`. */
      settings: string;
      /** The OCR lines JSON of the picture (`specs/0091`), empty without text recognition. */
      lines: string;
    }
  /** The text pass alone (`specs/0091` criterion 25): the read lines' own traces, before the fit. */
  | { type: "regions"; id: number; rgba: Uint8Array; width: number; height: number; map: number[]; settings: string; lines: string }
  /** The font fit of the read lines (`specs/0091` decision 4): the session's request. */
  | { type: "fit"; id: number; request: string }
  /** A share of the fit ends with every share's nearest face, the JSON list (`specs/0091` round 2). */
  | { type: "fit-finish"; id: number; nearest: string }
  /** The faces a fit asked for, as `[file, index, bytes]`; the fit goes on. */
  | { type: "fit-faces"; id: number; faces: FitFace[] }
  /** The text lines of a picture detected and cropped for the reading pool (`specs/0091` round 2). */
  | { type: "ocr-crops"; id: number; rgba: Uint8Array; width: number; height: number; weights: OcrWeights }
  /** A share of a picture's line crops read by a pool worker; the weights only until it has them. */
  | { type: "ocr-read"; id: number; lines: string; samples: Float32Array; weights: OcrWeights | null }
  /** The text lines of a picture, read once (`specs/0091` decision 1), with the weights. */
  | { type: "ocr"; id: number; rgba: Uint8Array; width: number; height: number; weights: OcrWeights }
  /** The PNG of a copied image (`specs/0087-image-clipboard-and-drop` criterion 14). */
  | { type: "png"; id: number; rgba: Uint8Array; width: number; height: number }
  /** Find centre lines (`specs/0117`, ADR 0063 amendment 2026-11-18): the subjects' outlines,
   * the preview of the options, and the latest result for Apply; `id` is the generation. */
  | { type: "centre-subjects"; id: number; wire: Float64Array }
  | { type: "centre-finish"; id: number; options: [number, number, number, number, number, number] }
  | { type: "centre-result"; id: number };

/** A message from the worker. */
export type TraceResponse =
  /** The automatic Threshold, the suggested background `#RRGGBB` (empty: transparent) and the
   * analysis JSON (`specs/0089` slice F; empty when it failed). */
  | { id: number; kind: "threshold"; threshold: number; background: string; analysis: string; ms: number }
  | { id: number; kind: "trace"; wire: Float64Array; ms: number }
  /** The text pass's numbers and, handed back, the pixels (`specs/0091` criterion 25). */
  | { id: number; kind: "regions"; wire: Float64Array; rgba: Uint8Array; ms: number }
  /** A running trace reached a higher whole percent (criterion 10). */
  | { id: number; kind: "progress"; percent: number }
  | { id: number; kind: "png"; png: Uint8Array; ms: number }
  /** A fit's answer: `{kind: "need", faces}` or `{kind: "finished", lines}` as JSON. */
  | { id: number; kind: "fit"; reply: string; ms: number }
  /** A picture's line crops (`{lines: [{quad, width}]}` and their samples), the pixels handed back;
   * `error` set when the reader could not be used. */
  | { id: number; kind: "ocr-crops"; lines: string; samples: Float32Array; error: string; rgba: Uint8Array; ms: number }
  /** A share's lines as a JSON array (`null` where nothing was read), empty when it failed; the
   * worker's wasm memory in bytes. */
  | { id: number; kind: "ocr-read"; reads: string; memory: number; ms: number }
  /** The OCR lines JSON; empty with `error` set when the reader could not be used. */
  | { id: number; kind: "ocr"; lines: string; error: string; rgba: Uint8Array; ms: number }
  /** Find centre lines: the preview of a generation, and the result for Apply. */
  | { id: number; kind: "centre-preview"; wire: Float64Array; ms: number }
  | { id: number; kind: "centre-result"; wire: Float64Array }
  | { id: number; kind: "error"; message: string }
  /** The answer to `init` (id 0): `error` is empty when the module was instantiated. */
  | { id: 0; kind: "ready"; error: string };

/** The text reader's three files (ADR 0028 §5), fetched same-origin once per page. */
export interface OcrWeights {
  detector: Uint8Array;
  recogniser: Uint8Array;
  alphabet: string;
}

/** A font file face handed to the worker's fit. */
export interface FitFace {
  file: string;
  index: number;
  bytes: Uint8Array;
}

/** The OCR read failed (the weights could not be loaded or read). */
export class OcrFailed extends Error {
  constructor(reason: string) {
    super(`text recognition failed: ${reason}`);
    this.name = "OcrFailed";
  }
}

/** The pixels of one job. */
export interface TracePixels {
  width: number;
  height: number;
  rgba: Uint8Array;
  map: number[];
}

/** A finished trace: the worker's numbers and the compute time. */
export interface TraceOutput {
  wire: Float64Array;
  seconds: number;
}

/** Thrown into a job's promise when it was cancelled. */
export class TraceCancelled extends Error {
  constructor() {
    super("trace cancelled");
    this.name = "TraceCancelled";
  }
}

/** The minimal worker the runner drives, so a test can hand in a fake. */
export interface TraceWorkerLike {
  onmessage: ((event: MessageEvent<TraceResponse>) => void) | null;
  onerror: ((event: ErrorEvent) => void) | null;
  /** A reply the page could not read; the worker is ended like after an error. */
  onmessageerror?: ((event: MessageEvent) => void) | null;
  postMessage(message: TraceRequest, transfer?: Transferable[]): void;
  terminate(): void;
}

type Pending = {
  resolve: (response: TraceResponse) => void;
  reject: (error: Error) => void;
  onProgress?: (percent: number) => void;
  /** The request again for a fresh worker: only a job that hands nothing over can be asked twice. */
  again?: () => TraceRequest;
  /** Its answer timer (the analysis, `ANALYSIS_ANSWER_MS`). */
  timer?: ReturnType<typeof setTimeout>;
};

/** How long a new worker may take to answer `init`, and the module to compile, before the jobs
 * waiting for it go to a second fresh worker, and fail when that one does not answer either
 * (Proposal, customer 2026-10-31: a webview whose worker never starts showed "Analysing..." for
 * good). A 15 MB module compiles in well under a second. */
export const WORKER_START_MS = 20_000;

/** How long the worker may take to answer an analysis (the automatic values of an image or a
 * region) before it is ended and the analysis asked of a fresh worker, once (customer
 * 2026-11-10: Analyse must always answer). A 12 Mpx photo takes about half a second. */
export const ANALYSIS_ANSWER_MS = 30_000;

/** Thrown into the jobs of a worker that did not start: it did not answer `init` in time, or its
 * module could not be instantiated; or into an analysis no worker answered in time. */
export class TraceWorkerFailed extends Error {
  constructor(reason: string) {
    super(`the trace worker did not start: ${reason}`);
    this.name = "TraceWorkerFailed";
  }
}

/** Runs trace jobs in a worker; `cancel` ends every running job by terminating it. A worker that
 * answered an error, raised one or could not be read is never asked again (its wasm may have
 * trapped): its jobs fail and the next job starts a fresh worker. */
export class TraceRunner {
  private worker: TraceWorkerLike | null = null;
  /** The worker answered `init`: jobs go to it at once, else they wait in `waiting`. */
  private started = false;
  /** The jobs posted before the worker started, in order; `posted` hears when each goes out. */
  private waiting: { message: TraceRequest; transfer: Transferable[]; posted?: () => void }[] = [];
  /** The current worker replaces one that did not start in time (it is the last try). */
  private secondStart = false;
  /** The compiled module, once known, so a worker can be replaced at once. */
  private compiledModule: WebAssembly.Module | null = null;
  /** Counts `cancel` calls: a job stopped while its worker was made is never posted. */
  private epoch = 0;
  /** The weights went to this worker (a pool worker loads them once, `specs/0091` round 2). */
  private weightsSent = false;
  /** The workers that read text lines next to this one, made on the first read. */
  private readonly pool: TraceRunner[] = [];
  /** How many workers read text lines (`ocrPool.poolSize`). */
  private readonly poolWorkers: number;
  private startTimer: ReturnType<typeof setTimeout> | null = null;
  private nextId = 1;
  private readonly pending = new Map<number, Pending>();
  private readonly makeWorker: () => TraceWorkerLike;
  private readonly module: () => Promise<WebAssembly.Module>;
  private readonly startMs: number;
  private readonly analysisMs: number;

  constructor(
    makeWorker: () => TraceWorkerLike,
    module: () => Promise<WebAssembly.Module>,
    startMs = WORKER_START_MS,
    poolWorkers = 1,
    analysisMs = ANALYSIS_ANSWER_MS,
  ) {
    this.makeWorker = makeWorker;
    this.module = module;
    this.startMs = startMs;
    this.poolWorkers = poolWorkers;
    this.analysisMs = analysisMs;
  }

  /** Whether a job is running. */
  get busy(): boolean {
    return this.pending.size > 0;
  }

  private async ready(): Promise<TraceWorkerLike> {
    if (this.worker) {
      return this.worker;
    }
    this.compiledModule = await this.module();
    if (this.worker) {
      return this.worker;
    }
    this.secondStart = false;
    return this.spawn(this.compiledModule);
  }

  /** A fresh worker fed `module`; its jobs wait until it answers `init`. */
  private spawn(module: WebAssembly.Module): TraceWorkerLike {
    const worker = this.makeWorker();
    worker.onmessage = (event) => {
      if (this.worker !== worker) {
        return;
      }
      const response = event.data;
      if (response.kind === "ready") {
        this.clearStartTimer();
        if (response.error !== "") {
          this.fail(worker, new TraceWorkerFailed(response.error));
          return;
        }
        this.started = true;
        for (const job of this.waiting.splice(0)) {
          worker.postMessage(job.message, job.transfer);
          job.posted?.();
        }
        return;
      }
      const pending = this.pending.get(response.id);
      if (pending && response.kind === "progress") {
        pending.onProgress?.(response.percent);
      } else if (pending) {
        this.pending.delete(response.id);
        clearTimeout(pending.timer);
        pending.resolve(response);
        if (response.kind === "error") {
          // The wasm of this worker may have trapped: it is not asked again.
          this.fail(worker, new Error(response.message));
        }
      }
    };
    worker.onerror = (event) => this.fail(worker, new Error(event.message || "trace worker failed"));
    worker.onmessageerror = () => this.fail(worker, new Error("trace worker reply unreadable"));
    worker.postMessage({ type: "init", module });
    this.worker = worker;
    this.started = false;
    this.weightsSent = false;
    this.clearStartTimer();
    this.startTimer = setTimeout(() => this.lateStart(worker, module), this.startMs);
    return worker;
  }

  /** `worker` did not answer `init` in time: its jobs (still unposted, their pixels whole) go to a
   * second fresh worker; when that one is late too, they fail. */
  private lateStart(worker: TraceWorkerLike, module: WebAssembly.Module): void {
    if (this.worker !== worker) {
      return;
    }
    const failure = new TraceWorkerFailed(`no answer in ${this.startMs} ms`);
    if (this.secondStart) {
      this.fail(worker, failure);
      return;
    }
    this.startTimer = null;
    worker.terminate();
    this.worker = null;
    this.secondStart = true;
    this.spawn(module);
  }

  private clearStartTimer(): void {
    if (this.startTimer !== null) {
      clearTimeout(this.startTimer);
      this.startTimer = null;
    }
  }

  /** `worker` cannot answer: its jobs fail with `failure` and the next job starts a fresh one. */
  private fail(worker: TraceWorkerLike, failure: Error): void {
    if (this.worker !== worker) {
      return;
    }
    this.clearStartTimer();
    worker.terminate();
    this.worker = null;
    this.waiting = [];
    const jobs = [...this.pending.values()];
    this.pending.clear();
    for (const pending of jobs) {
      clearTimeout(pending.timer);
      pending.reject(failure);
    }
  }

  /** Posts `message` to `worker` now, or once it started; `posted` hears when it goes out. */
  private post(worker: TraceWorkerLike, message: TraceRequest, transfer: Transferable[], posted?: () => void): void {
    if (this.started && this.worker === worker) {
      worker.postMessage(message, transfer);
      posted?.();
    } else {
      this.waiting.push({ message, transfer, posted });
    }
  }

  private async send(
    make: (id: number) => TraceRequest,
    transfer: Transferable[],
    onProgress?: (percent: number) => void,
    answerMs?: number,
  ): Promise<TraceResponse> {
    const epoch = this.epoch;
    const worker = await this.ready();
    if (epoch !== this.epoch) {
      // Stopped while the worker was made: never posted, so nothing waits behind it.
      throw new TraceCancelled();
    }
    const id = this.nextId++;
    return new Promise<TraceResponse>((resolve, reject) => {
      const pending: Pending = { resolve, reject, onProgress };
      this.pending.set(id, pending);
      // The answer time counts from when the worker has the job, not from its start.
      const posted =
        answerMs === undefined
          ? undefined
          : () => {
              pending.timer = setTimeout(() => this.unanswered(id, answerMs, true), answerMs);
            };
      if (answerMs !== undefined) {
        pending.again = () => make(id);
      }
      this.post(worker, make(id), transfer, posted);
    });
  }

  /** Job `id` got no answer in `ms`: its worker is ended; with `again` the job is asked of a fresh
   * worker once, else it fails. */
  private unanswered(id: number, ms: number, again: boolean): void {
    const pending = this.pending.get(id);
    const worker = this.worker;
    if (!pending || !worker) {
      return;
    }
    const failure = new TraceWorkerFailed(`no answer in ${ms} ms`);
    if (!again || !pending.again || this.compiledModule === null) {
      this.fail(worker, failure);
      return;
    }
    // Every other job of the ended worker fails; this one is asked again.
    this.pending.delete(id);
    this.fail(worker, failure);
    this.pending.set(id, pending);
    const fresh = this.spawn(this.compiledModule);
    this.post(fresh, pending.again(), [], () => {
      pending.timer = setTimeout(() => this.unanswered(id, ms, false), ms);
    });
  }

  /** The automatic Threshold of `pixels` (criterion 9). */
  async threshold(pixels: TracePixels): Promise<number> {
    return (await this.defaults(pixels)).threshold;
  }

  /** What a new image starts with: the automatic Threshold (criterion 9), the background colour
   * Remove background's Auto suggests (`specs/0089` criterion 16; empty: transparent) and the
   * analysis JSON (`specs/0089` slice F; empty when it failed); with a `mask` (the region JSON of
   * the session) of the region's pixels only (`specs/0094` criterion 9). */
  async defaults(pixels: TracePixels, mask = ""): Promise<{ threshold: number; background: string; analysis: string }> {
    // The pixels are copied, not handed over, so an unanswered analysis can be asked again.
    const response = await this.send(
      (id) => ({ type: "threshold", id, rgba: pixels.rgba, width: pixels.width, height: pixels.height, ...(mask === "" ? {} : { map: pixels.map, mask }) }),
      [],
      undefined,
      this.analysisMs,
    );
    if (response.kind !== "threshold") {
      throw new Error(response.kind === "error" ? response.message : "unexpected reply");
    }
    return { threshold: response.threshold, background: response.background ?? "", analysis: response.analysis ?? "" };
  }

  /** One trace of `pixels` with `settings` (the JSON of `settingsJson`); the pixels are handed
   * over to the worker; `onProgress` hears each higher whole percent. */
  async trace(pixels: TracePixels, settings: string, onProgress?: (percent: number) => void, lines = ""): Promise<TraceOutput> {
    const response = await this.send(
      (id) => ({
        type: "trace",
        id,
        rgba: pixels.rgba,
        width: pixels.width,
        height: pixels.height,
        map: pixels.map,
        settings,
        lines,
      }),
      [pixels.rgba.buffer],
      onProgress,
    );
    if (response.kind !== "trace") {
      throw new Error(response.kind === "error" ? response.message : "unexpected reply");
    }
    return { wire: response.wire, seconds: response.ms / 1000 };
  }

  /** The text pass alone of `pixels` with `settings` and the OCR `lines` (`specs/0091` criterion
   * 25): the numbers the fit request is made of; the pixels are handed over and come back for the
   * trace that follows. */
  async regions(pixels: TracePixels, settings: string, lines: string): Promise<Float64Array> {
    const response = await this.send(
      (id) => ({ type: "regions", id, rgba: pixels.rgba, width: pixels.width, height: pixels.height, map: pixels.map, settings, lines }),
      [pixels.rgba.buffer],
    );
    if (response.kind !== "regions") {
      throw new Error(response.kind === "error" ? response.message : "unexpected reply");
    }
    pixels.rgba = response.rgba;
    return response.wire;
  }

  /** The text lines of `pixels` read with `weights` (`specs/0091` decision 1): this worker
   * detects and crops the lines, the reading pool reads shares of them (round 2: the strings are
   * those of one worker), and the lines come back in order as the OCR lines JSON; the pixels are
   * handed back (so the trace that follows needs no second copy out of the session, 0025 criterion
   * 58). `error` is set, and `lines` empty, when the reader could not be used; a pool worker that
   * fails fails the read. `onProgress` hears one percent over detection and every line. */
  async ocr(pixels: TracePixels, weights: OcrWeights, onProgress?: (percent: number) => void): Promise<{ lines: string; error: string; rgba: Uint8Array }> {
    onProgress?.(0);
    const response = await this.send(
      (id) => ({ type: "ocr-crops", id, rgba: pixels.rgba, width: pixels.width, height: pixels.height, weights }),
      [pixels.rgba.buffer],
    );
    if (response.kind !== "ocr-crops") {
      throw new OcrFailed(response.kind === "error" ? response.message : "unexpected reply");
    }
    if (response.error !== "") {
      return { lines: "", error: response.error, rgba: response.rgba };
    }
    const crops = (JSON.parse(response.lines) as { lines: { quad: number[][]; width: number; samples: number }[] }).lines;
    const { shares, reads } = await this.readInShares(crops, response.samples, weights, onProgress);
    const lines = mergeReads(shares, reads as (unknown | null)[][]);
    onProgress?.(100);
    return { lines: JSON.stringify({ height: pixels.height, lines, width: pixels.width }), error: "", rgba: response.rgba };
  }

  /** The reads of the crops `lines` and `samples` (as `ocr_crops` gives them) on the reading
   * pool, one entry per crop in order, `null` where nothing was read: the handwriting reader's
   * entry, without the detector (`specs/0158-pen-display` slice 6, ADR 0095 W4). */
  async readCrops(lines: string, samples: Float32Array, weights: OcrWeights): Promise<unknown[]> {
    const crops = (JSON.parse(lines) as { lines: { quad: number[][]; width: number; samples: number }[] }).lines;
    const { shares, reads } = await this.readInShares(crops, samples, weights);
    return mergeAllReads(shares, reads as (unknown | null)[][]);
  }

  /** `crops` with their samples `all` read in shares by the pool workers; one failing worker
   * ends every share. */
  private async readInShares(
    crops: { quad: number[][]; width: number; samples: number }[],
    all: Float32Array,
    weights: OcrWeights,
    onProgress?: (percent: number) => void,
  ): Promise<{ shares: number[][]; reads: unknown[][] }> {
    const offsets: number[] = [];
    let at = 0;
    for (const crop of crops) {
      offsets.push(at);
      at += crop.samples;
    }
    const shares = shareLines(
      crops.map((c) => readingCost(c.width)),
      this.poolWorkers,
    );
    while (this.pool.length < shares.length) {
      this.pool.push(new TraceRunner(this.makeWorker, this.module, this.startMs));
    }
    const done = shares.map(() => 0);
    onProgress?.(poolPercent(0, crops.length));
    const reads = await Promise.all(
      shares.map(async (share, k) => {
        const samples = new Float32Array(share.reduce((n, i) => n + crops[i].samples, 0));
        let to = 0;
        for (const i of share) {
          const n = crops[i].samples;
          samples.set(all.subarray(offsets[i], offsets[i] + n), to);
          to += n;
        }
        const lines = JSON.stringify({ lines: share.map((i) => crops[i]) });
        const read = await this.pool[k].readShare(lines, samples, weights, (percent) => {
          done[k] = Math.floor((percent * share.length) / 100);
          onProgress?.(poolPercent(done.reduce((a, b) => a + b, 0), crops.length));
        });
        return JSON.parse(read) as unknown[];
      }),
    ).catch((error: unknown) => {
      // One worker failed or the read was stopped: every other share ends too, no partial text.
      for (const runner of this.pool) {
        runner.cancel();
      }
      throw error;
    });
    return { shares, reads };
  }

  /** A pool worker's share: `lines` and `samples` as the crops give them; the weights go along
   * until this worker has them. The JSON array of the share's lines. */
  private async readShare(lines: string, samples: Float32Array, weights: OcrWeights, onProgress: (percent: number) => void): Promise<string> {
    const send = this.weightsSent ? null : weights;
    const response = await this.send((id) => ({ type: "ocr-read", id, lines, samples, weights: send }), [samples.buffer], onProgress);
    if (response.kind !== "ocr-read") {
      throw new Error(response.kind === "error" ? response.message : "unexpected reply");
    }
    if (response.reads === "") {
      throw new Error("a text reading worker could not read its lines");
    }
    this.weightsSent = true;
    this.lastMemory = response.memory;
    return response.reads;
  }

  /** The wasm memory of this worker after its last share, bytes (the pool's memory report). */
  lastMemory = 0;

  /** The wasm memory of each reading pool worker after its last share, bytes. */
  get poolMemory(): number[] {
    return this.pool.map((runner) => runner.lastMemory);
  }

  /** The font fit of `request` (the session's `trace_fit_request`) in the worker, off the main
   * thread (`specs/0091` decision 4): the faces it asks for are read by `loadFaces` and handed
   * in, as often as it asks; the finished result JSON. Cancelled like every job. */
  async fit(
    request: string,
    loadFaces: (faces: [string, number][]) => Promise<FitFace[]>,
    onProgress?: (percent: number) => void,
  ): Promise<string> {
    const parsed = JSON.parse(request) as { lines: { outlines: unknown[] }[] };
    // Round 2: the lines are fitted on the pool, the costliest (most outlines) dealt first.
    const shares = shareLines(
      parsed.lines.map((l) => l.outlines.length),
      this.poolWorkers,
    );
    while (this.pool.length < shares.length) {
      this.pool.push(new TraceRunner(this.makeWorker, this.module, this.startMs));
    }
    const done = shares.map(() => 0);
    // The search takes the first 90 %, finishing the shares the rest.
    const report = () => onProgress?.(Math.floor((0.9 * done.reduce((a, b) => a + b, 0)) / Math.max(1, parsed.lines.length)));
    const stopAll = (error: unknown): never => {
      for (const runner of this.pool) {
        runner.cancel();
      }
      throw error;
    };
    const nearest = await Promise.all(
      shares.map((share, k) =>
        this.pool[k].fitShare(JSON.stringify({ ...parsed, lines: share.map((i) => parsed.lines[i]), share }), loadFaces, (p) => {
          done[k] = p * share.length;
          report();
        }),
      ),
    ).catch(stopAll);
    onProgress?.(90);
    const all = JSON.stringify(nearest.filter((n) => n !== null));
    const finished = await Promise.all(shares.map((_, k) => this.pool[k].finishShare(all))).catch(stopAll);
    const lines = mergeReads(shares, finished);
    onProgress?.(100);
    return JSON.stringify({ kind: "finished", lines });
  }

  /** A pool worker's share of a fit, until searched: its nearest face (`null` without one). */
  private async fitShare(request: string, loadFaces: (faces: [string, number][]) => Promise<FitFace[]>, onProgress: (percent: number) => void): Promise<unknown> {
    let response = await this.send((id) => ({ type: "fit", id, request }), [], onProgress);
    for (;;) {
      if (response.kind !== "fit") {
        throw new Error(response.kind === "error" ? response.message : "unexpected reply");
      }
      const reply = JSON.parse(response.reply) as { kind: string; faces?: [string, number][]; nearest?: unknown };
      if (reply.kind === "searched") {
        return reply.nearest ?? null;
      }
      if (reply.kind !== "need") {
        throw new Error(`a fitting worker answered ${reply.kind}`);
      }
      const faces = await loadFaces(reply.faces ?? []);
      response = await this.send((id) => ({ type: "fit-faces", id, faces }), [], onProgress);
    }
  }

  /** Ends a pool worker's share of a fit with every share's nearest face: its lines. */
  private async finishShare(nearest: string): Promise<unknown[]> {
    const response = await this.send((id) => ({ type: "fit-finish", id, nearest }), []);
    if (response.kind !== "fit") {
      throw new Error(response.kind === "error" ? response.message : "unexpected reply");
    }
    const reply = JSON.parse(response.reply) as { kind: string; lines?: unknown[] };
    if (reply.kind !== "finished" || !reply.lines) {
      throw new Error("a fitting worker could not finish its lines");
    }
    return reply.lines;
  }

  /** The PNG of `rgba` (`width` x `height`, straight alpha), made in the worker; the pixels are
   * handed over (`specs/0087-image-clipboard-and-drop` criterion 14). */
  async png(rgba: Uint8Array, width: number, height: number): Promise<Uint8Array> {
    const response = await this.send(
      (id) => ({ type: "png", id, rgba, width, height }),
      [rgba.buffer],
    );
    if (response.kind !== "png") {
      throw new Error(response.kind === "error" ? response.message : "unexpected reply");
    }
    return response.png;
  }

  /** Ends every running job: the worker is terminated and their promises reject with
   * [`TraceCancelled`]; a job still waiting for its worker is never posted; the next job starts a
   * fresh worker. */
  cancel(): void {
    this.epoch += 1;
    for (const runner of this.pool) {
      runner.cancel();
    }
    if (this.pending.size === 0) {
      return;
    }
    this.clearStartTimer();
    this.worker?.terminate();
    this.worker = null;
    this.waiting = [];
    const jobs = [...this.pending.values()];
    this.pending.clear();
    for (const pending of jobs) {
      clearTimeout(pending.timer);
      pending.reject(new TraceCancelled());
    }
  }

  /** Ends the worker for good (the editor unmounts). */
  dispose(): void {
    this.cancel();
    for (const runner of this.pool) {
      runner.dispose();
    }
    this.clearStartTimer();
    this.worker?.terminate();
    this.worker = null;
  }
}

let compiled: Promise<WebAssembly.Module> | null = null;

/** `promise`, or a [`TraceWorkerFailed`] after `ms`. */
function withinStart<T>(promise: Promise<T>, ms: number, what: string): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new TraceWorkerFailed(`${what} took over ${ms} ms`)), ms);
  });
  return Promise.race([promise, late]).finally(() => clearTimeout(timer));
}

/** The editor's wasm module, compiled once for every worker (ADR 0023 §5); a compile that fails
 * or does not finish in [`WORKER_START_MS`] is tried again by the next job. */
export function editorModule(): Promise<WebAssembly.Module> {
  compiled ??= withinStart(
    (async () => {
      const url = new URL("../wasm-bindings/curvyo_editor_wasm_bg.wasm", import.meta.url);
      const response = await fetch(url);
      try {
        return await WebAssembly.compileStreaming(response.clone());
      } catch {
        // A server without the `application/wasm` type: compile the bytes.
        return WebAssembly.compile(await response.arrayBuffer());
      }
    })(),
    WORKER_START_MS,
    "compiling the module",
  ).catch((error: unknown) => {
    compiled = null;
    throw error;
  });
  return compiled;
}

let weights: Promise<OcrWeights> | null = null;

/** The folder of the shipped weights (ADR 0028 §5): the app's own files, no download. */
export const OCR_MODEL_DIR = "models/paddleocr-latin/";

/** The text reader's files, fetched same-origin once per page (ADR 0028 §5); a failed fetch is
 * tried again by the next call. */
export function ocrWeights(fetchFile: (path: string) => Promise<Response> = (path) => fetch(`${import.meta.env.BASE_URL}${path}`)): Promise<OcrWeights> {
  weights ??= (async () => {
    const read = async (name: string) => {
      const response = await fetchFile(`${OCR_MODEL_DIR}${name}`);
      if (!response.ok) {
        throw new OcrFailed(`${name}: ${response.status}`);
      }
      return new Uint8Array(await response.arrayBuffer());
    };
    const [detector, recogniser, alphabet] = await Promise.all([read("det.onnx"), read("rec.onnx"), read("dict.txt")]);
    return { detector, recogniser, alphabet: new TextDecoder().decode(alphabet) };
  })().catch((error: unknown) => {
    weights = null;
    throw error;
  });
  return weights;
}

/** A runner over the real worker. */
export function createTraceRunner(): TraceRunner {
  return new TraceRunner(
    () => new Worker(new URL("../workers/traceWorker.ts", import.meta.url), { type: "module" }),
    editorModule,
    WORKER_START_MS,
    poolSize(typeof navigator === "undefined" ? undefined : navigator.hardwareConcurrency),
  );
}
