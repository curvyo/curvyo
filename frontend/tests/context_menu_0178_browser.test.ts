// `specs/0178-canvas-context-menu` in the real app (Chromium over DevTools; set
// CURVYO_E2E_BROWSER=/path/to/chromium and build the wasm bindings first): the Edit group at the top
// of the canvas context menu in the Select and Node tools (criteria 1, 2), dimmed states (3, 4, 6),
// Paste at the pointer (4), one History step per item and an unchanged selection (7), Shift+F10,
// focus back on the canvas after the menu closes, and the Pen and Rectangle tools keeping their
// right-click (9). Harness as in `acceptance_0114_canvas_browser.test.ts`; no screenshots are kept.
import assert from "node:assert/strict";
import { spawn, type ChildProcess } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { removeProfile } from "./browser/removeProfile.ts";
import { startVite, stopVite } from "./browser/vite.ts";

const BROWSER = process.env.CURVYO_E2E_BROWSER;
const PORT = 5411;
const ORIGIN = `http://localhost:${PORT}`;
const FRONTEND = path.resolve(import.meta.dirname, "..");
const SCRATCH = path.resolve(FRONTEND, "..", "target", "e2e-0178");
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function waitFor<T>(what: string, probe: () => Promise<T | null>, ms = 60_000): Promise<T> {
  const until = Date.now() + ms;
  while (Date.now() < until) {
    const got = await probe().catch(() => null);
    if (got !== null) {
      return got;
    }
    await sleep(200);
  }
  throw new Error(`timed out waiting for ${what}`);
}


const chromes: ChildProcess[] = [];
process.on("exit", () => chromes.forEach((c) => c.kill("SIGKILL")));

type Reply = { result?: { result?: { value?: unknown }; exceptionDetails?: unknown } };

