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
- A drag frame deep-copies the read once (`Cow::to_mut` when a live edit swaps objects), re-measures
  every cull box and tessellates everything in view again: 15 to 24 ms on this file, as much as a
  frame at rest. A per-run cache of the untouched objects' tessellation (the "Canvas performance"
  entry of `docs/technical-debt.md`) is the fix.
- The press of a drag builds the snapping index of every object (25 ms here).
- Open: 0.45 s native (unpack 0.26 s, the rest validation), before the first frame.
- Not slow: the 16 pictures are in the asset store only, no object draws them, so nothing is
  decoded or uploaded.
