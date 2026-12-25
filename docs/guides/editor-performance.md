# Editor performance on a large project

How to measure the editor on a real project and what the measurement of the customer's
`patches.curvyo` (2026-12-05) found. The project is 36 MB: 44 top-level objects (14 traced outlines
of 600 to 6 400 nodes each, in groups of subpaths), 26 569 nodes in all (about half corner, half
asymmetric), 19 linked clones, 16 unused 1.6 MB pictures in the asset store, two pages.

## How to measure

- `curvyo-editor-wasm/tests/project_profile_cpu_time.rs` (ignored, release): opens a file through
  `Session::open`, the loader the app uses, and drives the session the way the frontend does
  (`pointer_hover`, `pointer_down`, `pointer_up`, `key_down`, `undo`, one `frame_draw_list` plus
  `frame_images` per pointer move) in thread CPU time. It prints one line per selection, gesture
  and zoom. The file comes from `CURVYO_PERF_FILE` and is never committed.
- `curvyo-editor-wasm/tests/large_project_cpu_time.rs` (nightly budget binary): the same shape
  generated, 14 outlines of 1 900 nodes, 20 rectangles, 3 pictures of 1.5 MB, with budgets.
- Stack sampling without `perf`: run the release test binary under `gdb -batch` and send SIGINT
  every 0.3 s (`handle SIGINT stop nopass`, `thread apply all bt 40`, `continue`); count the frames
  that are on the sampled stacks. ptrace of a foreign process is refused here, so gdb starts the
  binary itself.

## Measured, native release, thread CPU time, default zoom, 1600 x 1000 canvas (ms)

| Interaction | Before | After |
|---|---|---|
| Frame at rest (30 000 triangles, 61 layers) | 13 to 18 | 12 to 17 (second frame 9 to 11) |
| One small object: pointer down / drag frame / release (move) | 25 / 12 / 102 | 24 / 11 / 22 |
| One small object: arrow nudge / undo / first frame after undo | 102 / 512 / 122 | 22 / 148 / 33 |
| Biggest outline (6 376 nodes): down / drag frame | 43 / 18 | 28 / 15 |
| Biggest outline: release of move / scale / rotate | 188 / 284 / 237 | 57 / 79 / 74 |
| Biggest outline: nudge / undo / first frame after undo | 122 / 547 / 103 | 42 / 264 / 37 |
| Everything selected (109 objects): down / release of move | 109 / 277 | 31 / 63 |
| Everything selected: release of scale or rotate (zoomed out to see all) | 165 / 154 | 38 / 39 |
| Everything selected: nudge / undo of the nudge | 192 / 700 | 109 / 657 |

Zoomed out so that the whole content is on screen (157 layers, 48 000 to 63 000 triangles) a frame
at rest costs 19 to 26 ms and a drag frame 18 to 24 ms; they did not change.

## Causes

1. **Loro's decoded-value cache holds 2 048 containers.** A document opened from a file is a lazily
   loaded snapshot; the session reads every object after every commit and every undo, and a project
   of 26 000 nodes has more containers than the cache, so each read decoded the snapshot's blocks
   again (half the samples were in `loro_kv_store`). `Document` now raises the limit
   (`DECODED_VALUE_CACHE_LIMIT`, `document.rs`). This took the commit of a move from 100 to 280 ms
   to 22 to 80 ms and the first frame after an undo from 100 to 120 ms to 35 to 45 ms; the press of
   a drag with a large selection also got faster (snapping reads the objects).
2. **Every frame deep-copied every path twice** (`live_node_drag_paths_in` and `control_view`) for
   tools that never read the copies. Only the Node tool, and the Select tool with the path
   direction view on, build them now (`draw.rs`).
3. **The frame asked the document for its pages a dozen times**, each a walk of the root map and
   the tree. The session keeps them per document version (`Session::pages_now`).
4. **Undo read every object to repair clones** whether or not a clone's original was removed
   (`clone_repair.rs`); it reads them only when one is.

## What is left

- A commit still re-reads the whole document (`ObjectCache`): 15 ms for a small move, 40 to 60 ms
  with a 6 000-node outline, 100 ms and more when all 26 000 nodes are written. Patching the cached
  read for the objects the command names is the next step (no format change).
- Undo of a step that writes 26 000 nodes costs 0.65 s (`restore_step`); undo of a small step 0.15
  to 0.26 s, most of it the same full read.
- A drag frame tessellated everything in view again (15 to 24 ms on this file): fixed, see
  "Pointer latency" below.
- The press of a drag built the snapping index of every object (25 ms here): fixed, see
  "Pointer latency, round 2" below.
- Open: 0.45 s native (unpack 0.26 s, the rest validation), before the first frame.
- Not slow: the 16 pictures are in the asset store only, no object draws them, so nothing is
  decoded or uploaded.

## Idle CPU (2026-12-06)

An editor with nothing happening must do (almost) nothing. Measured in headless Chromium
(SwiftShader, 1600 x 1000, `patches.curvyo` open, 10 s at rest, CPU of all browser processes from
`/proc`; the GPU process is the software rasteriser):

| | Before | After |
|---|---|---|
| Frames submitted to the GPU | every frame (about 20 per s, limited by the rasteriser) | 0 |
| All processes, ms of CPU per s | 3 758 (GPU process 3 606, renderer 148) | 166 (GPU process 20, renderer 145) |
| Main thread JS, ms per s | 64 | 16 |

Causes:

