// `specs/0161-cnc-output` CN52 and criterion 146 through the browser's wasm: the Pockets page of
// `cnc_page_v109.curvyo` (Rings, Adaptive with an Offset, two Plunges) exports the bytes the
// native build writes (`cnc_page_v109_pockets.nc`, written by the editor-wasm test
// `cnc_page_format_v109`), and one Engagement edit of a 100 x 100 mm Adaptive Pocket is timed in
// process CPU time and printed. Needs `npm run build:wasm`.

import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

const BINDINGS = path.resolve(import.meta.dirname, "..", "src", "wasm-bindings");
const WASM = path.join(BINDINGS, "curvyo_editor_wasm_bg.wasm");
const FIXTURES = path.resolve(import.meta.dirname, "..", "..", "curvyo-editor-wasm", "tests", "fixtures");

type Session = {
  pages_json: () => string;
  activate_page: (id: string) => boolean;
  add_page_of_kind: (kind: string, profile: string) => string;
  export_job: (projectFile: string) => { bytes: Uint8Array } | undefined;
  set_tool: (tool: string) => string | undefined;
  screen_to_document: (x: number, y: number) => { x: number; y: number; free: () => void };
  pointer_down: (x: number, y: number, shift: boolean, ctrl: boolean, alt: boolean) => void;
  pointer_up: (x: number, y: number, shift: boolean, constrain: boolean, alt: boolean) => void;
  press_operation_kind: (kind: string, shift: boolean) => string | undefined;
  edit_operation_field: (id: string, field: string, text: string) => string;
  edit_cnc_tool: (id: string, field: string, text: string) => string;
  output_group_json: () => string;
};

type Bindings = {
  initSync: (options: { module: BufferSource }) => unknown;
  WasmSession: { new (peer: bigint): Session; open: (peer: bigint, bytes: Uint8Array) => Session };
};

async function bindings(): Promise<Bindings> {
  const b = (await import(path.join(BINDINGS, "curvyo_editor_wasm.js"))) as Bindings;
  b.initSync({ module: readFileSync(WASM) });
  return b;
}

type Page = { id: string; name: string; x: number; y: number };

function pages(session: Session): Page[] {
  return JSON.parse(session.pages_json()) as Page[];
}

test("the v109 Pockets page exports the native build's bytes (CN52)", { skip: !existsSync(WASM) }, async () => {
  const b = await bindings();
  const session = b.WasmSession.open(1n, readFileSync(path.join(FIXTURES, "cnc_page_v109.curvyo")));
  const page = pages(session).find((p) => p.name === "CNC 12");
  assert.ok(page, "the Pockets page");
  assert.equal(session.activate_page(page.id), true);
  const job = session.export_job("");
  assert.ok(job, "Export is enabled");
  const native = readFileSync(path.join(FIXTURES, "cnc_page_v109_pockets.nc"));
  assert.deepEqual(Buffer.from(job.bytes), native, "the wasm bytes are the native golden's");
});

test(
  "one Engagement edit of a 100 mm Adaptive Pocket, timed in wasm (criterion 146, printed)",
  { skip: !existsSync(WASM) },
  async () => {
    const b = await bindings();
    const session = new b.WasmSession(1n);
    const id = session.add_page_of_kind("curvyo.cnc", "");
    assert.notEqual(id, "", "a CNC page");
    session.activate_page(id);
    assert.equal(session.edit_cnc_tool("default", "diameter_mm", "6"), "", "a 6 mm tool");
    const page = pages(session).find((p) => p.id === id);
    assert.ok(page);
    const at = (x: number, y: number) => {
      const point = session.screen_to_document(x, y);
      const out = { x: point.x, y: point.y };
      point.free();
      return out;
    };
    const origin = at(0, 0);
    const right = at(100, 0);
    const down = at(0, 100);
    const px = (mm: number, axis: "x" | "y") =>
      ((mm - (axis === "x" ? origin.x : origin.y)) * 100) /
      (axis === "x" ? right.x - origin.x : down.y - origin.y);
    session.set_tool("rectangle");
    session.pointer_down(px(page.x + 10, "x"), px(page.y + 10, "y"), false, false, false);
    session.pointer_up(px(page.x + 110, "x"), px(page.y + 110, "y"), false, false, false);
    const pocket = session.press_operation_kind("pocket", false);
    assert.ok(pocket, "a Pocket");
    assert.equal(session.edit_operation_field(pocket, "clearing", "adaptive"), "");
    session.output_group_json();
    const before = process.cpuUsage();
    assert.equal(session.edit_operation_field(pocket, "engagement_percent", "16"), "");
    session.output_group_json();
    const used = process.cpuUsage(before);
    const ms = (used.user + used.system) / 1000;
    console.log(`criterion 146 in wasm: one Engagement edit of a 100 x 100 mm Adaptive Pocket, ${ms.toFixed(0)} ms CPU`);
  },
);
