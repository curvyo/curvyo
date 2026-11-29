// Reads the session's handwriting jobs off the main thread (`specs/0158-pen-display` slice 6
// criteria 7, 8, 15; ADR 0095 W4): one runner per window with at most two pool workers, not the
// Trace runner, warmed when the mode is entered; the session builds the crops, the pool reads them
// with the shipped recogniser and the session writes the result (or drops a late one).

import { editorModule, type OcrWeights, ocrWeights, TraceRunner, WORKER_START_MS } from "./traceJobs.ts";

/** The most pool workers that read handwriting in one window (Proposal, ADR 0095 W4). */
export const HANDWRITING_WORKERS = 2;

/** The session's side of a job. */
export interface HandwritingSession {
  handwriting_busy(): boolean;
  handwriting_job(): { id: number; crops: { lines: string; samples: Float32Array } } | undefined;
  handwriting_result(id: number, reads: string): boolean;
  handwriting_failed(id: number): void;
}

/** What reads crops: the runner's pool. */
export interface CropReader {
  readCrops(lines: string, samples: Float32Array, weights: OcrWeights): Promise<unknown[]>;
}

/** The jobs of one window. */
export class HandwritingJobs {
  private reader: CropReader | null = null;
  private readonly makeReader: () => CropReader;
  private readonly weights: () => Promise<OcrWeights>;
  private readonly now: () => number;
  /** The running job's id and start time. */
  private running: { id: number; started: number; announced: boolean } | null = null;

  constructor(makeReader: () => CropReader, weights: () => Promise<OcrWeights>, now: () => number = () => performance.now()) {
    this.makeReader = makeReader;
    this.weights = weights;
    this.now = now;
  }

  /** The runner and the weights, started when the mode is entered so the first conversion does
   * not pay for them. */
  prewarm(): void {
    this.reader ??= this.makeReader();
    void this.weights().catch(() => undefined);
  }

  /** Once per frame: hands a new job to the pool. `written` hears each result the session took
   * (a text written or not), `announce` once per job that runs past a second. */
  frame(session: HandwritingSession, written: (wrote: boolean) => void, announce: () => void): void {
    if (this.running && !this.running.announced && this.now() - this.running.started > 1000) {
      this.running.announced = true;
      announce();
    }
    if (!session.handwriting_busy() || this.running) return;
    const job = session.handwriting_job();
    if (!job) return;
    this.running = { id: job.id, started: this.now(), announced: false };
    this.prewarm();
    const reader = this.reader;
    void (async () => {
      try {
        if (!reader) throw new Error("no reader");
        const reads = await reader.readCrops(job.crops.lines, job.crops.samples, await this.weights());
        written(session.handwriting_result(job.id, JSON.stringify(reads)));
      } catch {
        session.handwriting_failed(job.id);
        written(false);
      } finally {
        this.running = null;
      }
    })();
  }
}

/** The jobs of this window over real workers. */
export function createHandwritingJobs(): HandwritingJobs {
  return new HandwritingJobs(
    () =>
      new TraceRunner(
        () => new Worker(new URL("../workers/traceWorker.ts", import.meta.url), { type: "module" }),
        editorModule,
        WORKER_START_MS,
        HANDWRITING_WORKERS,
      ),
    () => ocrWeights(),
  );
}
