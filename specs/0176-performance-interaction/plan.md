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
