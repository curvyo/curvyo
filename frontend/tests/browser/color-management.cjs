// Browser check of the colour block (`specs/0022-color-management`, UX notes U1 to U11), written in
// the UX review of 2026-12-08: the tab strip's width and keys, the 224 px area in all tabs, the
// palette rename typing, focus on a cut chooser name, Copy by pointer and by key, armed removals
// and their status text, Alt+arrow and drag reorder with a visible insertion mark, no palette on a fresh install,
// and palettes kept across a reload with a damaged record left untouched.
// Starts its own dev server on port 5188 unless CURVYO_BROWSER_URL is set; CURVYO_E2E_BROWSER names
// a Chromium. Screenshots: target/0022-browser/.
const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const root = path.resolve(__dirname, '../../..');
const shots = path.join(root, 'target/0022-browser');
fs.mkdirSync(shots, { recursive: true });
const PORT = 5188;
const DAMAGED = 'curvyo.palettes/0b8f5c1e-1d2a-4c3b-9e4f-5a6b7c8d9e0f';

async function waitFor(url) {
  for (let i = 0; i < 300; i += 1) {
    if (await fetch(url).then(() => true, () => false)) return;
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error(`no server at ${url}`);
}

(async () => {
  let url = process.env.CURVYO_BROWSER_URL;
  if (!url) {
    const vite = spawn('npx', ['vite', '--host', '127.0.0.1', '--port', String(PORT), '--strictPort'], { cwd: path.join(root, 'frontend'), stdio: 'ignore', detached: true });
    url = `http://127.0.0.1:${PORT}/`;
    process.on('exit', () => { try { process.kill(-vite.pid, 'SIGKILL'); } catch { /* gone */ } });
    await waitFor(url);
  }
  const browser = await chromium.launch({ headless: true, executablePath: process.env.CURVYO_E2E_BROWSER || undefined, args: ['--no-sandbox', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  try {
    const p = await browser.newPage({ viewport: { width: 1440, height: 1100 } });
    const errors = [];
    p.on('pageerror', (e) => errors.push(e.message));
    await p.addInitScript(([key]) => {
      if (!sessionStorage.getItem('seeded')) {
        sessionStorage.setItem('seeded', '1');
        localStorage.setItem(key, 'garbage{');
      }
    }, [DAMAGED]);
    await p.goto(url, { waitUntil: 'networkidle' });
    const canvas = await p.locator('canvas[data-state]').boundingBox();
    const rect = async () => {
      await p.getByRole('button', { name: /^Rectangle tool/ }).click();
      await p.mouse.move(canvas.x + 300, canvas.y + 300);
      await p.mouse.down();
      await p.mouse.move(canvas.x + 450, canvas.y + 400, { steps: 5 });
      await p.mouse.up();
      await p.waitForTimeout(200);
    };
    // Focus moves in a frame callback; headless frames can lag behind, so wait for it.
    const focusIs = (name) => p.waitForFunction((n) => document.activeElement?.getAttribute('aria-label') === n, name, { timeout: 3000 });
    const shot = (name) => p.screenshot({ path: path.join(shots, `${name}.png`), clip: { x: 1150, y: 60, width: 290, height: 260 } });

    await rect();
    const strip = p.getByRole('tablist', { name: 'Stroke color' });
    const hex = p.getByRole('textbox', { name: /Stroke color hex/ });
    const pane = p.locator('[role=tabpanel][data-colour-panel]').first();
    const btn = (name) => pane.getByRole('button', { name });
    const cells = pane.getByRole('gridcell');
    const labels = () => cells.evaluateAll((e) => e.map((x) => x.getAttribute('aria-label')));
    const palBtn = pane.locator('[data-palette-button]');
    const palLabel = () => palBtn.getAttribute('aria-label');
    const options = pane.getByRole('option');
    const optionNames = () => options.evaluateAll((e) => e.map((x) => x.getAttribute('aria-label')));
    const labelOf = (i) => `Thread ${1000 + i}, #${(i).toString(16).toUpperCase().padStart(2, '0')}${(255 - i).toString(16).toUpperCase().padStart(2, '0')}${(i % 7).toString(16).toUpperCase().padStart(2, '0')}FF`;
    const status = () => pane.locator('[role=status]').first().textContent();

    // U1, U3: the strip is as wide as the hex field's column; the row below does not move.
    const stripBox = await strip.boundingBox();
    const hexBox = await hex.boundingBox();
    assert.equal(Math.round(stripBox.width), 244);
    assert.equal(Math.round(stripBox.x + stripBox.width), Math.round(hexBox.x + hexBox.width));
    const below = () => pane.evaluate((x) => Math.round(x.nextElementSibling.getBoundingClientRect().y));
    const rows = [];
    for (const tab of ['Picker', 'Palette', 'History']) {
      await strip.getByRole('tab', { name: tab }).click();
      assert.equal(Math.round((await pane.boundingBox()).height), 224, tab);
      rows.push(await below());
    }
    assert.equal(new Set(rows).size, 1, `row below moves: ${rows}`);
    assert.equal(await pane.textContent(), 'This projectNo colors yet.All projectsNo colors yet.');

    // R1 (criteria 41, 42): no palette exists on a fresh install; the buttons say "No palette";
    // U10: the damaged record is counted.
    await strip.getByRole('tab', { name: 'Palette' }).click();
    assert.match(await pane.textContent(), /No palettes yet\./);
    for (const name of ['Add current color', 'Remove color', 'Copy palette', 'Add to my palettes', 'Rename palette (F2)', 'Delete palette', 'Export palette…']) {
      assert.equal(await btn(name).getAttribute('aria-description'), 'No palette', name);
    }
    assert.equal(await btn('Import palette…').getAttribute('aria-description'), null);
    // U22: every palette-row button is in place in every state, Delete last at x 160.
    const xOf = (name) => btn(name).evaluate((b) => Math.round(b.getBoundingClientRect().x - b.closest('[data-colour-panel]').getBoundingClientRect().x));
    assert.deepEqual(await Promise.all(['Import palette…', 'Export palette…', 'Copy palette', 'Add to my palettes', 'Rename palette (F2)', 'Delete palette'].map(xOf)), [0, 32, 64, 96, 128, 160]);
    assert.equal(await pane.getByRole('grid').count(), 0);
    assert.match(await pane.textContent(), /1 palette could not be read\./);

    // U8: New opens Rename and typing keeps every letter (the field selected its text on every
    // render before); Copy by pointer returns the focus to the canvas.
    await btn('New palette').click();
    const field = pane.getByRole('textbox', { name: 'Palette name' });
    await field.waitFor();
    await p.keyboard.type('A very long workshop name');
    await p.keyboard.press('Enter');
    await focusIs('Palette, A very long workshop name');
    await shot('renamed');
    await btn('Copy palette').click();
    await p.waitForTimeout(300);
    assert.equal(await p.evaluate(() => document.activeElement?.hasAttribute('data-palette-button')), false);

    // U22: the palette button opens the list in place; keys move, a letter jumps, Escape closes.
    assert.equal(await palLabel(), 'Palette, A very long workshop name copy');
    assert.equal(await btn('Add to my palettes').getAttribute('aria-description'), 'Already in my palettes');
    await palBtn.focus();
    await p.keyboard.press('Enter');
    await options.first().waitFor();
    assert.deepEqual(await optionNames(), ['A very long workshop name', 'A very long workshop name copy']);
    assert.equal(Math.round((await pane.boundingBox()).height), 224, 'the list opens in place');
    assert.equal(await pane.getByRole('option', { selected: true }).getAttribute('aria-label'), 'A very long workshop name copy');
    await p.keyboard.press('ArrowUp');
    await p.keyboard.press('Enter');
    await focusIs('Palette, A very long workshop name');
    assert.equal(await options.count(), 0, 'a pick closes the list');
    await p.keyboard.press('Alt+ArrowDown');
    await options.first().waitFor();
    await p.keyboard.press('Escape');
    await focusIs('Palette, A very long workshop name');
    assert.equal(await options.count(), 0);
    // Back to the copy.
    await palBtn.click();
    await pane.getByRole('option', { name: 'A very long workshop name copy' }).click();
    assert.equal(await palLabel(), 'Palette, A very long workshop name copy');

    
    // Fill the user palette from the hex field.
    for (const colour of ['D32F2FFF', '1E88E5FF', '388E3CFF', 'FBC02DFF']) {
      await hex.click();
      await hex.fill(colour);
      await hex.press('Enter');
      await btn('Add current color').click();
    }
    assert.deepEqual(await labels(), ['#D32F2FFF', '#1E88E5FF', '#388E3CFF', '#FBC02DFF']);
    assert.equal(await btn('Add current color').getAttribute('aria-description'), 'Already in the palette');

    // U9: Alt+Left moves and says so; a following arm press is said instead of the move.
    await cells.nth(1).focus();
    await p.keyboard.press('Alt+ArrowLeft');
    assert.deepEqual(await labels(), ['#1E88E5FF', '#D32F2FFF', '#388E3CFF', '#FBC02DFF']);
    assert.equal(await status(), 'Moved #1E88E5FF to place 1 of 4.');
    await focusIs('#1E88E5FF');
    await p.keyboard.press('Delete');
    assert.equal(await status(), 'Press again to remove #1E88E5FF');
    assert.equal(await btn('Press again to remove #1E88E5FF').count(), 1);
    await p.waitForTimeout(450);
    await p.keyboard.press('Delete');
    assert.deepEqual(await labels(), ['#D32F2FFF', '#388E3CFF', '#FBC02DFF']);
    await focusIs('#D32F2FFF');

    // U9: a drag shows a visible insertion mark and moves one entry; it never applies.
    const before = await hex.inputValue();
    const a = await cells.nth(0).boundingBox();
    const c = await cells.nth(2).boundingBox();
    await p.mouse.move(a.x + 12, a.y + 12);
    await p.mouse.down();
    await p.mouse.move(a.x + 20, a.y + 12, { steps: 3 });
    await p.mouse.move(c.x + 22, c.y + 12, { steps: 5 });
    const mark = await pane.locator('[role=grid] > span.w-0\\.5').evaluate((m) => getComputedStyle(m).backgroundColor);
    assert.notEqual(mark, 'oklch(0.97 0 0)', 'insertion mark is near white');
    await shot('drag');
    await p.mouse.up();
    assert.deepEqual(await labels(), ['#388E3CFF', '#FBC02DFF', '#D32F2FFF']);
    assert.equal(await hex.inputValue(), before);

    // U7: Delete on the chooser cell arms, Escape disarms, the second press deletes; the next palette
    // is active with the focus on its cell (criterion 16, U31).
    await palBtn.focus();
    await p.keyboard.press('Delete');
    assert.equal(await status(), 'Press again to delete A very long workshop name copy');
    await p.keyboard.press('Escape');
    assert.equal(await btn(/^Press again/).count(), 0);
    await p.keyboard.press('Delete');
    await p.waitForTimeout(450);
    await p.keyboard.press('Enter');
    await focusIs('Palette, A very long workshop name');
    assert.equal(await palLabel(), 'Palette, A very long workshop name');

    // Slice 2 (U14 to U19): refusals, import with a report, the cap, the export round trip.
    assert.equal(await btn('Export palette…').getAttribute('aria-description'), 'The palette is empty');
    const pick = async (how, name, body) => {
      const [chooser] = await Promise.all([
        p.waitForEvent('filechooser'),
        how === 'key' ? btn('Import palette…').focus().then(() => p.keyboard.press('Enter')) : btn('Import palette…').click(),
      ]);
      await chooser.setFiles({ name, mimeType: 'text/plain', buffer: Buffer.from(body) });
      await p.waitForTimeout(400);
    };
    await pick('pointer', 'bad.gpl', 'not a palette');
    assert.equal(await pane.getByRole('alert').first().textContent(), 'Not a GIMP palette.');
    assert.equal(await palLabel(), 'Palette, A very long workshop name');
    await p.mouse.click(5, 5);
    assert.equal(await pane.getByText('Not a GIMP palette.').count(), 0, 'the next press clears the notice');
    const chart = ['GIMP Palette', 'Name: Sample chart', 'Columns: 10', '#'];
    for (let i = 0; i < 120; i += 1) chart.push(...(i === 60 ? ['# curvyo: entry maker=Madeira%20Polyneon code=1147'] : []), `${String(i).padStart(3)} ${String(255 - i).padStart(3)} ${String(i % 7).padStart(3)}\tThread ${1000 + i}`);
    chart.push('  0 255   0\tDuplicate', 'nonsense');
    await pick('key', 'chart.gpl', `${chart.join('\n')}\n`);
    await focusIs('Palette, Sample chart');
    assert.equal(await cells.count(), 120);
    await pane.getByText('1 unreadable, 1 duplicate').waitFor();
    assert.match(await pane.locator('[role=status]').last().textContent(), /^Imported 120 colors\. 1 line could not be read\./);
    await shot('imported');
    // R2 (criteria 47, 51, UX notes U23, U24): the grid scrolls inside its 5-row viewport, Page Down
    // moves one view, an entry gets a name that is its tooltip and accessible name.
    {
      const viewport = pane.locator('[role=grid]').locator('xpath=..');
      const sizes = await viewport.evaluate((v) => ({ h: v.clientHeight, sh: v.scrollHeight }));
      assert.equal(sizes.h, 120);
      assert.equal(sizes.sh, 12 * 24, 'every row is rendered, the scrollbar is exact');
      assert.equal(Math.round((await pane.boundingBox()).height), 224, 'the block does not grow');
      await cells.first().focus();
      await p.keyboard.press('PageDown');
      await focusIs(labelOf(50));
      // U30: a thread entry names its thread between name and hex.
      assert.equal(await cells.nth(60).getAttribute('aria-label'), 'Thread 1060, Madeira Polyneon 1147, #3CC304FF');
      // U30: applying the entry puts its thread in the Color row (Spool glyph, description), and a
      // colour without a thread takes it away again.
      const hexField = p.getByRole('textbox', { name: /Stroke color hex/ });
      await cells.nth(60).focus();
      await p.keyboard.press('Enter');
      await p.waitForFunction(() => document.querySelectorAll('[data-thread-glyph]').length >= 1, null, { timeout: 3000 });
      assert.equal(await hexField.getAttribute('aria-description'), 'Thread: Madeira Polyneon 1147, Thread 1060');
      await cells.nth(61).focus();
      await p.keyboard.press('Enter');
      await p.waitForFunction(() => document.querySelectorAll('[data-thread-glyph]').length === 0, null, { timeout: 3000 });
      assert.equal(await hexField.getAttribute('aria-description'), null);
      await p.keyboard.press('End');
      await focusIs(labelOf(119));
      const inView = await viewport.evaluate((v) => {
        const cell = document.activeElement.getBoundingClientRect();
        const box = v.getBoundingClientRect();
        return cell.top >= box.top - 1 && cell.bottom <= box.bottom + 1;
      });
      assert.ok(inView, 'the focused cell is kept in view');
      await p.keyboard.press('Home');
      await focusIs(labelOf(0));
      await p.keyboard.press('F2');
      const nameField = pane.getByRole('textbox', { name: /^Name of #/ });
      await nameField.waitFor();
      await p.keyboard.type('Cardinal');
      await p.keyboard.press('Enter');
      await focusIs('Cardinal, #00FF00FF');
      assert.equal(await btn('Rename color (F2)').getAttribute('aria-description'), null);
      // An empty text clears the name.
      await p.keyboard.press('F2');
      await nameField.waitFor();
      await p.keyboard.press('Control+a');
      await p.keyboard.press('Backspace');
      await p.keyboard.press('Enter');
      await focusIs('#00FF00FF');
      await p.keyboard.press('F2');
      await p.keyboard.type('Cardinal');
      await p.keyboard.press('Enter');
      await shot('scrolled');
    }
    // The exported file reads back with the same colours (criterion 32).
    {
      const [download] = await Promise.all([p.waitForEvent('download'), btn('Export palette…').click()]);
      assert.equal(download.suggestedFilename(), 'Sample chart.gpl');
      const text = fs.readFileSync(await download.path(), 'utf8');
      const lines = text.trim().split('\n');
      assert.equal(lines.length, 4 + 120 + 1, 'the thread entry has its curvyo line');
      assert.equal(lines[4], '  0 255   0\tCardinal');
    }

    // R3 (criteria 54, 55): a translucent entry is flattened onto white and the notice counts it.
    {
      await hex.click();
      await hex.fill('2F6FEE50');
      await hex.press('Enter');
      await btn('Add current color').click();
      const [download] = await Promise.all([p.waitForEvent('download'), btn('Export palette…').click()]);
      const text = fs.readFileSync(await download.path(), 'utf8');
      assert.ok(text.includes('# curvyo: entry rgba=2F6FEE50\n190 210 250\t2F6FEE\n'), text.slice(-200));
      await pane.getByText('1 color flattened onto white', { exact: true }).waitFor();
      assert.match(await pane.locator('[role=status]').last().textContent(), /^1 color flattened onto white\.$/);
      await p.mouse.click(5, 5);
      assert.equal(await pane.getByText('1 color flattened onto white', { exact: true }).count(), 0, 'the next press clears it');
    }

    // R4 (criteria 56 to 58, UX notes U25): Pick color into palette takes a colour from the drawing,
    // appends it, ends picking and leaves the selection alone; a colour already there says so.
    {
      const pick = btn('Pick color into palette');
      const before = await cells.count();
      await pick.click();
      assert.equal(await pick.getAttribute('aria-pressed'), 'true');
      assert.equal(await p.getByRole('button', { name: /^Pick stroke color from the drawing/ }).getAttribute('aria-pressed'), 'false', 'the two eyedroppers exclude each other');
      await p.mouse.move(canvas.x + 375, canvas.y + 350);
      await p.mouse.click(canvas.x + 375, canvas.y + 350);
      await p.waitForTimeout(400);
      assert.equal(await pick.getAttribute('aria-pressed'), 'false', 'picking ended');
      assert.equal(await cells.count(), before + 1, 'one entry added');
      assert.equal(await p.getByRole('tablist', { name: 'Stroke color' }).count(), 1, 'the selection stays');
      // The same colour again: nothing added, the notice says so.
      await pick.click();
      await p.mouse.click(canvas.x + 375, canvas.y + 350);
      await p.waitForTimeout(400);
      assert.equal(await cells.count(), before + 1, 'a colour already there adds nothing');
      await pane.getByText('Already in the palette', { exact: true }).waitFor();
      await p.mouse.click(5, 5);
      // Escape ends picking and changes nothing.
      await pick.click();
      assert.equal(await pick.getAttribute('aria-pressed'), 'true');
      await p.keyboard.press('Escape');
      await p.waitForTimeout(200);
      assert.equal(await pick.getAttribute('aria-pressed'), 'false');
      assert.equal(await cells.count(), before + 1);
      // Opening the palette list, by key too, ends picking (U25).
      await pick.click();
      await palBtn.focus();
      await p.keyboard.press('Enter');
      await options.first().waitFor();
      await p.keyboard.press('Escape');
      await focusIs('Palette, Sample chart');
      assert.equal(await pick.getAttribute('aria-pressed'), 'false', 'the list ended picking');
    }

    // R5 (criteria 59 to 61, UX notes U27): both lists at once, the project's on top; a click on an
    // entry of either list applies it and records it in both.
    {
      await strip.getByRole('tab', { name: 'History' }).click();
      assert.equal(Math.round((await pane.boundingBox()).height), 224);
      const project = pane.getByRole('grid', { name: 'Colors used in this project' }).getByRole('gridcell');
      const app = pane.getByRole('grid', { name: 'Colors used in all projects' }).getByRole('gridcell');
      const names = async (grid) => grid.evaluateAll((e) => e.map((x) => x.getAttribute('aria-label')));
      const tops = await pane.getByRole('group').evaluateAll((e) => e.map((x) => Math.round(x.getBoundingClientRect().top)));
      assert.ok(tops[0] < tops[1], 'the project list is on top');
      const before = await names(project);
      assert.ok(before.length >= 1, 'the colours of this run are in the project list');
      assert.equal((await names(app))[0], before[0]);
      const second = (await names(app))[1];
      await app.nth(1).click();
      await p.waitForTimeout(300);
      assert.equal((await names(project))[0], second, 'moved to the front of the project list');
      assert.equal((await names(app))[0], second, 'and of the app list');
      assert.equal(await names(project).then((l) => l.filter((x) => x === second).length), 1);
      await strip.getByRole('tab', { name: 'Palette' }).click();
    }

    // Criterion 20: palettes are kept across a reload; the damaged record is left byte for byte.
    await p.reload({ waitUntil: 'networkidle' });
    await rect();
    await p.getByRole('tablist', { name: 'Panel' }).getByRole('tab', { name: /Style/ }).click();
    assert.equal(await strip.getByRole('tab', { selected: true }).textContent(), 'Picker');
    await strip.getByRole('tab', { name: 'Palette' }).click();
    await palBtn.click();
    await options.first().waitFor();
    assert.deepEqual(await optionNames(), ['A very long workshop name', 'Sample chart']);
    await p.keyboard.press('Escape');
    assert.equal(await p.evaluate((key) => localStorage.getItem(key), DAMAGED), 'garbage{');

    // Criterion 46: a format 1 record becomes a store file once; the old key is left untouched.
    const legacyId = '6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f';
    const legacyText = JSON.stringify({ format_version: 1, id: legacyId, created: 1, modified: 2, name: 'Migrated', entries: [{ rgba: '#D32F2F80' }, { rgba: '#1E88E5FF' }] }, null, 2) + '\n';
    await p.evaluate(([id, text]) => {
      localStorage.removeItem('curvyo.palettes-store');
      localStorage.setItem(`curvyo.palettes/${id}`, text);
    }, [legacyId, legacyText]);
    await p.reload({ waitUntil: 'networkidle' });
    await rect();
    await p.getByRole('tablist', { name: 'Panel' }).getByRole('tab', { name: /Style/ }).click();
    await strip.getByRole('tab', { name: 'Palette' }).click();
    await palBtn.click();
    await pane.getByRole('option', { name: 'Migrated' }).waitFor();
    await p.keyboard.press('Escape');
    const stored = await p.evaluate((id) => ({ gpl: localStorage.getItem(`curvyo.palettes-gpl/${id}`), old: localStorage.getItem(`curvyo.palettes/${id}`), marker: localStorage.getItem('curvyo.palettes-store') }), legacyId);
    assert.equal(stored.old, legacyText, 'the format 1 record is never written');
    assert.ok(stored.gpl.includes('# curvyo: entry rgba=D32F2F80'), stored.gpl);
    assert.ok(stored.marker.includes('format_version'));

    // R10 (criteria 83 to 88, UX notes U29): the model strip and the value fields in the Picker tab.
    {
      await strip.getByRole('tab', { name: 'Picker' }).click();
      const models = pane.getByRole('radiogroup', { name: 'Stroke color model' });
      await models.waitFor();
      assert.deepEqual(await models.getByRole('radio').evaluateAll((e) => e.map((x) => x.getAttribute('aria-label'))), ['RGB', 'HSL', 'HSV', 'CMYK']);
      assert.equal(await models.getByRole('radio', { name: 'RGB' }).getAttribute('aria-checked'), 'true');
      assert.equal(Math.round((await pane.boundingBox()).height), 224);
      const hexInput = p.getByRole('textbox', { name: /Stroke color hex/ });
      await hexInput.fill('D32F2F');
      await hexInput.press('Enter');
      const field = (name) => pane.getByRole('spinbutton', { name });
      await field('Stroke red').waitFor();
      assert.equal(await field('Stroke red').getAttribute('aria-valuenow'), '211');
      const boxes = await Promise.all(['Stroke red', 'Stroke green', 'Stroke blue'].map((n) => field(n).boundingBox()));
      const left = boxes[0].x;
      assert.deepEqual(boxes.map((b) => Math.round(b.width)), [76, 76, 76]);
      assert.deepEqual(boxes.map((b) => Math.round(b.x - left)), [0, 84, 168]);
      // U29: strip at y 124, row 1 at y 160, inside the 224 px.
      const paneBox = await pane.boundingBox();
      const stripBox2 = await models.boundingBox();
      assert.deepEqual([Math.round(stripBox2.y - paneBox.y), Math.round(boxes[0].y - paneBox.y), Math.round(stripBox2.height)], [124, 160, 28]);
      // The model is one choice for both blocks.
      await models.getByRole('radio', { name: 'HSL' }).click();
      await field('Stroke hue').waitFor();
      assert.equal(await field('Stroke hue').getAttribute('aria-valuenow'), '0');
      assert.equal(await field('Stroke saturation').getAttribute('aria-valuenow'), '65');
      assert.equal(await field('Stroke lightness').getAttribute('aria-valuenow'), '51');
      assert.equal(Math.round((await pane.boundingBox()).height), 224, 'changing the model moves nothing');
      // A typed value commits on Enter and undoes in one step.
      await field('Stroke hue').focus();
      await p.keyboard.press('Enter');
      await p.keyboard.type('215');
      await p.keyboard.press('Enter');
      await p.waitForFunction(() => document.querySelector('input[aria-label^="Stroke color hex"]')?.value?.startsWith('#') && !document.querySelector('input[aria-label^="Stroke color hex"]').value.startsWith('#D32F2F'), null, { timeout: 3000 });
      assert.equal(await field('Stroke hue').getAttribute('aria-valuenow'), '215');
      // UX review of R10 (criterion 84): a drag commits once at the release, End and Home at the
      // key-up, and Escape drops a drag; each commit is one undo step.
      await models.getByRole('radio', { name: 'RGB' }).click();
      const hexNow = () => hexInput.inputValue();
      const nowOf = (name) => field(name).getAttribute('aria-valuenow');
      const typed = await hexNow();
      const drag = async (name, escape) => {
        const box = await field(name).boundingBox();
        await p.mouse.move(box.x + 60, box.y + 14);
        await p.mouse.down();
        await p.mouse.move(box.x + 40, box.y + 14, { steps: 3 });
        await p.mouse.move(box.x + 20, box.y + 14, { steps: 4 });
        if (escape) await p.keyboard.press('Escape');
        await p.mouse.up();
        await p.waitForTimeout(300);
      };
      await drag('Stroke red', false);
      const dragged = await hexNow();
      assert.notEqual(dragged, typed, 'the drag changed the colour');
      assert.equal(await nowOf('Stroke red'), String(parseInt(dragged.slice(1, 3), 16)), 'the release committed');
      assert.equal(await field('Stroke red').getAttribute('aria-valuetext'), await nowOf('Stroke red'), 'no unit, no trailing space');
      await p.keyboard.press('Control+z');
      await p.waitForFunction((t) => document.querySelector('input[aria-label^="Stroke color hex"]')?.value === t, typed, { timeout: 3000 });
      await p.keyboard.press('Control+Shift+z');
      await p.waitForFunction((t) => document.querySelector('input[aria-label^="Stroke color hex"]')?.value === t, dragged, { timeout: 3000 });
      // A plain click sets the value under the pointer and commits it: one undo step.
      {
        const box = await field('Stroke red').boundingBox();
        await p.mouse.click(box.x + box.width / 4, box.y + 14);
        await p.waitForTimeout(300);
        assert.notEqual(await hexNow(), dragged, 'the click set red');
        assert.equal(await nowOf('Stroke red'), String(parseInt((await hexNow()).slice(1, 3), 16)), 'the click committed');
        await p.keyboard.press('Control+z');
        await p.waitForFunction((t) => document.querySelector('input[aria-label^="Stroke color hex"]')?.value === t, dragged, { timeout: 3000 });
      }
      await drag('Stroke red', true);
      assert.equal(await hexNow(), dragged, 'Escape dropped the drag');
      await field('Stroke green').focus();
      await p.keyboard.press('End');
      await p.waitForFunction(() => document.querySelector('[role=spinbutton][aria-label="Stroke green"]')?.getAttribute('aria-valuenow') === '255', null, { timeout: 3000 });
      assert.equal((await hexNow()).slice(3, 5), 'FF');
      await p.keyboard.press('Home');
      await p.waitForFunction(() => document.querySelector('[role=spinbutton][aria-label="Stroke green"]')?.getAttribute('aria-valuenow') === '0', null, { timeout: 3000 });
      await p.keyboard.press('Control+z');
      await p.waitForFunction(() => document.querySelector('[role=spinbutton][aria-label="Stroke green"]')?.getAttribute('aria-valuenow') === '255', null, { timeout: 3000 });
      await p.keyboard.press('Control+Shift+z');
      await models.getByRole('radio', { name: 'HSL' }).click();
      // A held arrow key is one undo step: the repeats preview, the key-up commits.
      await models.getByRole('radio', { name: 'RGB' }).click();
      await field('Stroke red').waitFor();
      const redBefore = await field('Stroke red').getAttribute('aria-valuenow');
      await field('Stroke red').focus();
      // Key repeat comes every 30 ms or so; a tick is shown once per frame, as for the Width field.
      for (let i = 0; i < 4; i += 1) {
        await p.keyboard.down('ArrowUp');
        await p.waitForTimeout(50);
      }
      await p.keyboard.up('ArrowUp');
      await p.waitForFunction(([name, was]) => document.querySelector(`[aria-label="${name}"]`)?.getAttribute('aria-valuenow') === String(Number(was) + 4), ['Stroke red', redBefore], { timeout: 3000 });
      await p.keyboard.press('Control+z');
      await p.waitForFunction(([name, was]) => document.querySelector(`[aria-label="${name}"]`)?.getAttribute('aria-valuenow') === was, ['Stroke red', redBefore], { timeout: 3000 });
      // CMYK: no profile, then the reference profile through the file dialog.
      await models.getByRole('radio', { name: 'CMYK' }).click();
      await pane.getByRole('group', { name: 'CMYK (no profile)' }).waitFor();
      assert.equal(await pane.locator('[data-profile-line]').textContent(), 'No profile');
      // U29: profile line x 84 to 180, Forget 184 to 212, Load 216 to 244 (row 2).
      const spanOf = (loc) => loc.evaluate((e) => { const b = e.getBoundingClientRect(); const o = e.closest('[data-colour-panel]').getBoundingClientRect(); return [Math.round(b.x - o.x), Math.round(b.right - o.x)]; });
      assert.deepEqual(await Promise.all([spanOf(pane.locator('[data-profile-line]')), spanOf(btn('Forget profile')), spanOf(btn('Load CMYK profile…'))]), [[84, 180], [184, 212], [216, 244]]);
      assert.equal(await btn('Forget profile').getAttribute('aria-disabled'), 'true');
      assert.equal(await btn('Forget profile').getAttribute('aria-description'), 'No profile loaded');
      const fixture = path.join(root, 'curvyo-ui-core/tests/fixtures/icc/reference-cmyk.icc');
      const junk = path.join(shots, 'junk.icc');
      fs.writeFileSync(junk, 'not a profile');
      const choose = async (file) => {
        const [chooser] = await Promise.all([p.waitForEvent('filechooser'), btn('Load CMYK profile…').click()]);
        await chooser.setFiles(file);
      };
      await choose(junk);
      await p.getByText('Not a CMYK profile.').first().waitFor();
      assert.equal(await pane.locator('[data-profile-line]').textContent(), 'No profile', 'a refusal changes nothing');
      await choose(fixture);
      await pane.getByRole('group', { name: 'CMYK, Curvyo reference CMYK' }).waitFor();
      assert.equal(await pane.locator('[data-profile-line]').textContent(), 'Curvyo reference CMYK');
      assert.equal(await pane.locator('[data-profile-line]').evaluate((e) => e.getBoundingClientRect().width <= 96), true);
      // The choice is kept per app: it is still there after a reload.
      await p.reload({ waitUntil: 'networkidle' });
      await rect();
      await p.getByRole('tablist', { name: 'Panel' }).getByRole('tab', { name: /Style/ }).click();
      await strip.getByRole('tab', { name: 'Picker' }).click();
      assert.equal(await pane.getByRole('radiogroup', { name: 'Stroke color model' }).getByRole('radio', { name: 'RGB' }).getAttribute('aria-checked'), 'true', 'the model is session state: RGB again after a reload');
      await pane.getByRole('radiogroup', { name: 'Stroke color model' }).getByRole('radio', { name: 'CMYK' }).click();
      await pane.getByRole('group', { name: 'CMYK, Curvyo reference CMYK' }).waitFor();
      await btn('Forget profile').click();
      await pane.getByRole('group', { name: 'CMYK (no profile)' }).waitFor();
      await p.reload({ waitUntil: 'networkidle' });
      await rect();
      await p.getByRole('tablist', { name: 'Panel' }).getByRole('tab', { name: /Style/ }).click();
      await strip.getByRole('tab', { name: 'Picker' }).click();
      await pane.getByRole('radiogroup', { name: 'Stroke color model' }).getByRole('radio', { name: 'CMYK' }).click();
      await pane.getByRole('group', { name: 'CMYK (no profile)' }).waitFor();
      const kBox = await field('Stroke black').boundingBox();
      assert.equal(Math.round(kBox.y - paneBox.y), 196, 'K is in row 2');
      assert.ok(kBox.y + kBox.height <= paneBox.y + paneBox.height + 0.5, 'everything is inside the 224 px');
      await shot('r10-cmyk');
    }

    assert.deepEqual(errors, []);
    console.log('color-management: ok');
  } finally {
    await browser.close();
  }
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
