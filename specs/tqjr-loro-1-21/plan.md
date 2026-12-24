# tqjr Loro 1.21: plan

Implementer, 2026-12-24, branch `story/loro-1-21`. Brief: `specification.md` (criteria 1 to 14), `adrs.md`
(L1 to L5). Frage k9ms is answered A.

## Affected

`Cargo.toml`, `Cargo.lock`; `curvyo-document-core`: `library_list.rs`, `history/updates.rs`,
`container.rs`, `container_passthrough.rs`, `history/wipe.rs`, tests and fixtures.
No new crate, dependency or public API.

## Tasks

- [x] T1 (criteria 8, 9, 10) On the 1.20.0 lock: write `curvyo-document-core/tests/fixtures/loro_1_20_*.bin`
      (document snapshot and update delta, state-only library snapshot and delta) with
      `tests/loro_1_20_bytes.rs` (generator behind `CURVYO_WRITE_LORO_1_20_FIXTURES=1`).
- [x] T2 (criterion 1) Bump `loro = "=1.21.2"`, `cargo update -p loro --precise 1.21.2`, check the lock diff,
      reword the pin comment (L1). `renovate.json` stays (the lead removes the hold).
- [x] T3 (criteria 3, 4) Test first, then L2: `ImportUpdatesThatDependsOnOutdatedVersion` is "pending" in
      `LibraryList::merge`, and in `history/updates.rs` (`check_on_trial`, `from_updates`).
- [x] T4 (criterion 5, 6) Test first, then L4: `Passthrough.opened_loro`, captured before
      `migrate_page_kinds`, used by `pack_members` on an unchanged document, cleared by the wipe; plus the test
      "migrated open, save, reopen keeps the migration".
- [x] T5 (criteria 8 to 10) The 1.20 fixture test passes on 1.21.2.
- [ ] T6 (criteria 2, 11, 12, 13) Full gate; canary result noted for the lead.
- [x] T7 Docs the change touches.

## Validation

Targeted: `cargo nextest run --workspace -E 'package(curvyo-document-core)'` and `package(curvyo-editor-wasm)`;
then the full gate of `CLAUDE.md` §7.

## Notes

- T3: the criteria 3 and 4 tests are the existing `library_list_0116` and `acceptance_0116_tester` ones that
  failed under 1.21.2; no new test for the `history/updates.rs` mapping (no public way to build state-only
  bytes for a `Document`).
- T4: the golden tests (`0150`, `0146`) are the criterion 5 tests; `page_kinds::a_migrated_open_saved_and_reopened_keeps_the_migration`
  is the ADR's pitfall test.
- T7: no doc became wrong (`docs/technical-debt.md` and the guides do not name the Loro version).