1. **Two per-frame host calls took the session mutably** and so bumped the frame generation every
   frame (`frame_gate.rs`): `set_handwriting_pause` (the pen feed, every frame) and
   `take_handwriting_notice` (the handwriting frame hook), plus `recovery_changed` (the recovery
   timer, every 250 ms). The frame loop therefore drew and submitted a full frame all the time, on
   any document. `TrackedSession::set_handwriting_pause_if_changed`, `take_handwriting_notice_quiet`
   and `recovery_changed_quiet` keep the generation still. Find such a call with the probe's change
   sites: `take_change_sites()` on an idle session must be empty.
2. **Thirteen overlays and hooks each ran their own `requestAnimationFrame` loop** that asked the
   session for a JSON text every frame (pages, placed pages, labels, presence, crop bar, gradient,
   fixture cue ...), which re-read the document's manufacturing records at 60 Hz. They now share
   one loop (`lib/sessionWatch.ts`) that reads only when `frame_state`'s generation or the session
   changed, or every frame while a sync link is up (presence arrives without a document change).

What is left at rest: the render loop's `frame_state` call and the rulers' loop (cheap, every
frame), two 50 ms timers (the sync clock and the workspace hand-outs, `useCollaboration`,
`useWorkspaceSync`), a 250 ms recovery and workspace timer, a 1 s dirty read, and the browser's own
60 Hz frame production while a `requestAnimationFrame` callback is pending (about 70 ms per s of
main thread in Chromium).

Measure it on a machine: `tools/perf/measure.py --desktop` (add `WEBKIT_DISABLE_DMABUF_RENDERER=1`
where the driver needs it) and read the `idle-empty` scenario's frames and CPU columns, or open the
file and watch `top -H -p $(pgrep curvyo-app)` for ten seconds.

## Pointer latency (2026-12-06)

Everything that follows the pointer (hover, move, scale, node editing, marquee, pan) trailed it on
`patches.curvyo`. Nothing delays input on purpose: a pointer move goes into the session at once
(no timer, no debounce, no easing) and the next animation frame draws it. The lag was work done
again on every move and every frame.

How to measure:

- `project_profile_cpu_time::pointer_following` (ignored, release, `CURVYO_PERF_FILE`): per
  pointer move and frame, native thread CPU time, for hover, move, scale, marquee, pan and the Node
  tool, at the default zoom and zoomed out. `CURVYO_PERF_ONLY=move` runs one scenario,
  `CURVYO_PERF_STEPS=600` makes it long enough for stack sampling.
- Headless Chromium (SwiftShader, 1600 x 1000) with the file open and real input through CDP
  `Input.dispatchMouseEvent`, each move awaited: moves and frames per second, main-thread time per
  animation frame, the time from a `pointermove` to the end of the frame that drew it, CPU of the
  renderer and GPU process from `/proc`, and a CPU profile per scenario (the wasm keeps its names).
- `large_project_cpu_time::what_follows_the_pointer_draws_only_what_changed` (nightly budget
  binary): the same shape generated, with budgets.

Native, thread CPU time per frame, 1600 x 1000 (ms; default zoom / zoomed out to see all; both
columns built without LTO, the shipped build is faster in both):

| Frame | Before | After |
|---|---|---|
| Hover, nothing selected | 1.2 / 0.9 | 0.3 / 0.4 |
| Move one small object | 14.7 | 1.6 |
| Move the biggest outline (6 376 nodes) | 21.4 / 30.0 | 5.8 / 9.6 |
| Scale the biggest outline | 21.6 / 30.2 | 6.0 / 9.5 |
| Pan (middle button) | 8.9 / 3.6 | 0.6 / 0.6 |
| Node tool, hover or node drag | 17 / 26 | 3.0 / 3.6 |
| Marquee | 0.6 / 1.2 | 0.3 / 0.4 |

Headless Chromium (software GL, so the GPU process, not the page, limits it to 14 to 20 frames per
second in every row, before and after):

| Scenario | Main thread per frame, p50 / p95 ms | Move to end of its frame, p50 / p95 ms | Renderer CPU, ms per s |
|---|---|---|---|
| Hover | 3.1 / 20.0 -> 3.0 / 7.0 | 9.1 / 26.2 -> 7.5 / 11.5 | 460 -> 200 |
| Move the object under the pointer | 26.7 / 36.2 -> 6.7 / 10.5 | 29.4 / 40.5 -> 8.0 / 12.1 | 661 -> 380 |
| Hover, everything selected | 7.0 / 23.3 -> 6.9 / 9.4 | 26.6 / 42.6 -> 17.2 / 23.6 | 671 -> 348 |
| Marquee | 2.8 / 5.0 -> 3.0 / 4.1 | 5.3 / 8.3 -> 3.6 / 5.1 | 368 -> 337 |
| Pan | 3.3 / 5.8 -> 3.3 / 5.0 | 4.0 / 5.7 -> 3.9 / 6.0 | 126 -> 117 |

Causes and fixes:

1. **Every frame of a drag, of the Node tool and of a changed hover or selection tessellated
   every object in view** (60 % of a drag frame was `lyon`'s fill tessellator). The frame's
   artwork now keeps each plain object's layers (`curvyo_render_core::ArtworkCache`,
   `build_artwork_cached`): an object equal to the one drawn in the frame before, at the same
   scale, is copied, not tessellated. Dashes, markers and gradients (frame budgets and the stop
   table), images and frames with clip groups are built as before. The frame after a
   release tessellates no object at rest, and the moved one only where the commit changed it.
2. **A drag frame measured every object's cull box again** (11 %): an object that is still the
   read's is tested by the box measured once per read (`CullBoxes::shows`).
