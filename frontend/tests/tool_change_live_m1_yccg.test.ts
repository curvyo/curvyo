// `specs/yccg-cloud` UX review M1 (React #185 on the Operations tab of a cloud-bound machine): the
// footer's publication to the Tool change pane tells its listeners only when a fact or a press
// changed, and the footer's presses keep their identity across renders, so a listener that renders
// the footer again does not publish again.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { type ToolChangeLive, publishToolChangeLive, subscribeToolChangeLive } from "../src/lib/toolChangePane.ts";

const source = (rel: string) => readFileSync(new URL(`../src/${rel}`, import.meta.url), "utf8");

test("m1 a publication equal to the last one tells no listener", () => {
  const stop = () => {};
  const confirm = () => {};
  const retry = () => {};
  const facts = (position: [number, number, number]): ToolChangeLive => ({
    view: null,
    position,
    offset: [0, 0, 0],
    stopped: null,
    owner: true,
    stoppable: true,
    idle: true,
    stop,
    confirm,
    retry,
  });
  let told = 0;
  const off = subscribeToolChangeLive(() => {
    told += 1;
  });
  publishToolChangeLive(facts([1, 2, 3]));
  // A render of the footer makes fresh arrays with the same values: nothing changed.
  publishToolChangeLive(facts([1, 2, 3]));
  publishToolChangeLive(facts([1, 2, 3]));
  assert.equal(told, 1, "the same facts twice are one publication");
  publishToolChangeLive(facts([1, 2, 4]));
  assert.equal(told, 2, "a moved head is published");
  publishToolChangeLive({ ...facts([1, 2, 4]), stop: () => {} });
  assert.equal(told, 3, "a fresh press is a change: the footer must keep its presses stable");
  publishToolChangeLive(null);
  publishToolChangeLive(null);
  assert.equal(told, 4);
  off();
});

test("m1 the footer's presses keep their identity and a fact change publishes no null in between", () => {
  const hook = source("hooks/useMachineControls.ts");
  assert.match(hook, /const command = useCallback\(\(kind: Command\) => latest\.current\.runCommand\(kind\), \[\]\);/);
  assert.match(hook, /const change = useMemo\(\s*\(\) => \(\{/);
  const controls = source("components/panel/MachineControls.tsx");
  assert.match(controls, /const stopPress = useCallback\(\(\) => command\("stop"\), \[command\]\);/);
  const publish = controls.slice(controls.indexOf("publishToolChangeLive({"), controls.indexOf("// The state word after a homing"));
  assert.doesNotMatch(publish.slice(0, publish.indexOf("}, [paired, change")), /return \(\) => publishToolChangeLive\(null\)/);
  assert.match(publish, /if \(!paired\) return undefined;\s*return \(\) => publishToolChangeLive\(null\);\s*\}, \[paired\]\);/);
});
