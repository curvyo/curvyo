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
everything (3.2 / 3.6) was not measured again on a quiet machine after the shifted layers were
taken out (see "What is left"); expect it near the before column. A press and the first move together went from 27 to 38 ms to 8 to 29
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

- **The moved object is still tessellated in every drag frame.** Drawing it from the layers kept
  before the press, shifted by the move's offset, was built and measured (no tessellation in a
  move, another 0.5 to 1.5 ms off the frame of the biggest outline) and taken out again: `lyon`
  works in `f32`, so a shifted vertex differs from a freshly tessellated one by the rounding of
  its coordinate (up to 8e-6 mm at 100 mm), and the acceptance test of the copy preview
  (`acceptance_edit_polish_pr4_tester::c33`) holds the preview to the result within 1e-6 mm.
  Exact shifting needs the tessellation itself relative to the object, which changes every
  drawn vertex: a decision, not taken.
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
