import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

type Server = {
  ssrLoadModule(url: string): Promise<Record<string, unknown>>;
  close(): Promise<void>;
};
let server: Server;

before(async () => {
  (globalThis as Record<string, unknown>).window ??= {};
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as Server;
});
after(async () => {
  await server.close();
});

test("x0k2 c35 the output group decodes the Reference marks row and its reason", async () => {
  const view = await server.ssrLoadModule("/src/lib/outputView.ts");
  const decode = view.decodeOutputGroup as (
    value: unknown,
  ) => { referenceMarks: { on: boolean; reason: string | null } | null } | null;
  const file = new URL("../../curvyo-editor-wasm/tests/fixtures/output_view/empty.json", import.meta.url);
  const base = (JSON.parse(readFileSync(file, "utf8")) as { output: Record<string, unknown> }).output;
  assert.deepEqual(decode(base)?.referenceMarks, { on: false, reason: null });
  const head = decode({ ...base, referenceMarks: { on: true, reason: "No marks: Start is Head position" } });
  assert.equal(head?.referenceMarks?.reason, "No marks: Start is Head position");
  assert.equal(decode({ ...base, referenceMarks: undefined })?.referenceMarks, null);
});
