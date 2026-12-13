// `specs/aavx-cnc-3d-preview-panel` (criteria 1, 3, 4, 7; UX notes §2 to §7): the pane's
// minimums, its view as the session writes it, the label's place, and what the canvas 3D mode
// left behind.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { CNC_PANE_MINIMUMS, decodeCncPanelView, decodeCncPanelViewText, labelPlace } from "../src/lib/cncPanelView.ts";
import { heldFull, paneLayout, splitAfterDrag } from "../src/lib/fontPreviewLayout.ts";

const source = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");

test("c1 the pane is at least 360 px and the drawing at least 652 px, else it opens Full", () => {
  // 35 % of 1,400 px is 490: a split.
  assert.deepEqual(paneLayout(1_400, 16, false, false, undefined, CNC_PANE_MINIMUMS), { full: false, canSplit: true, width: 490 });
  // 35 % of 1,020 px is 357: held to 360, the drawing keeps 660.
  assert.deepEqual(paneLayout(1_020, 16, false, false, undefined, CNC_PANE_MINIMUMS), { full: false, canSplit: true, width: 360 });
  // 1,000 px would leave the drawing 640, under the play bar's 152 + 488 + 12: Full, no Full view button.
  assert.deepEqual(paneLayout(1_000, 16, false, false, undefined, CNC_PANE_MINIMUMS), { full: true, canSplit: false, width: 1_000 });
  assert.equal(heldFull(false, true, 1_000, 16, CNC_PANE_MINIMUMS), true);
  // A drag holds the drawing at 652 px.
  assert.equal(splitAfterDrag(1_400, 16, 900, CNC_PANE_MINIMUMS), 748 / 1_400);
  // The font preview's rule is unchanged without minimums.
  assert.deepEqual(paneLayout(720, 16, false), { full: false, canSplit: true, width: 282 });
});

test("c3 c7 the pane's view: its own position, readouts, label and markers", () => {
  const view = decodeCncPanelView({
    open: true,
    subject: "Sign · 3 operations",
    fraction: 0.25,
    playing: true,
    enabled: true,
    readout: "2 min 3 s of 7 min 40 s · Z −5.00 mm",
    toolLine: null,
    removed: "Removed: 12.4 cm³",
    building: false,
    label: { text: "Plywood · 18 mm", x: 120.5, y: 300 },
    markers: [{ x: 1, y: 2, text: "Rapid into material at line 412", move: 7 }, { x: 1 }],
  });
  assert.equal(view?.fraction, 0.25);
  assert.deepEqual(view?.label, { text: "Plywood · 18 mm", x: 120.5, y: 300 });
  assert.equal(view?.markers.length, 1);
  assert.deepEqual(decodeCncPanelViewText('{"open":false,"subject":"Sign · 1 operation"}'), {
    open: false,
    subject: "Sign · 1 operation",
    fraction: 1,
    playing: false,
    enabled: false,
    readout: "",
    toolLine: null,
    removed: null,
    building: false,
    label: null,
    markers: [],
  });
  assert.equal(decodeCncPanelViewText("null"), null, "no toggle on this page");
  // The label's left edge 4 px right of the corner, its baseline 4 px above it.
  assert.deepEqual(labelPlace({ x: 100, y: 50 }), { left: 104, bottom: 46 });
});

test("c1 the toggle sits in the Operations tab's top row; c4 the play bar and the canvas lost 3D", () => {
  const section = source("components/panel/OperationsSection.tsx");
  assert.match(section, /<PreviewToggle \/>/);
  const toggle = source("components/cnc3d/PreviewToggle.tsx");
  assert.match(toggle, /aria-label="3D preview"/);
  assert.match(toggle, /if \(!state\.available\) return null;/, "hidden, not disabled, without an operation");
  assert.match(toggle, /aria-disabled=\{!state\.webgl\}/);
  const bar = source("components/PlayBar.tsx");
  assert.doesNotMatch(bar, /Rotate3d|ThreeDToggle|data-slot-3d/);
  assert.match(bar, /const CNC_BAR_MIN = 488;/);
  assert.doesNotMatch(source("components/PageFrames.tsx"), /threeD|ThreeDView/);
});

test("review 1 the device goes to the next session only after an attach on the old one settled", async () => {
  const { attachDevice, deviceState, handOverCncPanel } = await import("../src/lib/cncPanelDevice.ts");
  const log: string[] = [];
  let settle = () => {};
  const old = {
    attach_cnc_panel: () =>
      new Promise<void>((resolve) => {
        settle = () => {
          log.push("attached on old");
          resolve();
        };
      }),
    cnc_panel_continue: () => log.push("old continued"),
  };
  const next = {
    attach_cnc_panel: () => Promise.resolve(),
    cnc_panel_continue: (from: unknown) => log.push(from === old ? "next took it from old" : "next took it"),
  };
  attachDevice(old as never, {} as HTMLCanvasElement, [10, 10], [10, 10], () => {}, () => {});
  assert.equal(deviceState(), "pending");
  const handover = handOverCncPanel(old as never, next as never);
  await Promise.resolve();
  assert.deepEqual(log, [], "the handover waits for the attach");
  settle();
  await handover;
  assert.equal(deviceState(), "ready");
  assert.deepEqual(log, ["attached on old", "next took it from old"]);
});

test("review 2 WebGL 2 is probed once, not on every render", () => {
  const hook = source("hooks/useCncPanel.ts");
  assert.ok(!hook.includes("useRef(probe"), "no probe in a render");
  assert.ok(source("lib/cncPanelDevice.ts").includes("if (webgl2 === undefined)"));
});
