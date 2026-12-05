// The scan worker (`specs/0170-qr-studio` slice 4, ADR 0108 amendment A3): it instantiates the same
// `curvyo-editor-wasm` module the page runs, from the compiled module the page posts (the way
// `traceWorker.ts` does), and runs the decoder test off the main thread. A replaced test is ended by
// the page terminating this worker; a synchronous wasm call cannot be interrupted otherwise. The
// request and the report travel by `postMessage` only: nothing is fetched or sent.

import { code_scan_job, initSync } from "@/wasm-bindings/curvyo_editor_wasm.js";

import type { ScanRequest, ScanResponse } from "@/lib/scanJobs";

interface WorkerScope {
  onmessage: ((event: MessageEvent<ScanRequest>) => void) | null;
  postMessage(message: ScanResponse): void;
}

const scope = self as unknown as WorkerScope;

scope.onmessage = (event) => {
  const request = event.data;
  try {
    if (request.type === "init") {
      initSync({ module: request.module });
      scope.postMessage({ id: 0, kind: "ready", error: "" });
      return;
    }
    scope.postMessage({ id: request.id, kind: "report", text: code_scan_job(request.text) });
  } catch (error) {
    scope.postMessage(
      request.type === "init" ? { id: 0, kind: "ready", error: String(error) } : { id: request.id, kind: "error", message: String(error) },
    );
  }
};
