# Optional browser acceptance checks

Run from the repository root against a running development server. These scripts
use Playwright with Chromium; they do not add a production or CI dependency.
`CURVYO_BROWSER_URL` overrides the default `http://127.0.0.1:5173/`.

The story validation installed tooling under the ignored `target/browser-check`:

```sh
npm install --prefix target/browser-check --no-save --package-lock=false playwright
export PLAYWRIGHT_BROWSERS_PATH="$PWD/target/browser-check/browsers"
node target/browser-check/node_modules/playwright/cli.js install chromium
export NODE_PATH="$PWD/target/browser-check/node_modules"
node frontend/tests/browser/pages.cjs
node frontend/tests/browser/many-pages.cjs
node frontend/tests/browser/snapping.cjs
```

On the minimal validation host Chromium libraries additionally require
`LD_LIBRARY_PATH="$PWD/target/browser-check/runtime/usr/lib"`.
Create `target/browser-check` for screenshots when using another installation.
Only one agent should drive the browser at a time. Screenshots go to
`target/browser-check/pages.png` and `target/browser-check/many-pages.png`.

`pages.cjs` checks the page list, Add, active-frame visibility, rename commit and
Escape/F2 focus, active-only resize, reorder, frame-only state, cancelled grip drag
and deletion protection. The Add page Kind group (Drawing default, Cancel, Add) is covered. `many-pages.cjs` checks
200 rows and frames, first/last activation and a drawing interaction without JS
errors. Its wall-clock duration is an observation; the CPU performance budget is
asserted separately by Rust's `pages::two_hundred_pages_cpu_budget`.

`snapping.cjs` checks dedicated rail navigation, child-icon Shift activation,
keyboard repeat and Shift+Space, collapsed-panel behavior, all target controls,
zone normalization and validation, native field and document undo, and sticky
settings during drawing. Its screenshot is `target/browser-check/snapping-verified.png`.

`snapping-feedback.cjs` covers PR225 axes (all four masks, exported coordinates,
settings persistence/undo), no-button hover and simple-click placement, and Alt
inversion after a Select move has begun including Ctrl+Alt without copying.
Run with the same optional runtime variables as above. Its exported project
checks use Python's standard-library zipfile module; screenshots under
`target/browser-check` include `axes-*-hover.png` and `alt-*-held.png`.

`snapping-creation-alt.cjs` checks temporary inversion in creation contexts,
including key-only hover, Alt held before press, button-down drag, button-up
following placement and Alt while the Width field owns focus. Focused Ctrl+Alt
also preserves the Ctrl aspect toggle, restores exact fields on Alt release and
returns to the unconstrained preview on the next Ctrl tap. It verifies
stored-state/geometry invariants and native lone-Alt menu suppression. Creation
screenshots are written to `target/browser-check/creation-*-alt-held.png`.

### Align, distribute and grid (0061)

`align-distribute.cjs` presses the Select bar's arrange buttons in the running dev server and
reads the positions back from saved projects: align with nothing selected on the second of two
pages (the first page's object stays), one object onto its page, distribute with nothing (n + 1
equal gaps), one (centred) and two (thirds) selected, and Arrange in a grid (linked Rows and
Columns, the "Must be 1 or more." refusal, 2 x 3 with gap 5 in reading order), plus the history
names. Use the Playwright/runtime environment above; screenshots and the saved projects go to
`target/0061-browser/`.

### Measure and dimension (0070)

`measure.cjs` starts its own dev server on port 5179 (or uses `CURVYO_BROWSER_URL`), draws an L
path, a rectangle and a circle, selects the Measure tool with M, measures (readout, nothing
stored), leaves an aligned, horizontal, vertical, radius, diameter (Alt) and angle dimension with
Shift, moves the rectangle and sees its dimensions follow, deletes the path (the angle shows
unlinked) and undoes it, converts a dimension with the Guide button and undoes that. The PR #243
feedback part checks the crosshair and no chip before a pick, a rectangle side, two ellipse axis
ends and a polygon centre as picks, a right click that does nothing, and a resize handle that wins
over a dimension on it. Screenshots go to `target/0070-browser/`.

### Pattern fill (0071)

`pattern-fill.cjs` starts its own dev server on port 5181 (or uses `CURVYO_BROWSER_URL`), draws a
rectangle with an elliptical hole (Difference), chooses Pattern in the Fill kind group, applies
each of the ten generators (a screenshot each, `gen-<id>.png`), edits Spacing with Shift+Arrow and
undoes it, switches Dots and Grid to Shapes and back to Lines, types a margin of 4 mm, exports SVG
from the File tab (the pieces as paths, no `pattern` element, no generator name; saved as
`export.svg`), and converts the pattern to paths and undoes that. Use the Playwright/runtime
environment above; everything goes to `target/0071-browser/`.

