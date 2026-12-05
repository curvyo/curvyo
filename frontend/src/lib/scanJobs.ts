/**
 * The page's side of the scan worker (`specs/0170-qr-studio` slice 4, ADR 0108 amendment A3): one
 * decoder test at a time. The worker is made on the first run and instantiates the same compiled
 * `curvyo-editor-wasm` module the trace worker does; a newer request ends the running one by
 * terminating the worker (a synchronous wasm call cannot be interrupted) and the next run starts a
 * fresh one. The request text and the report travel by `postMessage` inside the app and nowhere else.
 */

import { editorModule } from "./traceJobs.ts";

/** A message to the worker. */
export type ScanRequest =
  | { type: "init"; module: WebAssembly.Module }
  | { type: "scan"; id: number; text: string };

/** A message from the worker. */
export type ScanResponse =
  | { id: 0; kind: "ready"; error: string }
  | { id: number; kind: "report"; text: string }
  | { id: number; kind: "error"; message: string };

/** The minimal worker the runner drives, so a test can hand in a fake. */
export interface ScanWorkerLike {
  onmessage: ((event: MessageEvent<ScanResponse>) => void) | null;
  onerror: ((event: ErrorEvent) => void) | null;
  postMessage(message: ScanRequest): void;
  terminate(): void;
}

/** Thrown into a run that a newer run (or `cancel`) ended. */
export class ScanCancelled extends Error {
  constructor() {
    super("decoder test replaced");
    this.name = "ScanCancelled";
  }
}

interface Started {
  worker: ScanWorkerLike;
  ready: Promise<void>;
  abort: (error: Error) => void;
}

/** Runs decoder tests in a worker; a run replaces the one in flight. */
export class ScanRunner {
  private started: Started | null = null;
  private current: { id: number; resolve: (text: string) => void; reject: (error: Error) => void } | null = null;
  private nextId = 1;

  private readonly makeWorker: () => ScanWorkerLike;
  private readonly module: () => Promise<WebAssembly.Module>;

  constructor(makeWorker: () => ScanWorkerLike, module: () => Promise<WebAssembly.Module>) {
    this.makeWorker = makeWorker;
    this.module = module;
  }

  /** Whether a test is running. */
  get busy(): boolean {
    return this.current !== null;
  }

  /** Ends the running test, if any: its promise rejects with [`ScanCancelled`]. */
  cancel(): void {
    this.kill(new ScanCancelled());
  }

  private kill(error: Error): void {
    const started = this.started;
    const current = this.current;
    this.started = null;
    this.current = null;
    started?.abort(error);
    started?.worker.terminate();
    current?.reject(error);
  }

  private async start(): Promise<Started> {
    if (this.started) {
      return this.started;
    }
    const module = await this.module();
    // A run that came in while the module compiled started its own worker.
    if (this.started) {
      return this.started;
    }
    const worker = this.makeWorker();
    let abort: (error: Error) => void = () => {};
    let done: () => void = () => {};
    const ready = new Promise<void>((resolve, reject) => {
      abort = reject;
      done = resolve;
    });
    ready.catch(() => {});
    const started: Started = { worker, ready, abort };
    worker.onmessage = (event) => {
      if (this.started !== started) {
        return;
      }
      const response = event.data;
      if (response.kind === "ready") {
        if (response.error === "") {
          done();
        } else {
          this.kill(new Error(response.error));
        }
        return;
      }
      if (this.current?.id !== response.id) {
        return;
      }
      const current = this.current;
      this.current = null;
      if (response.kind === "report") {
        current.resolve(response.text);
      } else {
        // The wasm of this worker may have trapped: it is not asked again.
        this.kill(new Error(response.message));
        current.reject(new Error(response.message));
      }
    };
    worker.onerror = (event) => {
      if (this.started === started) {
        this.kill(new Error(event.message || "scan worker failed"));
      }
    };
    this.started = started;
    worker.postMessage({ type: "init", module });
    return started;
  }

  /** The report text for the request text `text`; rejects with [`ScanCancelled`] when replaced. */
  async run(text: string): Promise<string> {
    if (this.current) {
      this.kill(new ScanCancelled());
    }
    const id = this.nextId++;
    const job = new Promise<string>((resolve, reject) => {
      this.current = { id, resolve, reject };
    });
    job.catch(() => {});
    try {
      const started = await this.start();
      await started.ready;
    } catch (error) {
      if (this.current?.id === id) {
        this.current = null;
      }
      throw error;
    }
    if (this.current?.id === id && this.started) {
      this.started.worker.postMessage({ type: "scan", id, text });
    }
    return job;
  }
}

/** A runner over the real worker. */
export function createScanRunner(): ScanRunner {
  return new ScanRunner(
    () => new Worker(new URL("../workers/scanWorker.ts", import.meta.url), { type: "module" }) as unknown as ScanWorkerLike,
    editorModule,
  );
}
