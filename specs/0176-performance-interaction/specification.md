# Interaction performance: moving and scaling without lag

Status: Slice 1 Done and Group and the release of a move fixed (PR #628); open: a move writes every anchor (a document-model question)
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
