// The messages between the page and the background writer's worker (`specs/0095-workspace`
// criteria 31 and 32), and the page's end of it: the worker started once per page with the
// editor's compiled module.

import { editorModule } from "@/lib/traceJobs";

/** One record of a document that is not open. */
export interface WriterItem {
  document: string;
  seq: number;
  kind: string;
  bytes: Uint8Array;
}

/** What the page asks of the worker. */
export type WriterRequest =
  | { type: "init"; module: WebAssembly.Module; peer: bigint }
  | { type: "records"; items: WriterItem[] }
  /** The document's file, of the workspace `workspace` (hex). */
  | { type: "file"; document: string; workspace: string; bytes: Uint8Array }
  | { type: "skip"; document: string }
  /** The document has no file here yet: build it from its records (criterion 35). */
  | { type: "create"; document: string; workspace: string }
  /** The document's file cannot be had now: ask again after the interval. */
  | { type: "later"; document: string };

/** What the worker answers. */
export type WriterResponse =
  | { type: "ready" }
  | { type: "need"; document: string }
  /** `unsent`: the file has changes the room has not acknowledged, sent by the page with
   * `workspace_send_unsent` (`specs/0096-own-devices-sync` criterion 14). */
  | { type: "written"; document: string; bytes: Uint8Array; through: number; created: boolean; unsent: boolean }
  | { type: "skipped"; document: string; through: number }
  | { type: "failed"; document: string; message?: string }
  | { type: "error"; message: string };

/** The page's end of the worker: messages go out once it started; answers go to `onAnswer`. */
export class BackgroundWriterLink {
  private worker: Worker | null = null;
  private starting: Promise<void> | null = null;
  private readonly onAnswer: (answer: WriterResponse) => void;
  private readonly peer: bigint;

  constructor(peer: bigint, onAnswer: (answer: WriterResponse) => void) {
    this.peer = peer;
    this.onAnswer = onAnswer;
  }

  /** Starts the worker once. */
  private start(): Promise<void> {
    this.starting ??= editorModule().then((module) => {
      const worker = new Worker(new URL("../workers/backgroundWriter.ts", import.meta.url), { type: "module" });
      worker.onmessage = (event: MessageEvent<WriterResponse>) => this.onAnswer(event.data);
      worker.postMessage({ type: "init", module, peer: this.peer } satisfies WriterRequest);
      this.worker = worker;
    });
    return this.starting;
  }

  /** Sends `request`, starting the worker first when needed. */
  send(request: WriterRequest, transfer: Transferable[] = []): void {
    void this.start().then(() => this.worker?.postMessage(request, transfer));
  }

  /** Ends the worker (the page closes the workspace). */
  stop(): void {
    this.worker?.terminate();
    this.worker = null;
    this.starting = null;
  }
}

/** The parts of a workspace session the written file goes through (`WasmSession`). */
export interface StoredSession {
  workspace_send_unsent(document: string, file: Uint8Array): void;
  workspace_mark_stored(document: string, file: Uint8Array): Uint8Array | undefined;
  workspace_stored_written(document: string): void;
  workspace_swept(document: string): void;
}

/** The file to write after the worker merged a document (`specs/yccg-cloud/adrs.md` note
 * 2026-12-17): when it has changes the room has not acknowledged (`unsent`, criterion 14 of
 * `0096`) they are sent through `session`; the bytes are not rewritten for that, only the room's
 * acknowledgement the link holds is joined into them. A failed send leaves them for the next
 * sweep. */
export function writtenFile(
  session: StoredSession,
  document: string,
  file: Uint8Array,
  unsent: boolean,
  onFailure?: () => void,
): Uint8Array {
  if (unsent) {
    try {
      session.workspace_send_unsent(document, file);
    } catch {
      onFailure?.();
    }
  }
  // Written and sent: the holder's sweep has this document done.
  session.workspace_swept(document);
  try {
    return session.workspace_mark_stored(document, file) ?? file;
  } catch {
    return file;
  }
}
