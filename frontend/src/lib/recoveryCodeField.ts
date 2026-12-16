// The recovery code field's reading in the page (`specs/yccg-cloud/ux-notes.md` 17.5): the text
// regrouped where the person types, and the line under it. The rules are Rust's
// (`recovery_code_text::regroup` and `normalise`); the line's choice is `codeFieldLine`.

import { codeFieldLine } from "@/lib/recoveryCode";
import { recovery_code_normalise, recovery_code_regroup, recovery_code_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The field's text regrouped as typed and the caret after the same characters. */
export function regrouped(text: string, caret: number): { text: string; caret: number } {
  return JSON.parse(recovery_code_regroup(text, Math.max(0, caret))) as { text: string; caret: number };
}

/** The line under the field and why the field's action is greyed. */
export function fieldReading(text: string): { line: string; reason: string } {
  const read = JSON.parse(recovery_code_normalise(text)) as { count: number; foreign: string; reason: string };
  return { line: codeFieldLine(read, recovery_code_text("too-long")), reason: read.reason };
}