### Sketch workbench independent acceptance (0066)

`sketch-acceptance.cjs` exercises real annotation editing, native text undo, conflict
repair and saves `target/0066-browser/independent-circle.curvyo`. Follow it with
`cargo test --offline -p curvyo-document-core --test acceptance_0066_document d01_actual_browser -- --ignored --nocapture`
for the full-precision solved geometry oracle. `sketch-snapping-acceptance.cjs` checks
Point Alt inversion with both stored flags and all four axis masks using saved files.
Use the Playwright/runtime environment above and `CURVYO_BROWSER_URL` for the server.

`sketch-rev3.cjs` (0066 customer revision 3) draws the customer's chain (polyline arc,
tangent line, tangent arc, tangent arc closed on the start), deletes the line, refills it with
a centre-first Arc whose start and end capture the two free endpoints, and checks the saved
graph for four shared arc ends without duplicates; then a point and a segment selected first
get a point-on Coincident. Screenshots go to `target/0066-browser/rev3/`.

`sketch-rev4.cjs` (0066 customer revision 4) checks the two new rail tools after Dimension,
that a rectangle, a polyline ended by Enter and two points each return to Select, then applies
Horizontal distance (40 mm) and Vertical distance (15 mm) to two points selected by Shift-click,
the aligned Dimension to the same two points selected by marquee, and checks the "↔"/"↕" texts
and the saved signed relations. Screenshots go to `target/0066-browser/rev4/`.

`sketch-rev5.cjs` (0066 customer revision 5) draws the customer's quadrilateral with a
horizontal and a vertical distance, checks that the edited dimension line has no gap, runs a
pixel oracle (no dimension-coloured pixel off the expected marks, text boxes masked), drags the
horizontal text far beyond its right point (it stays between the extension lines), then applies
Symmetric about the Y axis picked where the dimension line crosses it and, by rail picks, about
the X axis. `REV5_PHASE=before` only takes screenshots (for a build before the fix).
Screenshots go to `target/0066-rev5/<phase>-*.png`.

`sketch-host-cpu.cjs` opens the generated100-entity `target/0066-runtime/chain.curvyo`
fixture through File/Open and drives real pointer events. Build the frontend with
`npx vite build`, serve with `npx vite preview --host 127.0.0.1 --port 1421`, and use
`CURVYO_BROWSER_URL=http://127.0.0.1:1421/`. It records supported CDP threadTicks
ThreadTime over event→first post-renderLoop rAF, idle intervals separately, cold and
all later samples. This scope includes protocol overhead and may precede paint;
read the acceptance report before interpreting it as a frame budget. Saved geometry
is independently checked by
`cargo test --offline -p curvyo-editor-wasm --test acceptance_0066_chain s15_actual_host -- --ignored --nocapture`.
For a **separate non-gate profiling run**, set `CURVYO_CPU_PROFILE=1` and
`CURVYO_CPU_ARTIFACT=target/0066-browser/host-profile-timing-not-gate.json`.
Do not subtract idle cost or divide multi-frame measurements to claim a pass.

`sketch-remaining-acceptance.cjs` covers analytic variants, typed controls, Polyline,
Fillet invalidation/constraint-ID retention, Reference and actual Save/Open. Optional
`CURVYO_REMAINING_PHASE=fillet` or `reference` selects only that journey; omit for all.
`sketch-geometry-oracles.cjs` independently checks saved analytic dimensions at100%96dpi.
`sketch-clone-acceptance.cjs` exercises Linked clone→Sketch original entry and Radius
edit; verify its saved artifact with
`cargo test --offline -p curvyo-document-core --test acceptance_0066_document d12_actual_browser -- --ignored --nocapture`.

For final complete-frame CPU proof use `sketch-frame-trace.cjs [fixture.curvyo]
[output-directory]` on the production preview, then
`python3 frontend/tests/browser/sketch-frame-trace.py [output-directory]`.
Defaults are the generated chain fixture and `target/0066-browser`. The analyzer
requires20 actual inputs, present renderer-main thread durations, nonoverlapping
tasks and complete canvas+React-overlay Paint; it enforces warmed<16ms with no idle
subtraction, retaining cold separately. Generated traces stay under ignored target.
`CURVYO_0066_HOST_ARTIFACT` selects its saved .curvyo for the ignored native host verifier.

`sketch-field-alt.cjs` covers focused numeric-field key-only Alt and saved typed
geometry in both stored states. `ruler-view-acceptance.cjs` tests actual mounted
pan/zoom/resize/DPR1/2 invalidation on production; `ruler-cache.cjs` separately needs
the development module server to compare60 cached/uncached Canvas2D raster outputs.

Revised Sketch independent host checks (0066, production preview):

