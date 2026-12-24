# tqjr Loro 1.21: architecture notes

Architect, 2026-12-24, on `story/loro-1-21` at `4a964ea68`, written against `specification.md` (criteria 1 to 14).
Asked by Frage w2py (answer B: own story with a decision on sync and file format). Choices marked **(Proposal)** are
the architect's, vetoable at the demo.

**Summary.** The bump is **not a format change**: no feature and no level (ADR dqvc), `format_version` stays 110,
`loro_snapshot_version` stays 1, the sync protocol and the server's data directory format stay as they are. Two
local code changes make the 11 failing tests pass without changing any test or accepted criterion: L2 (a state-only
snapshot that cannot be merged) and L4 (a plain save keeps the opened `document.loro` bytes). No new crate, no new
dependency, no trait, no new public API. This is short enough to be a dated note; no numbered ADR is needed because
nothing in ADR 0004, 0014, 0031, 0062 or dqvc changes **(Proposal)**.

Builds on: [0004](../../docs/adr/0004-persistence-and-cross-machine-sync.md) §9 (the manifest's two version
numbers), [0014](../../docs/adr/0014-history-undo-and-branches.md) §11 (exact Loro pin, revival canary),
[0062](../../docs/adr/0062-synced-per-user-libraries.md) decision 4 (state-only room snapshot of the library list),
[dqvc](../../docs/adr/dqvc-project-file-features-instead-of-a-version-per-change.md) (features instead of a version).

## L1 Versions and the lock file

- `loro = { version = "=1.21.2", default-features = false }` in the workspace `Cargo.toml`. The lock then has
  `loro`, `loro-common`, `loro-internal`, `loro-kv-store` 1.21.2 and `loro-delta` 1.21.0. The only other change
  is five removed crates (`diff`, `heapless`, `pretty_assertions`, `twox-hash`, `yansi`). Nothing is added and the
  licence stays MIT, so `cargo deny` has nothing new to judge.
- Run `cargo update -p loro --precise 1.21.2` **online**. Offline, Cargo also downgraded `hermit-abi` from 0.5.3
  to 0.5.2. The PR's lock diff shows only the lines above.
