# Interaction performance: moving and scaling without lag

Status: Draft (slice 1 is a measurement and needs the customer's project size, Frage in this spec)
Priority: Should
Origin: Customer (2026-12-06, translated): moving and scaling lag.
Related: `0126-performance-pass` (Done: idle CPU, a draw only when something changed, pan and zoom, selection cost, harness `tools/perf/`).

## User value

As a maker with a real project I want an object to follow the mouse while I move or scale it, so that I can place things precisely.

## Slices

| Slice | Delivers | Criteria |
|---|---|---|
| 1 | A measurement: CPU time per pointer-move while moving and scaling, on the customer's project size | 1 to 4 |
| 2 and on | Fixes chosen from slice 1 (criteria written after the numbers) | open |

## Acceptance criteria

### Slice 1: Measure (no behaviour change)

1. A test builds a document of the size the customer names (objects, nodes in total, effects and operations as in his job; Frage below) and runs 200 move steps and 200 scale steps of the Select tool through the editor, measuring thread CPU time per step, never wall time (CLAUDE.md §5; `curvyo-editor-wasm/tests/cpu_time/`).
2. The result lists per step: median, p95 and maximum CPU time in milliseconds, split into the Rust part (hit-test, transform, document commit or preview) and the draw part (draw list, tessellation) where the harness can tell them apart.
3. The same run is repeated with the move ghost on and off (`0175` slice 2), with selected objects 1, 10 and all, to show what scales with what.
4. The numbers go into this spec's "Findings"; a budget is proposed from them (the target in `0126` is at most 16 ms of main-thread time per frame); fix slices are written only after that, and none blocks on a guess.

## Out of scope

- Pan, zoom and idle cost (`0126`, Done).
- Rendering quality, GPU drivers, a new renderer.
- Collaboration sync cost.

## Open questions

**Frage (PERF-PROJECT): Which build and which project?** The lead asks the customer, no options: is the lag in the desktop app or in the browser build, how many objects and how many nodes does the project have (the status bar shows the node count), and may he send the `.curvyo` file? Default if unanswered: the desktop build and a synthetic project of 500 objects and 50 000 nodes.

## UX notes

None (no UI change).

## Links

Requirements: R-EDIT-012  PR: none yet
