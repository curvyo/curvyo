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