3. **The drag ghost was tessellated in every frame** (7 to 15 %), though it outlines the committed
   objects: kept while the drag goes on (`Session::drag_ghost_list`).
4. **Every pointer move ran the hit test over all objects four times**: the host's
   `pointer_hover` first refreshed the hover at the old position (`modifiers_changed`), then
   hovered at the new one, and `cursor_hint` ran it once for the page edge and once for the
   cursor. `Session::pointer_move` skips the refresh when the modifiers did not change, and the
   page edge test looks at the edge band before it asks for the hit test: two runs are left.
5. **Every pointer move rendered the whole editor in React** (8 to 10 ms of main thread per move
   in Chromium): the corner hint lines were set as a new array each time. `keepLines` keeps the
   held array while the lines are the same.
6. The frame's list grew by reallocation while it was built: it starts with room for a frame
   like the last one.

What is left:

- The object being moved was tessellated in every drag frame, a multi-selection measured its
  group box from the curves on every hit test, the press of a drag built the snapping index of
  every object, and a drag set React state per move: round 2, below.
- Software GL (SwiftShader here, llvmpipe under Xvfb) spends 200 ms of CPU per frame in the GPU
  process on the 8x multisampled canvas, whatever the page does. 4x or no multisampling would be
  cheaper there and changes how edges look: a customer decision, not taken. On a real GPU it does
  not matter; with `WEBKIT_DISABLE_DMABUF_RENDERER=1` the cost per frame follows the canvas's
  pixels (window size times `devicePixelRatio`), not the samples.

