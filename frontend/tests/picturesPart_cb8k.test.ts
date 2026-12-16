// `specs/cb8k-image-sharpen` slice 4: the picture block on the Image operation. Criteria 31 and 32
// (the Pictures part: list, rows, summaries, the open block only under the open row, Stored
// results once), 33 (no state line; a clone's override row first), 36 (the gradient fills' Dither
// strip never next to a picture's), 37 (the Style tab pointer) and 38 (the picture list's keys,
// its roving stop and the focus after a picture leaves). The views are the session's contract
// fixtures (`curvyo-editor-wasm/tests/fixtures/`).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { decodeAdjustmentsText, type AdjustmentsView } from "../src/lib/adjustmentsView.ts";
import { decodeOperationsText } from "../src/lib/operationsView.ts";
import {
  decodePicturesPart,
  decodePointerText,
  focusAfterLeave,
  pictureRowKey,
  pictureStop,
  type PicturesPart,
} from "../src/lib/picturesView.ts";

const FIXTURES = new URL("../../curvyo-editor-wasm/tests/fixtures/", import.meta.url);
const text = (path: string) => readFileSync(new URL(path, FIXTURES), "utf8");
const part = (): PicturesPart => {
  const decoded = decodePicturesPart(JSON.parse(text("pictures_view/three_sources.json")));
  assert.ok(decoded);
  return decoded;
};
const group = (name: string): AdjustmentsView => {
  const decoded = decodeAdjustmentsText(text(`adjustments_view/${name}.json`));
  assert.ok(decoded, name);
  return decoded;
};

type Server = { ssrLoadModule(url: string): Promise<Record<string, unknown>>; close(): Promise<void> };
let server: Server;

before(async () => {
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as Server;
  // Slice 6 (criterion 51): the strips are behind the Advanced fold; these renders open it first.
  ((await server.ssrLoadModule("/src/lib/advancedFold.ts")).setAdvancedOpen as (open: boolean) => void)(true);
});

after(async () => {
  await server.close();
});

/** Every command of the group or a row does nothing; `view` is the open picture's group. */
function adjustApi(view: AdjustmentsView | null) {
  return new Proxy(
    {},
    {
      get: (_t, key) =>
        key === "view" ? view : key === "pointer" ? null : key === "ai" ? null : key === "cropBarRow" ? null : () => false,
    },
  );
}

async function renderPart(picture: PicturesPart, view: AdjustmentsView | null): Promise<string> {
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const mod = await server.ssrLoadModule("/src/components/panel/PicturesPart.tsx");
  const row = { id: { peer: "1", counter: 7 }, name: "Image 1" };
  const node = react.createElement(
    (await server.ssrLoadModule("/src/lib/picturesContext.ts")).PicturesContext as never,
    { value: { adjust: adjustApi(view), onToggleBeforeAfter: () => undefined, onReturnFocus: () => undefined } } as never,
    react.createElement(mod.PicturesPart as never, { row, part: picture, onReturnToRow: () => undefined } as never),
  );
  return dom.renderToString(react.createElement(tooltip.TooltipProvider as never, null, node as never));
}

