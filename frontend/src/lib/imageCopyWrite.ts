import type { WasmSession } from "@/wasm-bindings/curvyo_editor_wasm.js";

import { copyFailureReason, rememberCopy } from "@/lib/imageClipboard";
import { type TraceRunner, createTraceRunner } from "@/lib/traceJobs";
import { clipboard_notice } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** After this long a copy shows "Copying..." (`0087` criterion 14). */
const COPYING_AFTER_MS = 400;

let runner: TraceRunner | null = null;

/** Shows `text` in the canvas notice slot; `alert` for a refusal. */
export type ImageNotice = (text: string, alert?: boolean) => void;

/**
 * The `0087` picture copy, unchanged (Frage 558 B): the topmost selected image as PNG made in the
 * trace worker and written with `navigator.clipboard.write`, the `ClipboardItem` made inside the
 * key press. Only `image/png` goes in the item, never the object marker. No notice for a success
 * (customer rule of 2026-10-31).
 */
export function writeImageCopy(session: WasmSession, notice: ImageNotice, clear: () => void): void {
  const copy = session.image_copy();
  if (!copy) {
    return;
  }
  const { width, height } = copy;
  const rgba = copy.rgba;
  rememberCopy(copy.fingerprint, copy.mask);
  copy.free();
  if (typeof ClipboardItem === "undefined" || !navigator.clipboard?.write) {
    notice(clipboard_notice("newer-browser", ""), true);
    return;
  }
  runner ??= createTraceRunner();
  const png = runner.png(rgba, width, height).then((bytes) => new Blob([bytes as BlobPart], { type: "image/png" }));
  // The item is made inside the key press with a promise, as Safari requires.
  let item: ClipboardItem;
  try {
    item = new ClipboardItem({ "image/png": png });
  } catch (error) {
    notice(clipboard_notice("failed", copyFailureReason(error)), true);
    return;
  }
  let done = false;
  let copyingShown = false;
  const slow = window.setTimeout(() => {
    if (!done) {
      copyingShown = true;
      notice(clipboard_notice("copying", ""));
    }
  }, COPYING_AFTER_MS);
  navigator.clipboard
    .write([item])
    .then(
      // No notice for a successful copy; only the busy line goes.
      () => {
        if (copyingShown) {
          clear();
        }
      },
      (error: unknown) => notice(clipboard_notice("failed", copyFailureReason(error)), true),
    )
    .finally(() => {
      done = true;
      window.clearTimeout(slow);
    });
}