On the customer's machine (WebKitGTK, NVIDIA): `WEBKIT_DISABLE_DMABUF_RENDERER=1 python3 -I
tools/perf/measure.py --desktop` for frame pacing and the per-phase times of drawn frames (`rAF
p50`, `per drawn frame`), and by hand: open the file, drag an object, and compare `top -H -p
$(pgrep -f WebKitWebProcess)` during the drag with the build before.

## Pointer latency, round 2 (2026-12-06)

What round 1 left, biggest first. Measured as before: `project_profile_cpu_time::pointer_following`
with two more scenarios, `CURVYO_PERF_ONLY=press` (a press and the first move past the dead zone,
again and again) and `hover-all` (a hover with everything selected), and `CURVYO_PERF_SEL=Heavy`,
`CURVYO_PERF_ZOOM=out` to keep one selection and one zoom for stack sampling.

Native, thread CPU time, 1600 x 1000 (ms; default zoom / zoomed out to see all; both columns built
in one session without LTO from the same tree, the shipped build is faster in both):

| | Before | After |
|---|---|---|
| Press on one small object (pointer down) | 25.0 / 26.3 | 0.9 / 1.8 |
| Press on the biggest outline (6 376 nodes) | 28.8 / 29.3 | 9.0 / 8.9 |
| Press with everything selected (109 objects) | 34.6 / 34.2 | 26.4 / 26.0 |
| First move and frame of a drag: small object | 2.4 / 1.7 | 6.9 / 0.9 |
| First move and frame of a drag: biggest outline | 8.6 / 9.0 | 11.5 / 13.2 |
| First move and frame of a drag: everything selected | 3.9 / 4.3 | 2.9 / 3.0 |
| Scale the biggest outline, frame | 5.9 / 9.2 | 4.0 / 8.0 |
| Hover, biggest outline selected: move + frame | 1.8 + 3.3 / 1.4 + 2.8 | 0.9 + 1.2 / 0.8 + 1.3 |
| Hover, everything selected: move + frame | 2.7 + 4.1 / 2.6 + 5.5 | 1.4 + 2.9 / 1.3 + 4.1 |

Moving one small object (1.4 / 0.5), a marquee (0.3 / 0.4), a pan (0.6 / 0.5) and the Node tool
(2.9 to 4.3) did not change. The frame of a move of the biggest outline (5.5 / 9.4) and of
everything (3.2 / 3.6) are measured again in round 3 below. A press and the first move together went from 27 to 38 ms to 8 to 29
ms, and a press that is released in place (a click) no longer pays for snapping at all.

Causes and fixes:

1. **The press built the snapping targets and sorted their index twice** (70 % of a press was
   `Index::build`, called once for the objects and again after the page lines were added). The
   index is built once, when a probe first reads it (`SnapTargets::index`), from the targets'
   points side by side and by selection instead of a sort at every level (the same tree,
   `snapping/index.rs` tests it against the sorted one). The session gathers the list at the
   first probe, from the read, artwork and clips of the press (`SnappingDrag::gather`): the same
   list, later, and never for a click.
2. **Every box of a path solved every segment for its extrema**: the group box of a
   multi-selection (three times per press, twice per hover), the oriented box of the moved
   object (three times per drag frame), the boxes snapping gathers. A box takes the ends of all
   segments first and solves only the segments whose control points do not lie well inside it
   (`object_bounds::grow_by_segments`): the same box, a property test compares it with the union
   over all segments. The press also copied every object once to look for a handle
   (`selection_handle_under_pointer`); it reads the session's read, where the kept group box
   (`GroupMemo`) is found.
3. **A drag set React state in the editor's root hook on every move**: the live readout (the Δ
   chip that follows the pointer). It lives in a store of its own (`lib/valueStore.ts`) that only
   the chip subscribes to, so a move renders the chip, not the editor. Every other per-move setter
   already keeps its value when nothing changed.

What is left:

- A drag frame of the biggest outline has no single cause beyond that (stack samples): the
  kept layers are copied into the artwork and the artwork into the frame's list (about a
  quarter), the read is
  deep-copied for the decorations (`live_objects_in`) and again where the cull leaves objects
  out (`in_view_of_read`), the transform decoration is computed a second time for the clone
  marks, and the clone previews are resolved per frame.
- The press with everything selected is 26 ms: document reads and copies of the read, spread
  over a dozen callers; the press on the biggest outline is the hit test (9 ms).
- The first move of a drag gathers the snapping targets and builds their index (5 to 11 ms
  together), once per drag.
- **The vertex buffer is still built and uploaded whole in every frame** (`gpu_vertex_upload.rs`).
  Not done: static and dynamic vertices in separate buffers need the frame's draw ranges (image
  splits, clip spans, the gradient attribute buffer that runs parallel to the vertices) rebuilt
  across two buffers in `wasm32`-only code that no native test reaches, and whether the upload
  matters on WebKitGTK with software compositing is not measured. Measure it first:
  `WEBKIT_DISABLE_DMABUF_RENDERER=1 python3 -I tools/perf/measure.py --desktop --gpu-variants
  baseline,reuse-vertex-buffer,cache-vertices` (the `cache-vertices` variant skips the upload
  when the vertices did not change, which is the saving a split could reach for the static part).
- The React change is covered by the store's test and the type check; its effect was not
  measured in a browser in this round. On the customer's machine: drag an object and compare
  `top -H -p $(pgrep -f WebKitWebProcess)` with the build before.

## Text input (2026-12-06)

Typing into a text (Text tool, a new text or an edited one) felt far behind the keys in the
desktop app. The session was never the slow part: a typed character, the reads after it and its
frame cost 0.2 to 4 ms of native CPU on up to 500 characters (criterion 3 of `0074` allows 50 ms;
`text_budget.rs` measures 7 ms with LTO for a key and its frame on 500 characters). What stood
between a key and its character was the host.

How to measure:

- `text_input_cpu_time::text_input_table` (ignored, release, the nightly budget binary; add
  `CURVYO_PERF_FILE` for a row typed into a project): per typed character the sink's message,
  the reads the host makes after it and the frame, in thread CPU time, for three faces (outline,
  script, single-line), a new text, 250 and 500 characters on one line, 40 lines, a text on a
  circle, 2 000 system faces listed and a large project. `text_input_long_run` types one case for
  stack sampling.
- `text_input_cpu_time::a_typed_character_stays_within_its_budget` (nightly): the budgets.
- Headless Chromium (SwiftShader, 1600 x 1000), 30 characters typed through CDP
  `Input.dispatchKeyEvent` 120 ms apart: the time the `beforeinput` handler and the render it
  flushes block the page, the time from the key to the end of the frame after it, main-thread
  time per key and a CPU profile (build with `vite build --minify false` to read React's part).

Causes, biggest first:

1. **Every key rendered the whole editor twice before its frame** (35 ms of main thread per key
   in Chromium on an empty document, 55 ms on `patches.curvyo`): the sink's message called the
   editor's full read of the session (`syncFromSession`), React rendered it at once, and the read
   in `useText` set new objects for the bar, the Fonts tab and the sink, which rendered it again.
   The canvas never needed either: it draws the session. A key now writes the sink's mirror
   itself (`mirrorSink`, `lib/textSink.ts`: the string, the selection and the caret point, before
   the next key, because WebKitGTK sends no Backspace to a field it believes empty) and asks for
   the editor's read as a transition, which yields to the frame; the bar, the Fonts tab and the
   missing-font tags keep their objects while nothing in them changed.
2. **With nothing selected, every read of the editor read every object of the document**
   (`sketch_instance_json`, the Parameters row of a sketch clone: 20 ms native in the generated
   large project, 24 ms per key in Chromium on `patches.curvyo`; a new text in edit mode has an
   empty selection, and so has every click on empty canvas). No clone, no row: it answers before
   the read (`instance_sketch_view::view`).
3. **Every key drew the font preview's tiles again, with the preview closed.** The preview's
   sample follows the edited text's first line, and a new sample prepared the first tile of up to
   96 listed families in the background (0.4 ms a tile for a short sample in Chromium, more for a
   long one). "In the background" is `requestIdleCallback`, which WebKitGTK does not have: there
   the tiles ran back to back on a 1 ms timer, again after every key. They are prepared once the
   sample has rested for 300 ms, and a new sample drops the ones not drawn yet
   (`useFontPreview`, `cancelPrerender`). An open preview follows the sample as before.
4. **The Fonts tab's list was built as a JSON value per face after every command** (6 ms native
   with 2 000 system faces, then parsed and set as a new object, which rendered the tab). It is
   written row by row (`FaceRow`, 1 ms), and the host parses it only when the text changed.
5. **The caret's blink timer drew ten frames a second in edit mode**: it tells the session the
   phase every 100 ms through a call that counted as a change of the picture each time. Only a
   flip of the phase is one now (`TrackedSession::set_text_caret_on_if_changed`): two frames a
   second while the caret blinks, none while it is steady.

Native, thread CPU time per typed character, 1600 x 1000 (ms, mean of 31 keys; message + host
reads + frame; both columns built without LTO):

| Case | Before | After |
|---|---|---|
| Source Sans 3, new text | 0.01 + 0.20 + 0.18 | 0.01 + 0.09 + 0.13 |
| Source Sans 3, 250 characters on one line | 0.05 + 0.43 + 1.80 | 0.04 + 0.35 + 1.39 |
| Source Sans 3, 500 characters on one line | 0.08 + 0.73 + 3.23 | 0.07 + 0.60 + 2.79 |
| Source Sans 3, 40 lines, 1 000 characters | 0.30 + 1.59 + 5.29 | 0.26 + 1.32 + 4.54 |
| Great Vibes (script), 250 characters | 0.05 + 0.85 + 3.18 | 0.04 + 0.74 + 2.97 |
| Great Vibes, 40 lines, 1 000 characters | 0.32 + 3.07 + 10.66 | 0.28 + 2.62 + 9.21 |
| EMS Readability (single-line), 250 characters | 0.02 + 0.30 + 1.14 | 0.01 + 0.22 + 1.01 |
| EMS Readability, 40 lines, 1 000 characters | 0.07 + 0.84 + 2.70 | 0.06 + 0.73 + 2.57 |
| Source Sans 3, 120 characters on a circle | 0.02 + 0.48 + 0.88 | 0.02 + 0.46 + 0.95 |
| 250 characters, 2 000 system faces listed | 0.05 + 5.91 + 1.56 | 0.04 + 1.33 + 1.53 |
| 250 characters, generated large project | 0.05 + 20.5 + 3.9 | 0.05 + 0.35 + 3.95 |
| 250 characters, `patches.curvyo`, 2 000 system faces | 0.05 + 6.22 + 3.30 (without the read of cause 2) | 0.05 + 1.66 + 3.37 |

Headless Chromium (the software rasteriser limits it to about 20 frames per second, so the time
to the frame is mostly the wait for the next one, before and after):

| Typed into | The key blocks the page, p50 / p95 ms | Key to the end of its frame, p50 / p95 ms | Main thread per key, ms |
|---|---|---|---|
| A new text, empty document | 40.0 / 54.1 -> 1.9 / 4.2 | 64.8 / 97.8 -> 23.3 / 75.9 | 46.6 -> 43.9 |
| 250 characters on one line | 33.1 / 48.2 -> 2.4 / 3.8 | 70.9 / 82.9 -> 36.5 / 56.9 | 49.4 -> 36.0 |
| 40 lines, 1 000 characters | 31.0 / 43.0 -> 5.8 / 8.4 | 75.4 / 96.0 -> 48.3 / 75.5 | 56.6 -> 53.6 |
| 250 characters in `patches.curvyo` | 54.6 / 64.8 -> 2.4 / 5.5 | 97.4 / 119.1 -> 43.7 / 71.7 | 80.4 -> 46.6 |

The browser lists no system fonts and its preview list holds the 8 included families only when
the Fonts tab was shown, so causes 3 and 4 are small there (3 ms per key for the tiles, gone
after); on a desktop they grow with the installed fonts.

What is left:

- **The editor still renders as a whole for every read of the session** (20 to 45 ms of main
  thread per key in Chromium, three renders for a short text: the read, the bar's sample, the
  preview's sample). It no longer stands before the frame, and a new key interrupts it, but it is
  work per key. Rendering only the parts a read changed needs the editor's state taken apart
  (`useEditorSession`), for every command, not for typing alone.
- A frame tessellates the whole edited text again (1.4 ms for 250 characters, 9 ms for 1 000
  characters of a script face), and the session lays the text out three to four times per key
  (the message, the frame, the overlay, the caret point). Kept layers per line and one layout
  per edit state would take most of it; it is within `0074`'s budget as it is.
- Two reads of every sync cost 2 to 4 ms each in Chromium whatever was done
  (`generator_kinds_json`, `workbenches_json`).
- Off Chromium the background preparation of preview tiles still runs on a 1 ms timer
  (`previewFaces.ts`), now only once a sample rests.
- Not measured on WebKitGTK: the desktop app's own numbers. On the customer's machine: type into a
  text with the Fonts tab open and compare `top -H -p $(pgrep -f WebKitWebProcess)` with the build
  before.

### Typing into a filled text (2026-12-23)

Since a new text is filled black without a stroke (`0074` criterion 34, commit 35992a5ef) a key
on a 250-character line cost four times its frame before (8 ms instead of 2), and the cost grew
with the square of the line's length (27 ms for 500 characters, 89 ms for 500 of Great Vibes).

Cause: `lyon`'s fill sweeps a line across the path from top to bottom and walks the list of every
edge that line crosses at each event. A horizontal line through one line of text crosses every
glyph, so each of its n edges' events walked about n edges. The stroke that drew a text before
has no such sweep. Proof, the only change being the sweep's direction in `fill.rs`: left to
right, the 250-character frame fell from 8.0 to 1.6 ms and 500 characters of Great Vibes from 89
to 7.7 ms, while 40 short lines got slower (8.9 to 12.1 ms, the same problem turned sideways).
`samply` could not record here (`perf_event_paranoid` 2), so this A/B is the evidence.

Fix: a fill sweeps along its path's longer side (`fill::sweep_for`): left to right when the path
is wider than tall, else top to bottom. The flattened outline is the same, so the same points are
filled once each; only the triangles inside differ (`fill_sweep_tests.rs` samples a grid over a
wide row, joined script letters, a tall stack and a block, against the vertical sweep). It holds
for every fill, not only texts.

Native release, thread CPU time per typed character (ms; message | host reads | frame | key mean
| key worst):

| Case | Before | After |
|---|---|---|
| Source Sans 3, 250 characters, one line | 0.04 / 0.32 / 8.04 / 8.40 / 9.56 | 0.04 / 0.31 / 1.43 / 1.78 / 2.04 |
| Source Sans 3, 500 characters, one line | 0.07 / 0.60 / 27.44 / 28.11 / 30.67 | 0.07 / 0.61 / 2.95 / 3.63 / 5.36 |
| Source Sans 3, 40 lines, 1 000 characters | 0.25 / 1.23 / 8.85 / 10.34 / 12.50 | 0.26 / 1.33 / 9.25 / 10.84 / 12.56 |
| Great Vibes, 250 characters, one line | 0.04 / 0.70 / 26.03 / 26.78 / 39.73 | 0.04 / 0.67 / 4.05 / 4.77 / 5.39 |
| Great Vibes, 500 characters, one line | 0.07 / 1.29 / 89.41 / 90.78 / 116.94 | 0.06 / 1.28 / 7.80 / 9.15 / 10.08 |
| Great Vibes, 40 lines, 1 000 characters | 0.26 / 2.46 / 20.06 / 22.78 / 25.14 | 0.26 / 2.53 / 20.64 / 23.42 / 30.22 |
| EMS Readability (not filled), 500 characters | 0.02 / 0.35 / 1.19 / 1.56 / 1.84 | 0.02 / 0.35 / 1.12 / 1.49 / 1.64 |
| Source Sans 3, 120 characters on a circle | 0.02 / 0.42 / 1.88 / 2.32 / 2.65 | 0.02 / 0.44 / 2.01 / 2.47 / 2.81 |
| Source Sans 3, 250 characters, 2 000 system faces | 0.04 / 1.09 / 8.39 / 9.52 / 11.96 | 0.04 / 1.14 / 1.57 / 2.75 / 3.24 |
| Source Sans 3, 250 characters, generated large project | 0.05 / 0.36 / 13.90 / 14.31 / 15.66 | 0.04 / 0.34 / 3.67 / 4.05 / 4.60 |

What is left: a block of many lines still sweeps across a whole line's glyphs at each event, so
40 lines of 1 000 characters stay about twice their stroked frame (9 ms, 20 ms for Great Vibes),
and a text both wide and tall still grows faster than its length. Tessellating groups of outlines
whose bounds do not touch one by one would make it linear for every shape, with the same
coverage; it is more code than the sweep direction and was not needed for one line.

## Pointer latency, round 3: a move shifts, it does not tessellate (2026-12-06)

Customer decision (Frage 540 A): the frame of a Select-tool move draws each moved object from the
layers kept before the press, every vertex shifted by the drag offset
(`ArtworkCache::set_move`, `extend_artwork_layers_moved`; the offset comes from
`LiveEdit::offset`, set only when the edit is a pure translation). Scale, rotate, skew and
resize are not translations and tessellate as before; so do objects the cache never keeps
(dashes, markers, gradients, images, clip groups). A copy drag (Alt) draws the original from its
kept layers and the copy from the same layers shifted. The price: `lyon` works in `f32`, so a
shifted vertex differs from a fresh tessellation by up to about 8e-6 mm at 100 mm; the acceptance
test of the copy preview (`c33`) now holds the preview to the result within 1e-4 mm (was 1e-6).
The frame after the release tessellates the moved objects once and is a fresh build exactly.

Native release, thread CPU time, `patches.curvyo`, frame of a move (ms; default zoom / zoomed
out), measured with `project_profile_cpu_time` (`CURVYO_PERF_ONLY=move`):

| | Before | After |
|---|---|---|
| Biggest outline (6 376 nodes) | 5.5 / 9.4 | 3.7 / 4.1 |
| Everything selected (109 objects) | 3.2 / 3.6 | 1.8 / 2.1 |
| One small object | 1.4 / 0.5 | 1.2 / 0.4 |

Tests: `a_select_move_tessellates_nothing` (`artwork_memo_tests.rs`) counts the tessellations of
a whole move (none) and compares every frame with a fresh build within the `f32` rounding and the
frame after the release exactly; `artwork_cache_tests.rs` covers the shift, the copy and the cases
that must not shift.

## Selecting texts and grouping them (2026-12-07, `0176` criteria 5 and 6)

Measured, then fixed. `selection_text_cpu_time::the_cost_of_selecting_texts_and_grouping_them`
(`curvyo-editor-wasm/tests/selection_text_cpu_time.rs`, nightly `budget` binary, release, thread
CPU time, median of 5 runs, 1600 x 1000) builds the default size of Frage PERF-PROJECT: 500
objects, 49 980 nodes, of which 24 are texts (8 mm, "Label nn") and 476 closed outlines of 105
nodes. The selection goes through the entries of the UI: a rubber band for the texts, then a
Shift+rubber band that adds 100 outlines (so the step measured has the texts already selected),
Ctrl+A, and Ctrl+G through `key_down`; then the group is dragged 5 mm and released. Frame =
`frame_draw_list` + `frame_images`; frame 1, 2 and "after Group" are over a frame at rest,
"frame" is the first frame after the selection, whole.

After the fixes (decoded paths kept across commits; one read of the selection per release, both
below):

| Selection (ms) | Selection change | Box and handles, 1st frame over rest | 2nd frame over rest | Panels (`select_bar_state`, `style_scope`) | Ctrl+G | Frame after Group | 1st frame, whole | Drop of a drag |
|---|---|---|---|---|---|---|---|---|
| 100 outlines, no text | 4.2 | 1.6 | 0.9 | 0.2 | 3.8 | 1.2 | 4.7 | 51.6 |
| 1 text + 100 outlines | 2.0 | 0.8 | 0.8 | 0.2 | 3.8 | 1.1 | 4.9 | 49.9 |
| 10 texts + 100 outlines | 2.1 | 0.6 | 0.4 | 0.2 | 3.8 | 0.9 | 4.8 | 50.1 |
| 24 texts + 100 outlines | 2.8 | 0.6 | 0.6 | 0.2 | 3.9 | 1.0 | 5.2 | 51.0 |
| Ctrl+A (24 texts + 476 outlines) | 0.9 | 4.3 | 3.2 | 0.3 | 4.6 | 3.1 | 7.3 | 226.4 |

| Commit (ms) | Before the cache | Cache, first version | Now |
|---|---|---|---|
| Group, 124 objects | 38.8 | 3.8 | 3.9 |
| Drop of a drag, 124 objects | 89.3 | 64.3 | 51.0 |
| Drop of a drag, all 500 | 294.2 | 324 to 348 | 226.4 |

The budgets of criterion 6 are asserted: the selection of 24 texts and 100 outlines plus its first
frame at most 16 ms (8.0), Group at most 50 ms in every row, Group of the 124 objects at most
10 ms (3.9, `GROUP_BUDGET_MS`), and the drop of all 500 no slower than the 294 ms before the
cache (`DROP_ALL_BUDGET_MS`).

Cause. The selection change was never where the lag was: 1 to 4 ms for any number of texts, and a
selection of texts does not re-shape them (the shaped outline sits in the read, which a selection
does not invalidate). Group cost 37 ms whatever the selection, texts or not: the whole-document
read that the first reader after every commit pays. `Session::recording_unguarded`
(`session/history.rs`) ends with `sync_context` (`session/context.rs`), whose
`drop_inert_selection` (`session/layers.rs`) calls `units()`, which needs the read at the new
version, so `ObjectCache::read` (`session/object_cache.rs`) builds `DocumentRead::of`. Of its
36 ms, 34 ms were `Document::read_nodes` decoding the anchors of every path out of Loro (each
anchor is its own map); laying out the 24 texts was 0.6 ms, so a text-layout cache would not have
helped.

Fix. `Document::read_nodes` keeps the decoded data of every plain path from one read to the next
(`curvyo-document-core/src/path_read_cache.rs`) and decodes again only the paths whose containers
an operation between the two versions wrote (`find_id_spans_between`,
`get_changed_containers_in`, each container placed at its node by its path from the root). The
tree's own operations (Group, Ungroup, reorder, delete) write no path's data, so Group decodes
nothing; a move decodes the paths it moved. A version that went back (a checkout), a container
that cannot be placed, or a read inside an open transaction decodes everything, as before. The
walk, the clone resolution, the text layout and the derived lists still run per read (about
3 ms here). Tests compare each read with the read of a copy that never read
(`path_read_cache_tests.rs`; `object_cache::tests::the_read_after_each_commit_equals_a_fresh_read`
after Group, a move, Ungroup, a text edit, a text size, Undo and Redo).

A commit that writes most of the document (a move of everything) is placed container by container
no more: placing one written container at its node costs about what decoding one anchor map
costs (0.8 and 0.9 µs, timed with a probe), so when a commit wrote more than half the containers
the kept paths were decoded from, every path is decoded afresh (`path_read_cache.rs:127`). The
first version of the cache placed all 50 004 containers of a move of everything (39 ms) and then
decoded every path anyway (44 ms), which made that drop slower than before.

Where the drop of a drag goes (wall-clock probes in one release run, removed again; 124 objects /
all 500, before this second fix):

| Step | 124 | 500 |
|---|---|---|
| Release checks (`Session::select_release_checks`, `session/select.rs:347`): the transformed objects decoded with `Document::object` once each for stale sources, Spiro and width profile | 21.2 (7.1 + 7.0 + 6.6) | 111 (37 + 39 + 35) |
| The move's write (`commit_move`, `curvyo-ui-core/src/transform_commit.rs:99` -> `Document::translate_objects`, `curvyo-document-core/src/objects.rs:174`) | 25.5 | 137 to 139 |
| The read after the commit (closing `sync_context`, `session/history.rs:131`): placing the written containers, decoding the moved paths, laying out texts, the derived lists | 16.3 (5.6 + 9 + 1.7) | 86 (39 + 44 + 3) |
| First frame after the drop | 8.5 | 15.6 |

Fixed: the release reads the transformed objects once and the three checks share it
(`Session::transform_selection_objects`, `session/width_outlines.rs`), which removes two of the
three decodes (about 14 ms for 124 objects, 74 ms for 500).

Open, not contained: the move's write is now the largest part (about 25 ms for 124 objects, 137 ms
for 500). A move rewrites every anchor of every moved path in Loro, about 2.4 µs per anchor;
writing a transform per object instead of every anchor would change the document model and the
format, and is a question for the architect, not built here. The one remaining read of the
selection at the release (about 7 ms / 37 ms) could also go: the stale-source check needs the
document as it is now, and the session's read is pinned during the drag.

## Moving with one placement per path (2026-12-07, `0176` slice 3, ADR s5nn)

Built. A move of a Bézier or B-spline path composes one translation into its placement register
instead of rewriting every anchor (`curvyo-document-core/src/path_move.rs`, format 105); the read
cache keeps the decoded outlines, which are local, when a commit wrote only a path's meta map, and
places them again (`path_decode.rs`, `path_read_cache.rs`); `Document::object` returns a plain path
from the last read while the document is at its version, so the release's stale-source check no
longer decodes the selection. While a document is shared a move still writes every anchor (Frage
3arh answered B, 2026-12-08), and costs what it cost before.

`move_placement_cpu_time::the_cost_of_releasing_a_move_and_undoing_it`
(`curvyo-editor-wasm/tests/move_placement_cpu_time.rs`, nightly `budget` binary, release, thread
CPU time, median of 5 runs, 1600 x 1000): 500 closed outlines of 100 nodes (50 000 nodes), selected
by Ctrl+A, by a rubber band over four rows plus 24 Shift+clicks (124), or by a click (1), dragged
5 mm by a node of the first outline; the release, then Undo and Redo, are measured.

| Selection (ms) | Drop before | Drop now | Undo before | Undo now | Redo before | Redo now | Budget (drop / undo / redo) |
|---|---|---|---|---|---|---|---|
| 500 objects | 229.7 | 10.0 | 890.8 | 275.6 | 917.5 | 212.2 | 50 / 50 / 50 |
| 124 objects | 63.9 | 4.8 | 253.9 | 110.4 | 204.2 | 52.6 | 15 / 50 / 50 |
| 1 object | 4.0 | 3.7 | 63.4 | 61.4 | 2.7 | 2.6 | 6 / 50 / 50 |

After the placement write alone (before the read cache kept the outlines) the drop of all 500 was
82.0 ms, 22.2 ms for 124. In `selection_text_cpu_time` the drop of the group of all 500 objects
went from 235.5 to 10.3 ms (`DROP_ALL_BUDGET_MS` 294 -> 50, criterion 14).

Not reached, by cause:

- Drop of 1 object, 3.7 ms against the spec's 2 ms: the move itself is one register; the rest is
  the read after every commit (the walk of 500 nodes, the clone resolution, the derived lists,
  about 3 ms, see "Selecting texts and grouping them") and the first frame's hit structures. It
  does not grow with the selection.
- Undo and redo of the move of 500 objects, 276 and 212 ms against 50: fixed on 2026-12-14, see
  "Undo and redo of a move" below.

### Undo and redo of a move (2026-12-14, `0176` criterion 10)

Probed part by part in a release build (`move_placement_cpu_time`, 500 objects): the undo's 286 ms
were 35 ms for the container index's first pass over the log and 29 ms for Loro's first checkout
(a cold history), 116 ms for reading every touched node whole at the step's two versions
(`read_map`, 100 anchors each), 8 ms of writes, and 39 ms each for `restore_selection` and the
off-screen check of the notice, which decoded every selected path through `Document::object`
because the document was past the last read's version. Redo paid the same without the cold part.
The 61 ms undo of one object was the cold history alone, not the checkout's design.

Fixed:

- The test warms the history after opening (`Session::warm_history`), as the app does in idle
  after the first paint (`useEditorSession.ts`). Cold, the first undo still costs about 63 ms more
  (500: 73.6, 124: 67.8, 1: 68.2 ms); a cold key press shows the long-operation state
  (`0020` criterion 30).
- A node a step only changed is read at both versions by the meta keys the step's operations
  wrote (`Touched::keys`, `history/touched.rs`; `Detached::node_with`): the key of a map operation
  on the meta map, or the key that holds the container chain below it. The other keys are equal
  at both versions and the restore skips equal keys, so the result is the same. A created,
  deleted or moved node, a container the index cannot place and the apply of a version are read
  whole.
- After an undo or redo that wrote, the session makes the read the next frame needs before it
  restores the selection, so the selection and the off-screen check take the paths from it
  (`session/history.rs`).

| Selection (ms) | Undo before | Undo now | Redo before | Redo now | Budget |
|---|---|---|---|---|---|
| 500 objects | 285.9 | 10.5 | 226.2 | 11.3 | 50 / 50 |
| 124 objects | 120.8 | 4.8 | 56.0 | 5.1 | 50 / 50 |
| 1 object | 67.1 | 5.5 | 2.8 | 5.2 | 50 / 50 |

("Before" is the start of 2026-12-14, cold, as the test measured then.) The redo of one object went
from 2.8 to 5.2 ms: it now pays the read after its commit, which the next frame paid before.

Still open: the drop of one object, 4.3 ms against 2 (the commit 1.2 ms, the read after it 2.9 ms).
Only an incremental read (`docs/technical-debt.md`, "Every editing step in a very large document
pays for the whole-document read") brings it under 2 ms; deferring the read to the next frame
would only move it out of the measure.

## Operations view on a page with 50 fixture jobs (2026-12-25, `0103` criterion 26)

Budget test 26 b (`fixture_jobs_budget`: change a fixture job switch, then the Operations view
with 1,000 items and 50 jobs, 16 ms thread CPU time) cost 19.5 to 21.4 ms in release since
2026-12-24 and passed on CI only through its 1.6 factor.

Cause, two repeated reads (probed with timers inside `operations_view`):

- `Session::active_manufacturing` read the whole output page from the document on every call:
  profile copy, 10 holders, 200 slots and 50 jobs, 0.25 to 0.3 ms a read. One Operations view
  calls it dozens of times (every `active_*` accessor of the page facts, the job, the leaves,
  the tab), together about 8 ms.
- A fixture job switch dropped the drawing read, although a job lives under its fixture and
  changes no drawing node. The next view read all 1,000 objects again and rebuilt the leaf
  index on it, about 5 ms.

Fix: `active_output_page` keeps the snapshot as an `Arc` for the document version it was read
at (`session/manufacturing/mod.rs`), and the job switch writes through `keeping_read`
(`session/fixtures/jobs/commands.rs`; the test build checks a kept read against a fresh one).
Pinned by `a_job_switch_keeps_the_read_and_the_views_equal_a_fresh_sessions`.

| Test (release, thread CPU ms) | Before | After |
|---|---|---|
| 26 a, one tick and the views, 200 parts | 13.0 | 4.1 |
| 26 b, switch and views, 1,000 items | 19.5 to 21.4 | 5.8 |
| 26 c, the section's first rows | 1.1 | 1.1 |