```sh
CURVYO_BROWSER_URL=http://127.0.0.1:1421/ NODE_PATH=target/browser-check/node_modules PLAYWRIGHT_BROWSERS_PATH=target/browser-check/browsers LD_LIBRARY_PATH=target/browser-check/runtime/usr/lib node frontend/tests/browser/sketch-revision-independent.cjs
CURVYO_BROWSER_URL=http://127.0.0.1:1421/ NODE_PATH=target/browser-check/node_modules PLAYWRIGHT_BROWSERS_PATH=target/browser-check/browsers LD_LIBRARY_PATH=target/browser-check/runtime/usr/lib node frontend/tests/browser/sketch-revision-source-page.cjs
```

`sketch-rev2-plate.cjs` draws the customer's plate (50 mm, R 25 mm, 25 mm slot 12.5 mm from the
left edge) and writes `target/0066-browser/rev2-ux-fixed/plate.png`.

Run from repository root with the exclusive browser slot. `CURVYO_REVISION_OUTPUT`
optionally changes the default `target/0066-browser/revision-independent` artifact
directory. These use actual menus/input and saved geometry; they do not measure CPU.

Final revised 0066 journeys use `sketch-revision-final-host.cjs`:
`CURVYO_HOST_PHASE=standalone` checks Line→Arc and Arc→Arc identity/geometry;
`contexts` checks fast semantic switches and dimension doubleclick/Escape/reentry;
`fields` checks native input undo/redo, measured Reference and fx; `selection` checks
tied distinct circles, Shift and Ctrl+Alt marquee with unchanged saved intent.
Without a phase it runs reverse endpoint continuations plus the fields journey.
Use the same browser environment above; artifacts default to
`target/0066-browser/revision-final-host` (`CURVYO_REVISION_OUTPUT` overrides).
`sketch-snapping-acceptance.cjs` now checks revised raw Sketch geometry under all eight
Vector snapping flag/mask combinations. Older pre-revision scripts mentioning New,
Active sketch or Alt-snapping are historical and must not be interpreted as current
revised acceptance without updating their contracts.

The current runtime fixtures come from the release tests
`acceptance_0066_{chain,conics,session,revision_runtime}` and are written to
`target/0066-runtime-revision`. Generate current production Node bindings there, then
run `curvyo-editor-wasm/tests/runtime/sketch-{chain,conics,relations,suffix}.cjs` with
that directory as first argument. The suffix runner also executes the tangent-limit
case. Run the explicit ignored native artifact-verifier tests afterward; execution of
JavaScript or compilation alone is not parity proof. Exact commands/results are in
`specs/0066-constraint-sketcher/acceptance-revision-report.md`.
The complete-frame analyzer uses all19 `rows[1:]` samples after only the first cold
frame; no first-three exclusion. All20 screen inputs and page-placement context are
saved, and its downloaded geometry must pass the explicit native host verifier.

`sketch-rev2-m2.cjs` (0066 revision 2, M2) checks there is no Sketch options bar, the mode
label through six Alt presses, the Tab entry box, the Ctrl lock with its pending Horizontal and
the endpoint capture closing a chain. Screenshots go to `target/0066-browser/rev2-m2/`.

### Drag right after a click (fix/drag-after-click)

`drag-after-click.cjs` starts its own dev server on port 5181 (or uses `CURVYO_BROWSER_URL`),
selects a rectangle with a click and at once (one CDP burst, within the double-click interval)
drags it 100 px: it must move. A real double-click must still enter node editing on a path and
text editing on a text. Screenshots and saved projects go to `target/drag-after-click-browser/`.

### Cooperative editing (0092)

`cooperative-editing.cjs` is the slice 1 journey with two devices: it starts
`target/debug/curvyo-sync-server` (`cargo build -p curvyo-sync-server`) on a free port of
127.0.0.1 with a fresh data directory `target/0092-browser/relay-data`, and the production preview
on port 1421 unless `CURVYO_BROWSER_URL` is set (`npm run build` first). Two browser contexts, A and
B, each with their own storage and in-page keys: A saves and shares (criterion 1), invites (2), B
pastes the link and joins (3); rectangles both ways (6); A's pointer and selection in B (14); "Ben is
editing this" in A (15); A's drag shown live in B and landing as one step (7); B offline with the pill
text within 5 s and B's pointer gone in A (17); three edits each side, then both hold all of them
(18); A removes B, the first 400 ms of the confirm ignored, key epoch 1, B told and given no later
change (32); finally no label or document JSON in the relay's files or log (24). It prints the
observed timings (wall time, not a gate figure). Screenshots and saved files go to
`target/0092-browser/`.

### Workspace (0095)

