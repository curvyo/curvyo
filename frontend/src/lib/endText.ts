// The footer's end word of a stopped job, read from Rust (`curvyo-ui-core::connector_cloud_text`).
import { connector_job_end_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** "Stopped at line 1,204 by Laptop", or without "by ..." when `by` is empty. */
export const stoppedText = (line: number, by: string): string => connector_job_end_text("stopped", line, by, 0);
