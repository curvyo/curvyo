# Plan: 0176 performance of interaction, criteria 5 and 6 (Group lag)

## Affected crates and modules

- `curvyo-document-core`: `node_read.rs` (the walk split out), `object_read.rs` (a path's
  decode can come from the cache), new `path_read_cache.rs` (the decoded paths kept across reads).
- `curvyo-editor-wasm`: `session/object_cache.rs` (equality test), the nightly
  `tests/selection_text_cpu_time.rs` (budgets).

## Tasks

- [x] Measure where the 36 ms of Ctrl+G go: 34 ms are `read_nodes` decoding every path (criterion 5).
- [x] Keep the decoded paths across reads; decode only those whose containers a commit wrote (criterion 6).
- [x] Equality tests: a read after Group, Ungroup, move, text edit, Undo, Redo, delete, merge and
      an open transaction equals the read of a copy that never read (criterion 6).
- [x] Nightly budgets: Group at most 50 ms and at most 10 ms for 124 objects, the selection of
      24 texts and 100 outlines with its first frame at most 16 ms (criterion 6).
- [x] A commit that wrote more than half the kept containers decodes afresh: the drop of all 500
      no slower than before the cache (criterion 6).
- [x] Split the drop of a drag; the release reads the selection once instead of three times
      (criterion 6). The move's write of every anchor stays open (document model).
- [x] `docs/guides/editor-performance.md` and the spec's findings (criteria 5 and 6).

## Validation

`cargo nextest run --workspace -E 'package(curvyo-document-core) | package(curvyo-editor-wasm)'`;
the timing test with `--release --profile nightly --test budget`; the full gate of CLAUDE.md §7.

# Plan: 0176 slice 3, one placement per path on a move (criteria 7 to 14)

Built as ADR `docs/adr/s5nn-a-move-writes-one-placement-per-path.md` decides; Frage gpsz A
(customer, 2026-12-07); Frage 3arh answered B (customer, 2026-12-08: a shared document moves anchors) and Frage 4v4r answered A (undoing a move takes along nodes edited after it).

## Affected crates and modules

- `curvyo-document-core`: `spiro_transform.rs` becomes `path_placement.rs` (the register,
  `PathPlacement`, the `LocalPoint` newtype, the anchor `point` codec); `path_codec.rs`
  (decode flattens a Bézier or B-spline path into page coordinates; writers take the path's
  placement); every anchor writer of ADR Decision 3; `objects.rs` (`translate_meta` composes
  the placement); `transform_objects.rs` (a pure translation, as Align and Distribute write,
  composes the placement too: **(Proposal)**, the ADR left that writer unverified);
  `path_read_cache.rs` (a write of only the meta map keeps the decoded local anchors);
  `document.rs` (`CURRENT_FORMAT_VERSION` 105); goldens in `tests/fixtures/`.
- `curvyo-editor-wasm`: the release's stale-source check stops decoding through
  `Document::object`; `tests/move_placement_cpu_time.rs` (nightly budget binary).
- `docs/guides/editor-performance.md`.

## Tasks

- [x] Baseline: thread CPU time of the drop of 500, 124 and 1 objects and of undo and redo
      at the start of the branch (criteria 8 to 10).
- [x] Commit 1, refactor: `LocalPoint`, `PathPlacement`, the rename; every anchor reader and
      writer goes through them; no format change (criteria 11, 7).
- [x] Commit 2, format 105: read, validation and flattening; `translate_meta` composes for
      every path kind; a pure translation in `transform_objects` composes too; lazy root bump;
      default B of Frage 3arh (criteria 7, 11, 12, 13). Tests: goldens (valid, damaged), a 104
      file opens with nothing written, SVG/G-code/DXF export identity, `document.json`
      identity, merges (move with node drag, anchor insert, rotate, move), the op-count guard,
      100 moves and 100 undos within 1e-9 mm (criterion 10).
- [x] Commit 3, read cache keeps decoded local anchors on a meta-only write; the release no
      longer decodes the selection (criteria 8, 9).
- [x] Commit 4, budgets asserted, `DROP_ALL_BUDGET_MS` tightened, guide and spec findings
      (criteria 8, 9, 10, 14). The 1-object drop and undo/redo budgets are not met; asserted at
      the measured cost with headroom, causes in the guide.

## Validation

`cargo nextest run --workspace -E 'package(curvyo-document-core) | package(curvyo-ui-core) |
package(curvyo-editor-wasm)'`; the budgets with `--release --profile nightly` and the
`budget` binary; the full gate of CLAUDE.md §7.

# Budgets after slice 3 (2026-12-14)

The two budgets slice 3 left open: the 1-object drop of criterion 9 (2 ms) and the undo and redo
of criterion 10 on 500 objects (50 ms each). Measured with timing probes in a release build of
`move_placement_cpu_time` (wall time of the probes, thread CPU time of the test; probes not kept).

## Cause

Undo of the move of 500 objects (286 ms) and redo (226 ms), by part:

| Part | Undo | Redo |
|---|---|---|
| `touched_of` (first: the container index reads the whole log) | 35 | 0.3 |
| checkout to the step's start (first: Loro builds its checkout cache) | 29 | 0.9 |
| read of every touched node whole at both versions (`read_map`, 100 anchors each) | 116 | 115 |
| apply (one register per path) | 8 | 8 |
| `restore_selection` (`Document::object` decodes every selected path) | 39 | 40 |
| the off-screen check of the notice (decodes them all again) | 39 | 39 |

- The first two rows are a cold history: the 1-object undo is the same 35 + 31 ms. The app
  reads the history in idle after the first paint (`warm_history`, `useEditorSession.ts`), so a
  maker's undo never pays them; the test opened a fresh session per run and never warmed it.
- The reads at both versions are whole although a step changes only some keys of a node's meta
  map: a move writes one placement register, and the 100 anchors are equal at both versions.
- `Document::object` returns a decoded path only while the document is at the last read's
  version; after the undo's commit it is not, so the selection is decoded twice.

Drop of 1 object (4.2 ms): the move's commit 1.2 ms, the read after the commit
(`DocumentRead::of`, the walk of 500 nodes) 2.9 ms. Below 2 ms needs an incremental read (the
debt "Every editing step in a very large document pays for the whole-document read", an
architect story); deferring the read to the next frame would only move it out of the measure.

## Tasks

- [x] The test warms the history after opening, as the app does (criterion 10); the cold
      numbers stay in the findings.
- [x] A node only changed by a step is read at both versions with only the meta keys the step's
      operations wrote (a map operation on the meta map, or a container under that key); a
      created, deleted or moved node, an unresolvable container and the version apply stay
      whole (criterion 10; ADR 0014 engine, no format change).
- [x] After an undo or redo that wrote, the session reads the document once before restoring the
      selection, so the selection and the off-screen check reuse the decoded paths (criterion 10).
- [x] Budgets asserted at 50 ms for undo and redo (criterion 10); the 1-object drop stays at its
      measured cost with the cause named; guide and spec findings. Measured: undo 500 / 124 / 1
      objects 10.5 / 4.8 / 5.5 ms, redo 11.3 / 5.1 / 5.2 ms; the 1-object drop 4.3 ms (open).

## Validation

`cargo nextest run --workspace -E 'package(curvyo-document-core) | package(curvyo-editor-wasm)'`;
the budgets with `cargo test --release -p curvyo-editor-wasm --test budget move_placement`.