- **Found on the way:** `loro =1.20.0` pins only `loro`, not the crates under it. In a fresh lock, `loro 1.20.0`
  resolved to `loro-internal 1.21.2` and behaved like 1.21: it refused the state-only import of L2. The real pin is
  `Cargo.lock`, so a `cargo update` without `-p` is a Loro upgrade too. **(Proposal)** The pin comment in the
  workspace `Cargo.toml` should say "loro and its `loro-*` crates move together, only with the canary green", and
  the Renovate rule should group `loro` and `loro-*` into one PR (chore, the lead's call).

## L2 State-only snapshot onto a history it cannot be merged onto (criteria 3, 4)

- **Cause.** Take a replica with its own history (`b`, vv `{1: 2}`) and a state-only snapshot of a peer whose newer
  changes it lacks (shallow root `3@1`). Loro 1.21.2 refuses that import with
  `LoroError::ImportUpdatesThatDependsOnOutdatedVersion` ("Import failed: Required history was trimmed by the
  incoming shallow snapshot or by this document's shallow root.") and rolls it back. Loro 1.20.0 accepted it with
  `status.pending = Some({1: (3, 4)})` and parked a change that could never apply. The refusal comes from the new
  import preflight (`loro-internal-1.21.2/src/loro.rs`, `preflight.has_deps_before_shallow_root`, about line 1350).
  The same happens to a replica with unrelated history (the font case, `self_vv {12: 1}`) and to a stale replica
  with an own edit.
- **No exact check beforehand.** `LoroDoc::decode_import_blob_meta(bytes, false)` gives `mode = ShallowSnapshot`,
  `start_frontiers` and `partial_start_vv`, but not the dependencies of the shallow root. So it cannot tell whether
  the history attaches: in the font case `partial_start_vv` is `{11: 1, 77: 1}` against `self_vv {11: 10}`, and
  the import still fails. The supported signal is the named error variant.
- **Decision.** In `LibraryList::merge` (`curvyo-document-core/src/library_list.rs`), the trial import into
  `self.doc.fork()` may fail with exactly this variant. That result means what `pending` meant under 1.20: the bytes
  cannot be merged onto this history. Run `writes_newer_format(&alone, ...)` first (it still yields `FormatTooNew`),
  then return `Merged { pending: true, seen: false }` without importing into `self.doc`. Any other error stays
  `Malformed`. `import_snapshot` keeps its documented contract unchanged: it starts over from `theirs`, which
  `from_snapshot` already checked. `import_updates` keeps returning `Ok` without a change, as it did under 1.20.
- The export side is untouched (`ExportMode::state_only(None)`), so criterion 4 (no history brought back) holds as
  before.
- **Same mapping wherever `pending` was the answer** (one rule: "this Loro error is 1.21's spelling of pending on
  trimmed history"):
  - `history/updates.rs` `check_on_trial` and `Document::from_updates` give `SyncError::Pending`, not
    `Malformed`. `recovery_writer.rs` reseeds on `Pending` and `background_writer.rs` keeps the record, so
    `Malformed` would change what they do.
  - `Document::from_loro_snapshot_with` and `history/revive.rs` keep their present error (`Damaged`, `Revive`).
  - The other `import` calls that follow a successful trial import cannot hit this error.
- **Spike** (this tree, reverted): the change above in `merge` alone made document-core 4041/4041 pass, including
  `library_list_0116::a_list_with_history_starts_over_from_a_state_snapshot`. With L4 as well, editor-wasm passed
  8754/8754 (`cargo nextest run --workspace -E 'package(curvyo-editor-wasm)'`), including `acceptance_0116_tester::c23_*`,
  `c27_*`, the font variants and `device_group_glue::font_*`.

## L3 Older and newer builds read each other's bytes (criteria 7 to 10): no format feature

- **Evidence, Loro level** (scratch crates with one shared `main.rs`, one locked to 1.20.0 with every `loro-*` at
  1.20.0, one to 1.21.2):
  - Each version reads the other's `Snapshot`, `all_updates`, `state_only(None)` and `shallow_snapshot` bytes with
    an equal deep value. The test document has a map, text with an `ExpandType::None` mark, a fractional-index tree
    with moves and deletes, a movable list, a list, binary values and commit messages.
  - A concurrent edit on each side, exchanged as `updates(&vv)` both ways, converges.
  - `all_updates` and delta bytes are byte-equal across the versions. Snapshot bytes differ (1398 vs 1402 bytes).
    Each version re-exports its own snapshot byte for byte, and changes the other's.
- **Evidence, Curvyo level** (a temporary test in `curvyo-document-core/tests`, removed):
  - Under 1.21.2, every fixture `tests/fixtures/*.curvyo` that opens and saves (172 of 244; the rest are damaged,
    too new or view-only on purpose) was saved twice: once unchanged and once with a new rectangle. Four made
    documents were saved too: edits, branches (two undos, then a step), `wipe_history` (shallow) and 3000 objects.
  - With the lock back at 1.20.0, all 348 opened. `export_json`, `history_len` and the own steps were equal, and
    each saved again after an edit.
  - A 1.21 delta and a 1.20 delta crossed on one base file and converged (`export_json` equal).
  - A library list `snapshot`, a `snapshot_state` and a later delta written by 1.21 were read by 1.20 with equal
    entries.
- The other direction (1.21 reads 1.20) is the existing golden suite, green except the byte comparisons of L4.
- The wasm build uses the same encoder: the only `target_arch` branches in `loro-internal` 1.21.2 are the
  native-only file-backed KV store. "Segmented output" is the separate API `export_snapshot_parts`, whose
  concatenation equals `export(Snapshot)` (Loro's own test `segmented_export_matches_full_and_shallow_snapshot_envelopes`).
  We do not call it.
- **Decision:**
  - No feature in `features.rs`.
  - `CURRENT_LORO_SNAPSHOT_VERSION` stays 1 and `format_version` stays 110.
  - Sync: `curvyo-sync-core`, `-sync-server` and the connector crates do not depend on `loro`. Room records carry
    Loro bytes sealed and opaque, so relay protocol 6, the envelopes and the data directory format 5 are unchanged.
    No migration and no re-pairing (criterion 10).
- **CI (Proposal):** one build holds one Loro, so the 1.20 side of criteria 7 to 9 cannot run in CI. The tester:
  1. **Before the bump commit**, on the 1.20.0 lock, writes fixtures `tests/fixtures/loro_1_20_{snapshot,updates,state}.bin`
     (a document and a library list, with a known later delta).
  2. Adds a golden test in which 1.21 imports them, merges its own edit both ways and compares content.
  3. States in the PR that the 1.20 reading of 1.21 bytes is the recorded experiment above, not a CI test.

## L4 A plain save keeps the opened document bytes (criterion 5, Frage k9ms A)

- **Cause.** A 1.21 re-export of a 1.20 snapshot changes the bytes (header checksum and body). The deep value,
  history and frontiers stay the same.
- **Decision: option A of Frage k9ms is a small local change, so the PO's default A stands.** No accepted criterion
  changes and no golden is regenerated:
  1. `container_passthrough.rs`: `Passthrough` gains `opened_loro: Option<(Frontiers, Vec<u8>)>`.
  2. `container.rs` `unpack` sets it to (`oplog_frontiers()`, the member bytes) **right after
     `from_loro_snapshot_with` and before `migrate_page_kinds`** (or any later open-time write).
  3. `pack_members` writes the kept bytes when `get_pending_txn_len() == 0` and the frontiers are equal. Otherwise
     it calls `export_loro_snapshot()` as now.
  4. `history/wipe.rs` `replace_loro` clears it. The wipe then commits its own change too, so it can never write
     back the unwiped log.
- **Pitfall the spike hit:** capturing after `migrate_page_kinds` wrote back the pre-migration bytes and lost the
  migration. 8 golden tests caught it (`page_kinds::a_format_36_file_converts_on_open_without_a_step_and_looks_the_same`,
  `acceptance_0098_tester::ac19_*`, `manufacturing::an_unknown_process_opens_and_saves_back_unchanged`, and others).
  The implementer adds a unit test: a migrated open, then save, then reopen keeps the migration.
- **Cost:** one copy of `document.loro` per open document. The relay snapshot and the recovery copy use the same
  bytes; both builds read them. It also covers every later Loro bump, since the same failure would come back with
  each new encoding.
- **Spike:** with L2, document-core passed 4041/4041. In editor-wasm, `acceptance_0150_tester::c16_*` (2) and
  `operation_defaults_0150::criteria_15_16_*` passed.
- **Fallback B** (the customer's choice, Frage k9ms): `0150` criteria 16 and 28 and `0146` criterion 17 read
  "document content and log unchanged (deep value, oplog vv and frontiers, change count)". The goldens stay as
  inputs. A file last written by 1.21 still re-saves byte for byte (L3 evidence).

## L5 Revival canary (ADR 0014 §11, criterion 11)

`cargo nextest run --workspace -E 'package(curvyo-document-core) & test(/loro_revival_canary/)'` under 1.21.2:
8 passed, 0 failed. The injected tree move still revives, keeps z-order and containers, and imports after newer peer
changes. The pin stays exact.

## Commands of the evidence

- Workspace at 1.21.2: set `loro = { version = "=1.21.2", ... }`, then `cargo update -p loro --precise 1.21.2`.
  Then `cargo nextest run --workspace -E 'package(curvyo-document-core)' --status-level fail --no-fail-fast`:
  4 failed of 4041 before L2 and L4.
- Loro level: scratch crates `xv120`/`xv121` in the session scratchpad, with modes `write`, `read <other>`,
  `back <other>`, `stateonly`, `lib`, `reexport`. Each was built with `cargo build --offline`. The 1.20 one needs
  `cargo update -p loro-internal|loro-common|loro-delta|loro-kv-store --precise 1.20.0` (see L1).
- Curvyo level: a temporary `tests/xv_scratch.rs` with `XV_MODE=write` at 1.21.2, `XV_MODE=read` after restoring
  the 1.20.0 lock, and `XV_MODE=back` at 1.21.2 again.
