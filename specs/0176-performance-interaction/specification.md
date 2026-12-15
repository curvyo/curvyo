# Interaction performance: moving and scaling without lag

Status: Slice 1 Done and Group and the release of a move fixed (PR #628); slice 3 built (ADR s5nn Accepted via Frage gpsz A; Frage 3arh answered B and Frage 4v4r answered A, customer 2026-12-08; format 105), criteria 7, 8, 11 to 14 and the 124-object drop of 9 met, criterion 10 met since 2026-12-14 (PR #698), the 1-object drop of 9 not met (needs an incremental read; Findings below); PR #639
Priority: Should
Origin: Customer (2026-12-06, translated): moving and scaling lag.
Related: `0126-performance-pass` (Done: idle CPU, a draw only when something changed, pan and zoom, selection cost, harness `tools/perf/`).

## User value

As a maker with a real project I want an object to follow the mouse while I move or scale it, so that I can place things precisely.

## Slices

| Slice | Delivers | Criteria |
|---|---|---|
| 1 | A measurement: CPU time per pointer-move while moving and scaling, and per selection change of texts with other objects, on the customer's project size | 1 to 5 |
| 2 and on | Fixes chosen from slice 1 (criteria written after the numbers); criterion 6 is the target for texts | 6, others open |
| 3 | A move stores one transform per object instead of rewriting every anchor (accepted follow-up, Frage gpsz A) | 7 to 14 |

## Acceptance criteria

### Slice 1: Measure (no behaviour change)

1. A test builds a document of the size the customer names (objects, nodes in total, effects and operations as in his job; Frage below) and runs 200 move steps and 200 scale steps of the Select tool through the editor, measuring thread CPU time per step, never wall time (CLAUDE.md §5; `curvyo-editor-wasm/tests/cpu_time/`).
2. The result lists per step: median, p95 and maximum CPU time in milliseconds, split into the Rust part (hit-test, transform, document commit or preview) and the draw part (draw list, tessellation) where the harness can tell them apart.
3. The same run is repeated with the move ghost on and off (`0175` slice 2), with selected objects 1, 10 and all, to show what scales with what.
4. The numbers go into this spec's "Findings"; a budget is proposed from them (the target in `0126` is at most 16 ms of main-thread time per frame); fix slices are written only after that, and none blocks on a guess.

### Slice 1, added case: selecting texts with other objects (customer 2026-12-07)

5. Given a document of the size of Frage PERF-PROJECT with at least 20 text objects among the other objects, when the maker selects the texts together with other objects (rubber band, Shift+click, Select all) to group them, then the test measures thread CPU time of the selection change and of Group (Ctrl+G), in the same table as criteria 1 to 3, with 1, 10 and all texts selected. The customer sees a strong lag here; the table says whether the cost is the selection change, the selection box and handles (text boxes need shaping), or the Group commit.

Findings for criteria 5 and 6 (2026-12-07): `docs/guides/editor-performance.md`, "Selecting texts and grouping them". Selecting texts costs 1 to 4 ms; Group cost 37 ms whatever the selection (the whole-document read after the commit, 34 ms of it decoding every path) and costs 3.8 ms since a read decodes only the paths a commit wrote; the selection of 24 texts and 100 others with its first frame costs 8.0 ms. The drop of a move costs 51 ms for 124 objects (89 before) and 226 ms for all 500 (294 before); its largest part is now the move's write of every anchor, a document-model question. The nightly test asserts Group at most 10 ms, the selection frame at most 16 ms and the all-500 drop at most 294 ms.

6. **Fix criterion (slice 2, numbers decide the cause):** given the case of criterion 5, then selecting 20 texts plus 100 other objects costs at most 16 ms of main-thread CPU per frame on the desktop build (the `0126` target), and Group costs at most 50 ms in total; a selection of texts that have not changed re-uses the shaped boxes (no re-shaping per selection change). Until the numbers exist this is the target, not a guess about the cause.

### Slice 3: a move stores one transform per object (accepted 2026-12-07)

**Decision (customer, Frage gpsz MOVE-TRANSFORM, answer A, 2026-12-07):** the document model may change so that a move records **one transform per object** instead of rewriting every anchor of every moved path. The release of a move on 500 objects costs about 230 ms today (226 ms in the findings above), the largest part being the write of every anchor. This is a **new `format_version`** and a change to the document model, so it **depends on an ADR (architect)**, written separately; this spec only fixes what the customer accepted and how it is measured. Nothing is built before that ADR is Accepted.

7. Given the ADR is Accepted, then a move (drag release, arrow-key nudge, numeric position, Align and Distribute) of a selection writes one transform per moved object (or per moved group), not a new anchor list per path; the objects look and export exactly as before (SVG, G-code, DXF goldens unchanged: a test exports the same moved document before and after the change and compares byte for byte, after the transform is applied where the exporter needs flat geometry).
8. Given the document of criterion 1 with 500 objects and 50,000 nodes in total (the default of Frage PERF-PROJECT unless the customer names another), when all 500 are selected and released after a move, then the commit costs at most **50 ms of thread CPU time** (today about 226 ms; budget **(Proposal)**, to be fixed by the architect in the ADR from a measured spike, never loosened silently), measured as in criterion 1 in `curvyo-editor-wasm/tests/cpu_time/`, never wall time.
9. Given 124 of the 500 objects moved, then the commit costs at most 15 ms of thread CPU time (today 51 ms); given 1 object, at most 2 ms. Per step of the drag (preview), at most the 16 ms main-thread budget of criterion 6 including the draw.
10. Given undo and redo of that move on 500 objects, then each costs at most 50 ms of thread CPU time and restores the exact previous transforms (no rounding drift: 100 moves then 100 undos return every object to its original coordinates within the geometry tolerance of the project, 1e-9 mm).
11. Given a node edit, a boolean operation, Stroke to path, Weld or any command that needs the object's anchors, then it reads the geometry with the transform applied and writes the result in the path's local frame while the placement stays (ADR s5nn: a placement is never baked back on a shared path); no command changes its result.
12. Given a project saved before the change, then it opens unchanged with identity transforms, silently, and a project saved after it records the transforms under the new `format_version` assigned at the final PR (never guessed in the spec); the golden `.curvyo` of the architect's list gains one moved object; an older Curvyo build reads a newer file as the project rules say ("Newer version", ADR 0009 rules for sync).
13. Given two collaborators who move the same object, then the per-field last-writer-wins of ADR 0009 applies to the transform field; a test merges two moves and ends in one of them, not a blend of anchors (the architect states the rule in the ADR).
14. Given the nightly budget tests of the findings above (Group at most 10 ms, selection frame at most 16 ms, the all-500 drop at most 294 ms), then the last of them is tightened to criterion 8 in the same PR.

Findings for slice 3 (2026-12-07): `docs/guides/editor-performance.md`, "Moving with one placement per path" (thread CPU time, release, 500 outlines of 100 nodes). Drop of a drag: 500 objects 229.7 -> 10.0 ms, 124 objects 63.9 -> 4.8 ms, 1 object 4.0 -> 3.7 ms (the read after every commit, about 3 ms, stays). Undo: 890.8 -> 275.6, 253.9 -> 110.4, 63.4 -> 61.4 ms; redo: 917.5 -> 212.2, 204.2 -> 52.6, 2.7 -> 2.6 ms. The undo and redo of criterion 10 (50 ms) are not met: the history engine checks the document out to the step's versions and reads every touched node whole (ADR 0014), which this slice does not change. The nightly test asserts the drops at 50 and 15 ms (criteria 8 and 9) and the other cases at their measured cost with headroom (1-object drop 6 ms, undo 400 / 170 / 95 ms, redo 320 / 85 / 6 ms); the all-500 drop of `selection_text_cpu_time` is tightened from 294 to 50 ms (criterion 14). The preview step of criterion 9 is unchanged by this slice and not re-measured here. Align and Distribute write their moves through `transform_objects`, which records a pure translation of a path as a placement (Proposal). The undo of a move under a peer's concurrent node edit now takes that node along with the path (ADR s5nn Decision 5); **accepted by the customer (Frage 4v4r UNDO-MOVE A, 2026-12-08)**. In a shared document a move writes anchors as built (**Frage 3arh SHARED-MOVE B, customer, 2026-12-08**).

Findings after slice 3 (2026-12-14): `docs/guides/editor-performance.md`, "Undo and redo of a move" (thread CPU time, release, median of 5). Undo of the move: 500 objects 285.9 -> 10.5 ms, 124 objects 120.8 -> 4.8, 1 object 67.1 -> 5.5; redo: 226.2 -> 11.3, 56.0 -> 5.1, 2.8 -> 5.2 ms. Criterion 10 is met and asserted at 50 ms for every selection. The causes were a cold history (about 63 ms of the first undo: the container index and Loro's checkout cache), the read of every touched node whole at both versions, and two decodes of the selection after the undo. Fixed: an undo reads a node it only changed by the meta keys its step wrote (behaviour unchanged, no format change), the session makes the next frame's read before restoring the selection, and the test warms the history after opening as the app does in idle (**(Proposal)**: cold, the first undo still costs about 63 ms more, 73.6 ms for 500 objects; a cold key press shows the long-operation state). The 1-object drop is 4.3 ms against 2 (commit 1.2 ms, the whole-document read after it 2.9 ms) and stays asserted at 6 ms: under 2 ms needs an incremental read, the debt "Every editing step in a very large document pays for the whole-document read" (an architect story).

## Out of scope

- Pan, zoom and idle cost (`0126`, Done).
- Rendering quality, GPU drivers, a new renderer.
- Collaboration sync cost.

## Open questions

**Frage (PERF-PROJECT): Which build and which project?** The lead asks the customer, no options: is the lag in the desktop app or in the browser build, how many objects and how many nodes does the project have (the status bar shows the node count), and may he send the `.curvyo` file? Default if unanswered: the desktop build and a synthetic project of 500 objects and 50 000 nodes.

## UX notes

None (no UI change).

## Links

Requirements: R-EDIT-012  PR: #628