test("cb8k 31, 32: the Pictures part lists each picture with its summary, one Tab stop, the block under the open row only", async () => {
  const html = await renderPart(part(), group("preset_photo"));
  assert.match(html, /role="list"[^>]*aria-label="Pictures in Image 1"/);
  assert.match(html, />Pictures</);
  assert.equal(html.match(/data-picture-row="/g)?.length, 3);
  assert.equal(html.match(/data-picture-block=""/g)?.length, 1, "only the open row has a block");
  const open = html.indexOf('data-picture-row="1"');
  const block = html.indexOf("data-picture-block");
  assert.ok(open < block && block < html.indexOf('data-picture-row="2"'), "the block sits under its row");
  assert.match(html, /Adjustments of Photo 1/);
  assert.match(html, /Original&#x27;s · Expert · Floyd/);
  assert.equal(html.match(/data-picture-row="\d"[^>]*tabindex="0"|tabindex="0"[^>]*data-picture-row/g)?.length, 1, "one Tab stop");
  assert.doesNotMatch(html, /Not engraved yet|Numbers for /, "criterion 33: no state line");
  assert.doesNotMatch(html, /Stored results/, "no stored result in the document");
});

test("cb8k 32: an unreadable picture's row has no chevron state and says Cannot be read; Stored results once, last", async () => {
  const picture = part();
  picture.rows[2] = { ...picture.rows[2], readable: false, summary: "Cannot be read" };
  picture.storedResults = { line: "Stored results 12 MB of 512 MB", warns: false };
  const html = await renderPart(picture, null);
  const third = html.slice(html.indexOf('data-picture-row="2"') - 200);
  assert.doesNotMatch(third.slice(0, third.indexOf("</button>")), /aria-expanded/);
  assert.match(html, /Cannot be read/);
  assert.equal(html.match(/Stored results 12 MB of 512 MB/g)?.length, 1);
  assert.ok(html.lastIndexOf("data-stored-results") > html.lastIndexOf("data-picture-row"));
});

test("cb8k 33: a clone's override row is the first line under the header", async () => {
  const html = await renderPart(part(), group("clone_own"));
  const override = html.indexOf("Original&#x27;s</");
  const preset = html.indexOf('aria-label="Preset"');
  assert.ok(override > html.indexOf("Restore original") && override < preset, "header, override row, Preset strip");
});

test("cb8k 36: the gradient fills' Dither strip and a picture's are never adjacent", async () => {
  const view = decodeOperationsText(text("operations_view/options_image_gradient.json"));
  assert.ok(view);
  const row = view.rows.find((r) => r.pictures !== null);
  assert.ok(row?.pictures);
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const body = await server.ssrLoadModule("/src/components/panel/OperationBody.tsx");
  const mod = await server.ssrLoadModule("/src/components/panel/PicturesPart.tsx");
  const inert = new Proxy({}, { get: () => () => undefined });
  const html = dom.renderToString(
    react.createElement(
      tooltip.TooltipProvider as never,
      null,
      react.createElement(
        (await server.ssrLoadModule("/src/lib/picturesContext.ts")).PicturesContext as never,
        { value: { adjust: adjustApi(group("preset_photo")), onToggleBeforeAfter: () => undefined, onReturnFocus: () => undefined } } as never,
        react.createElement(body.OperationBody as never, {
          row,
          pick: [],
          settings: inert,
          tools: inert,
          onEditMaterial: () => undefined,
          onReturnToRow: () => undefined,
          rowKey: "k",
          onHeight: () => undefined,
        } as never),
      ),
    ),
  );
  const gradient = html.indexOf("Dither for gradient fills");
  const partAt = html.indexOf("data-pictures-part");
  const pictureRow = html.indexOf("data-picture-row");
  const pictureStrip = html.indexOf('aria-label="Dither"', pictureRow);
  assert.ok(gradient > 0, "the gradient fills' strip is labelled");
  assert.ok(gradient < partAt && partAt < pictureRow && pictureRow < pictureStrip, "hairline, Pictures and the row lie between");
  assert.ok(html.indexOf(">Pictures<", partAt) < pictureRow);
});

test("cb8k 37: the pointer shows the summary, where it burns and the jump; no button outside an operation", async () => {
  const pointer = decodePointerText(text("pictures_view/pointer_on_laser_page.json"));
  assert.ok(pointer);
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const mod = await server.ssrLoadModule("/src/components/panel/AdjustmentsPointer.tsx");
  const render = (p: typeof pointer) =>
    dom.renderToString(
      react.createElement(tooltip.TooltipProvider as never, null, react.createElement(mod.AdjustmentsPointer as never, { pointer: p, onShow: () => undefined } as never)),
    );
  const html = render(pointer);
  assert.match(html, /role="group"/);
  assert.match(html, />Adjustments</);
  assert.match(html, /Expert · Floyd/);
  assert.match(html, />Image 1</);
  assert.match(html, /aria-label="Show in Image 1 on Laser 1"[^>]*>[\s\S]*Show in Operations/);
  assert.doesNotMatch(html, /role="radiogroup"|role="spinbutton"|<input/, "no editable control");
  const none = render({ ...pointer, line: "Not in an Image operation", button: null });
  assert.match(none, /Not in an Image operation/);
  assert.doesNotMatch(none, /<button/);
});

test("cb8k 38: the picture list's keys, its roving stop and the focus after a picture leaves", () => {
  assert.deepEqual(pictureRowKey("ArrowDown", 0, 3), { kind: "move", to: 1 });
  assert.equal(pictureRowKey("ArrowDown", 2, 3), null);
  assert.deepEqual(pictureRowKey("ArrowUp", 1, 3), { kind: "move", to: 0 });
  assert.deepEqual(pictureRowKey("Home", 2, 3), { kind: "move", to: 0 });
  assert.deepEqual(pictureRowKey("End", 0, 3), { kind: "move", to: 2 });
  for (const key of ["Enter", " ", "ArrowRight"]) assert.deepEqual(pictureRowKey(key, 0, 3), { kind: "open" });
  assert.deepEqual(pictureRowKey("ArrowLeft", 0, 3), { kind: "fold" });
  assert.deepEqual(pictureRowKey("Escape", 0, 3), { kind: "toOperation" });
  assert.equal(pictureRowKey("a", 0, 3), null);
  const rows = part().rows;
  assert.equal(pictureStop(rows), 1, "the open row");
  assert.equal(pictureStop(rows.map((r) => ({ ...r, open: false }))), 0, "else the first");
  assert.equal(focusAfterLeave(1, 2), 1, "the next row");
  assert.equal(focusAfterLeave(2, 2), 1, "else the previous");
  assert.equal(focusAfterLeave(0, 0), null, "else the operation row");
});