async function session(profile: string) {
  const portFile = path.join(profile, "DevToolsActivePort");
  rmSync(portFile, { force: true });
  const chrome = spawn(
    BROWSER!,
    ["--headless=new", "--no-first-run", "--no-default-browser-check", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "about:blank"],
    { stdio: "ignore" },
  );
  chromes.push(chrome);
  const port = await waitFor("DevTools port", async () =>
    existsSync(portFile) && readFileSync(portFile, "utf8").includes("\n") ? readFileSync(portFile, "utf8").split("\n")[0] : null,
  );
  const target = await waitFor("page target", async () => {
    const list = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()) as { type: string; webSocketDebuggerUrl: string }[];
    return list.find((t) => t.type === "page") ?? null;
  });
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = reject;
  });
  let id = 0;
  const requests: string[] = [];
  const choosers: number[] = [];
  const pending = new Map<number, (v: Reply) => void>();
  const closers = new Set<() => void>();
  ws.onclose = () => closers.forEach((fail) => fail());
  ws.onmessage = (event) => {
    const msg = JSON.parse(String(event.data)) as {
      id?: number;
      method?: string;
      params?: { request?: { url: string }; backendNodeId?: number };
    };
    if (msg.id !== undefined) {
      pending.get(msg.id)?.(msg as never);
    }
    if (msg.method === "Network.requestWillBeSent" && msg.params?.request) {
      requests.push(msg.params.request.url);
    }
    if (msg.method === "Page.fileChooserOpened" && msg.params?.backendNodeId !== undefined) {
      choosers.push(msg.params.backendNodeId);
    }
  };
  // A call the browser never answers (a crashed or closed page) fails with its name instead of
  // leaving the test pending until its timeout.
  const send = (method: string, params: object = {}) =>
    new Promise<Reply>((resolve, reject) => {
      id += 1;
      const mine = id;
      const timer = setTimeout(() => reject(new Error(`no reply to ${method} in 180 s: ${JSON.stringify(params).slice(0, 200)}`)), 180_000);
      pending.set(mine, (v) => {
        clearTimeout(timer);
        resolve(v);
      });
      closers.add(() => {
        clearTimeout(timer);
        reject(new Error(`the browser closed the connection during ${method}`));
      });
      ws.send(JSON.stringify({ id: mine, method, params }));
    });
  const evaluate = async (expression: string): Promise<unknown> => {
    const out = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (out.result?.exceptionDetails) {
      throw new Error(JSON.stringify(out.result.exceptionDetails));
    }
    return out.result?.result?.value;
  };
  const click = async (x: number, y: number) => {
    for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) {
      await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
    }
    await sleep(300);
  };
  const key = async (k: string, code: number, modifiers = 0) => {
    await send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: k, code: `Key${k.toUpperCase()}`, windowsVirtualKeyCode: code, modifiers });
    await send("Input.dispatchKeyEvent", { type: "keyUp", key: k, code: `Key${k.toUpperCase()}`, windowsVirtualKeyCode: code, modifiers });
    await sleep(400);
  };
  const clickSel = async (sel: string) => {
    const c = JSON.parse(
      (await evaluate(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return 'null';
        e.scrollIntoView({ block: 'center' });
        const b = e.getBoundingClientRect(); return JSON.stringify([b.x + b.width / 2, b.y + b.height / 2]); })()`)) as string,
    ) as [number, number] | null;
    assert.ok(c, `${sel} is on the page`);
    await click(c[0], c[1]);
  };
  /** Presses `sel`, waits for the file chooser and gives it `file`. */
  const choose = async (sel: string, file: string) => {
    const before = choosers.length;
    await clickSel(sel);
    const node = await waitFor("the file chooser", async () => (choosers.length > before ? choosers[choosers.length - 1] : null), 10_000);
    await send("DOM.setFileInputFiles", { files: [file], backendNodeId: node });
    await sleep(1500);
  };
  const tab = async (name: string) => {
    await clickSel(`[role=tab][aria-label^="${name}"]`);
    await sleep(300);
  };
  const statusText = async () =>
    (await evaluate(`[...document.querySelectorAll('[role=status], [role=alert]')].map((e) => e.textContent).join(' | ')`)) as string;
  const dialogText = async () =>
    (await evaluate(`(() => { const d = document.querySelector('[role=alertdialog]'); return d ? d.innerText : ''; })()`)) as string;
  const layerRows = async () =>
    JSON.parse((await evaluate(`JSON.stringify([...document.querySelectorAll('[role=row][aria-level]')].map((r) => r.getAttribute('aria-label')))`)) as string) as string[];
  const close = async () => {
    await sleep(300);
    // Chromium may exit before it answers Browser.close; an unanswered `send` would then wait forever (a passed test
    // hung until its timeout), so the answer is waited for at most 3 s.
    await Promise.race([send("Browser.close"), new Promise((r) => setTimeout(r, 3000))]).catch(() => undefined);
    ws.close();
    await new Promise((r) => {
      if (chrome.exitCode !== null) {
        r(null);
      } else {
        chrome.once("exit", r);
        setTimeout(() => {
          chrome.kill("SIGKILL");
          r(null);
        }, 5000);
      }
    });
  };
  await send("Page.enable");
  await send("Network.enable");
  await send("Page.setInterceptFileChooserDialog", { enabled: true });
  await send("Emulation.setDeviceMetricsOverride", { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
  const chooserCount = () => choosers.length;
  return { send, evaluate, click, key, clickSel, choose, tab, statusText, dialogText, layerRows, close, requests, chooserCount, choosers };
}


// ------------------------------------------------------------------ helpers
type S = Awaited<ReturnType<typeof session>>;
type Pt = [number, number];

async function launch() {
  mkdirSync(SCRATCH, { recursive: true });
  const profile = mkdtempSync(path.join(SCRATCH, "profile-"));
  const vite = startVite(PORT, FRONTEND);
  await waitFor("vite", async () => ((await fetch(ORIGIN)).ok ? true : null));
  const s = await session(profile);
  // A headless browser rejects the copy's system clipboard write without this, and the app then
  // forgets the held copy (ADR 0113 decision 4), as `acceptance_0087_browser` also grants it.
  await s.send("Browser.grantPermissions", { origin: ORIGIN, permissions: ["clipboardReadWrite", "clipboardSanitizedWrite"] });
  await s.send("Page.navigate", { url: `${ORIGIN}/` });
  await waitFor("the app", async () => ((await s.evaluate(`!!document.querySelector('[data-import-button]')`)) ? true : null));
  await sleep(1500);
  const close = async () => {
    await s.close();
    await stopVite(vite, PORT);
    removeProfile(profile);
  };
  return { s, close };
}

const mouse = (s: S, type: string, p: Pt, extra: Record<string, unknown> = {}) => s.send("Input.dispatchMouseEvent", { type, x: p[0], y: p[1], ...extra });
const leftClick = async (s: S, p: Pt) => {
  await mouse(s, "mouseMoved", p);
  await mouse(s, "mousePressed", p, { button: "left", buttons: 1, clickCount: 1 });
  await mouse(s, "mouseReleased", p, { button: "left", buttons: 0, clickCount: 1 });
  await sleep(300);
};
const rightClick = async (s: S, p: Pt) => {
  await mouse(s, "mouseMoved", p);
  await mouse(s, "mousePressed", p, { button: "right", buttons: 2, clickCount: 1 });
  await mouse(s, "mouseReleased", p, { button: "right", buttons: 0, clickCount: 1 });
  await sleep(400);
};
const drag = async (s: S, a: Pt, b: Pt) => {
  await mouse(s, "mouseMoved", a);
  await mouse(s, "mousePressed", a, { button: "left", buttons: 1, clickCount: 1 });
  for (let i = 1; i <= 6; i += 1) await mouse(s, "mouseMoved", [a[0] + ((b[0] - a[0]) * i) / 6, a[1] + ((b[1] - a[1]) * i) / 6], { buttons: 1 });
  await mouse(s, "mouseReleased", b, { button: "left", buttons: 0, clickCount: 1 });
  await sleep(400);
};
const press = async (s: S, k: string, vk: number, modifiers = 0) => {
  await s.send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: k, code: k, windowsVirtualKeyCode: vk, modifiers });
  await s.send("Input.dispatchKeyEvent", { type: "keyUp", key: k, code: k, windowsVirtualKeyCode: vk, modifiers });
  await sleep(350);
};
const esc = (s: S) => press(s, "Escape", 27);
const tool = async (s: S, name: string) => {
  await s.evaluate(`document.querySelector('button[aria-pressed][aria-label^="${name}"]').click()`);
  await sleep(300);
};
/** The canvas box: [x, y, width, height] of the largest canvas. */
const canvasRect = async (s: S) =>
  JSON.parse((await s.evaluate(`JSON.stringify((() => { const r = [...document.querySelectorAll('canvas')].map((c) => c.getBoundingClientRect()).sort((a, b) => b.width * b.height - a.width * a.height)[0]; return [r.x, r.y, r.width, r.height]; })())`)) as string) as number[];
const canvasFocused = async (s: S) =>
  (await s.evaluate(`(() => { const a = document.activeElement; return !!a && (a.tagName === 'CANVAS' || !!a.querySelector('canvas')); })()`)) as boolean;
/** The document's steps. With one object selected the History tab lists that object's steps
 * (`0041`), so the count first presses Document; a script click leaves the focus where it is. */
const historyCount = async (s: S) => {
  const pressed = (await s.evaluate(`(() => { const b = document.querySelector('[aria-label="History scope"] [role=radio][aria-label="Document"]');
    if (!b || b.getAttribute('aria-checked') === 'true') return false; b.click(); return true; })()`)) as boolean;
  if (pressed) await sleep(300);
  return (await s.evaluate(`document.querySelectorAll('[role=list][aria-label=History] [role=listitem]').length`)) as number;
};
interface Row { text: string; key: string; disabled: boolean; opacity: string; keyFont: string; gapRight: number }
const menuRows = async (s: S): Promise<Row[] | null> =>
  JSON.parse(
    (await s.evaluate(`JSON.stringify((() => { const m = document.querySelector('[role=menu]'); if (!m) return null;
      return [...m.querySelectorAll('[role=menuitem]')].map((i) => { const k = i.querySelector('span.ml-auto'); const r = i.getBoundingClientRect(); const kr = k && k.getBoundingClientRect();
        return { text: (i.textContent || '').replace(k ? k.textContent : '', '').trim(), key: k ? k.textContent : '', disabled: i.getAttribute('aria-disabled') === 'true', opacity: getComputedStyle(i).opacity, keyFont: k ? getComputedStyle(k).fontSize : '', gapRight: kr ? Math.round(r.right - kr.right) : -1 }; }); })())`)) as string,
  ) as Row[] | null;
const pressItem = async (s: S, label: string) => {
  const c = JSON.parse(
    (await s.evaluate(`JSON.stringify((() => { const i = [...document.querySelectorAll('[role=menu] [role=menuitem]')].find((e) => (e.textContent || '').trim().startsWith(${JSON.stringify(label)}) && (${JSON.stringify(label)} !== 'Paste' || !(e.textContent || '').includes('as new')));
      if (!i) return null; const b = i.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })())`)) as string,
  ) as Pt | null;
  assert.ok(c, `item ${label} is in the menu`);
  await leftClick(s, c);
  await sleep(300);
};
const clip = async (s: S, p: Pt, r: number) => {
  const out = (await s.send("Page.captureScreenshot", { format: "png", clip: { x: p[0] - r, y: p[1] - r, width: 2 * r, height: 2 * r, scale: 1 } })) as { result?: { data?: string } };
  return out.result?.data ?? "";
};
const withApp = async (fn: (s: S) => Promise<void>) => {
  const { s, close } = await launch();
  try {
    await s.send("Emulation.setDeviceMetricsOverride", { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
    await sleep(500);
    await fn(s);
  } finally {
    await close();
  }
};
const byText = (rows: Row[] | null) => Object.fromEntries((rows ?? []).map((r) => [r.text, r]));

test("0178: the Edit group in Select and Node, Paste at the pointer, one step each, Shift+F10, focus, other tools", { skip: !BROWSER, timeout: 400_000 }, async () => {
  await withApp(async (s) => {
    const [cx, cy, cw, ch] = await canvasRect(s);
    const P = (fx: number, fy: number): Pt => [cx + fx * cw, cy + fy * ch];
    await s.tab("History");
    // Nothing selected, Select tool: Copy, Paste, Duplicate, all dimmed; no Paste as new object.
    await tool(s, "Select");
    await rightClick(s, P(0.7, 0.7));
    let rows = await menuRows(s);
    assert.ok(rows, "criterion 1: the menu opens in the Select tool");
    assert.deepEqual(rows.slice(0, 3).map((r) => r.text), ["Copy", "Paste", "Duplicate"], "criterion 1: the group is first and has no Paste as new object");
    assert.ok(rows.slice(0, 3).every((r) => r.disabled && r.opacity === "0.4"), "criteria 3, 4, 6: dimmed with nothing selected or held");
    assert.deepEqual(rows.slice(0, 3).map((r) => r.key), ["Ctrl+C", "Ctrl+V", "Ctrl+D"], "criterion 2: the keys");
    assert.ok(rows.slice(0, 3).every((r) => r.keyFont === "12px" && r.gapRight >= 0 && r.gapRight <= 12), "criterion 2: 12 px, right-aligned");
    await esc(s);
    assert.equal(await s.evaluate(`!!document.querySelector('[role=menu]')`), false, "Esc closes the menu");
    assert.ok(await canvasFocused(s), "focus is back on the canvas after Esc");
    // Draw a rectangle; it stays selected.
    await tool(s, "Rectangle");
    await drag(s, P(0.2, 0.2), P(0.35, 0.35));
    await tool(s, "Select");
    // A right-click elsewhere does not change the selection; Copy and Duplicate are enabled.
    await rightClick(s, P(0.7, 0.7));
    rows = await menuRows(s);
    let r = byText(rows);
    assert.equal(r["Copy"].disabled, false, "criterion 3: Copy enabled with an object selected (selection kept by the right-click)");
    assert.equal(r["Duplicate"].disabled, false, "criterion 6");
    assert.equal(r["Paste"].disabled, true, "criterion 4: nothing held");
    // Copy: no history step; the menu closes and the canvas has focus.
    const h0 = await historyCount(s);
    await pressItem(s, "Copy");
    assert.equal(await historyCount(s), h0, "criterion 7: Copy is no step");
    assert.ok(await canvasFocused(s), "focus returns to the canvas after an item");
    // Paste at the pointer: the spot changes, one step.
    const spot: Pt = P(0.7, 0.7);
    const before = await clip(s, spot, 60);
    const far = P(0.9, 0.1);
    const farBefore = await clip(s, far, 30);
    await rightClick(s, spot);
    {
    // On failure, say what the copy left behind: its notice and whether the clipboard write was refused.
    const notices = (await s.evaluate(`[...document.querySelectorAll('[role=status], [role=alert]')].map((e) => e.textContent).join(' | ')`)) as string;
    const perm = (await s.evaluate(`navigator.permissions.query({ name: 'clipboard-write' }).then((p) => p.state, (e) => String(e))`)) as string;
    assert.equal(byText(await menuRows(s))["Paste"].disabled, false, `criterion 4: Paste enabled with objects held (notices: ${notices}; clipboard-write: ${perm})`);
  }
    assert.ok(!(await menuRows(s))!.some((x) => x.text === "Paste as new object"), "criterion 5: not with objects held");
    await pressItem(s, "Paste");
    assert.equal(await historyCount(s), h0 + 1, "criterion 7: Paste is one step");
    assert.notEqual(await clip(s, spot, 60), before, "criterion 4: the paste lands at the pointer");
    assert.equal(await clip(s, far, 30), farBefore, "nothing changes far from the pointer");
    // Duplicate: one step.
    await rightClick(s, P(0.8, 0.8));
    const h1 = await historyCount(s);
    await pressItem(s, "Duplicate");
    assert.equal(await historyCount(s), h1 + 1, "criterion 7: Duplicate is one step");
    // Shift+F10 opens the menu with the focus on the canvas; Esc returns the focus.
    await s.evaluate(`[...document.querySelectorAll('canvas')].map((c) => c.closest('[tabindex]')).find(Boolean)?.focus()`);
    await press(s, "F10", 121, 8);
    rows = await menuRows(s);
    assert.ok(rows && rows[0].text === "Copy", "Shift+F10 opens the menu with the Edit group first");
    await esc(s);
    assert.ok(await canvasFocused(s), "focus on the canvas after Shift+F10 and Esc");
    // Node tool: the group is first too.
    await tool(s, "Node");
    await rightClick(s, P(0.7, 0.7));
    rows = await menuRows(s);
    assert.deepEqual((rows ?? []).slice(0, 3).map((x) => x.text), ["Copy", "Paste", "Duplicate"], "criterion 1 in the Node tool");
    assert.ok((rows ?? []).length > 3, "the Node items follow the group");
    await esc(s);
    // Other tools keep their right-click: no menu.
    for (const name of ["Pen", "Rectangle"]) {
      await tool(s, name);
      await rightClick(s, P(0.6, 0.5));
      assert.equal(await s.evaluate(`!!document.querySelector('[role=menu]')`), false, `criterion 9: no menu in the ${name} tool`);
      await esc(s);
    }
  });
});