`workspace.cjs` is the slice 1 journey of the shared workspace, set up like
`cooperative-editing.cjs` (relay on a free port with `target/0095-browser/relay-data`, preview on
port 1421 unless `CURVYO_BROWSER_URL` is set). The browser has no folder access, so each device gets
a faked desktop host (`window.__TAURI_INTERNALS__`, as `acceptance_0087_browser.test.ts`) whose
workspace commands run on real folders under `target/0095-browser/<A|B>/`; zip members are read
with `python3`. A opens an empty folder, creates Lid, Base and Solo, shares Solo on its own, then
shares the workspace: the confirm names Solo as taken in (criteria 25, 42) and Solo's file turns
`share.json` v2. B joins by the `2.` link into an empty folder and receives every file (26 to 28);
A's create, rename, move and delete reach B's disk, the notices name Anna, the deleted file goes to
B's trash and B restores it for both (35 to 40); a rectangle drawn in the open document reaches
the other side both ways (30); A removes B, whose workspace says "Not shared" with its files kept
(43, 44); finally no name or label in the relay's files or log (34). The host commands' Rust side
is covered by the `curvyo-storage-io` and `curvyo-app` tests, not by this journey.

### Own devices (0096)

`own-devices.cjs` is the journey of `specs/0096-own-devices-sync` slice 1, set up like
`workspace.cjs` (a relay on a free port with `target/0096-browser/relay-data`, the preview on
`localhost:1421` unless `CURVYO_BROWSER_URL` is set, a faked desktop host per device whose
workspace and device-group commands run on real folders under `target/0096-browser/<A|B>/`). A
shows a pairing code, B joins with it and both show the same four check words (criteria 1 to 3);
Sync these brings A's workspace to B's Synced workspaces folder (8 to 10); edits reach the other
side both ways (18); switching off names B and B is told, B edits its closed copy, switching on
again offers Connect this folder, which sends B's edit to A without B opening the document (13,
14); Remove, the one-device warning and a scan of the relay's data and log for the names and the
code (23, 24, 28, 30). Run it under `systemd-run --user --scope -p MemoryMax=8G`.

`key-backup.cjs` (needs `wss://`: it puts a TLS proxy in front of the relay and starts its own
preview on port 1422) pairs a browser with a desktop device run on the wasm bindings in node,
backs the browser's keys up with Playwright's virtual authenticator (PRF), clears the site data,
restores the same device without pairing, checks the desktop shows it as a browser under its
name, removes the backup, and checks that a passkey without PRF stores nothing.

### Membership lifecycle (0097)

`membership.cjs` runs a local `curvyo-sync-server` and three browser contexts (Anna, Ben, Cleo)
on a shared document: the second-admin line and Make admin / Make member, the only admin's
refused Leave, a removal with "Check whether I was added back" answering "Not added back yet.",
an add back with Full history and Sync again, a second removal and add back answered with Keep
as it is (Ben left, Anna changes the keys), and a workspace on the faked desktop host
(`support/fake-workspace-host.cjs`, shared with `workspace.cjs`) whose add back has no history
choice. It ends by checking that the relay's data holds no label, name or content. Run it with
the Playwright environment above and `CURVYO_BROWSER_URL` of a production preview; screenshots go
to `target/0097-browser/`.

`fixture-sets-read-only.cjs` checks `specs/0113-fixture-sets-and-pins` criteria 32 and 46 after
the UX review of 2026-11-16: a locked set holder offers no Add slot, and a laser page whose
profile is deleted in the library shows "From the project file. <profile> is not on this
computer." with no "+ Set", no set add bar, no Lock in the rows and no Lock bar. It starts its
own dev server; set `CURVYO_E2E_BROWSER` to a Chromium when Playwright's own is not installed.
Screenshots go to `target/fixture-sets-read-only-browser/`.

### Colour management (0022)

`color-management.cjs` starts its own dev server on port 5188 (or uses `CURVYO_BROWSER_URL`) and
seeds one damaged palette record. It checks the 244 px tab strip and the 224 px area in all three
tabs (the row below does not move), Basic's greyed buttons with "Basic is built in", "1 palette
could not be read.", Copy by pointer leaving the chooser, New palette with typed text kept and the
"Enter a name no other palette has." refusal, arrow keys onto cut palette names keeping the focus,
the cap, Add current color, Alt+Left with its status text, the armed Remove by Delete, a drag with
a visible insertion mark that does not apply, the armed Delete palette (Escape disarms, Basic gets
the focus), and after a reload the palettes kept, Picker as the tab and the damaged record
untouched. The UX review of R1 to R9 (2026-12-09) added the palette row in place in every state
(Add to my palettes at x 96, Delete at x 160), a thread entry's accessible name and the palette
list ending Pick color into palette when opened by key. The UX review of R10 added a model-field drag
committed once at the release (one undo step, redo), Escape dropping a drag, End and Home committed
at the key-up, and a channel's accessible value without a trailing space. Run it under
`systemd-run --user --scope -p MemoryMax=4G`. Screenshots go to
`target/0022-browser/`.
