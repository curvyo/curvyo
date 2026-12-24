# Loro 1.21: the CRDT library moves from 1.20.0 to 1.21.2

Status: Done (PR #757; Frage k9ms open, default A)
Priority: Must
Origin: Customer (Frage w2py, answer B, 2026-12-24): the dependency bump of `loro` (Renovate PR #694) becomes its own story now, with an ADR on sync and file format. Everything marked Proposal is the product owner's and vetoable at the demo.

## User value

As a maker I want Curvyo to keep running on a current CRDT library without noticing it, so that my files open as before, my devices sync as before, and a colleague or a second computer with an older Curvyo can still read what I saved.

## Problem today

`loro` is the CRDT library under the document model (`document.loro` in the project container) and under every sync room (device group, workspaces, libraries, machines). Renovate holds it below 1.21 (rule in `renovate.json`, PR #755), so it falls behind. With 1.21.2, 11 tests fail, nothing else in `document-core`, `editor-wasm`, `sync-core`, `sync-server` or `connector-server`:

1. **Library sync.** A device that already holds its own history can no longer take a state-only room snapshot of the library list or the font list: the import is refused as malformed. This breaks `0116` criteria 23 and 27 and their font variants.
2. **Project file.** A plain save of an old, unchanged file no longer writes byte-identical document bytes, because Loro's snapshot encoding changed. This breaks `0150` criteria 15, 16 and 28 and the golden files of `0146` (format 66).

## Acceptance criteria

The story is a dependency bump: no new feature, no new setting, no UI change. "Before" means the behaviour with loro 1.20.0 on `main` at the start of the branch.

1. Given the workspace, then `Cargo.toml` and `Cargo.lock` name `loro` 1.21.2 (or the then-current 1.21.x patch the architect names in `adrs.md`) for every crate that uses it, `cargo deny` passes with its licence, and the Renovate hold on `loro` below 1.21 (`renovate.json`, PR #755) is removed in the same PR. The PR description names Renovate PR #694 as superseded.
2. Given the full quality gate of `CLAUDE.md` §7 and the night profile (`--profile nightly`), when it runs on the branch, then it is green with no test deleted, skipped, loosened or marked ignored to get there; the 11 tests named under "Problem today" pass again, or are changed only as criteria 3 to 5 allow.
3. Given a device A with its own history and a device B that already holds its own history, when either takes the state-only room snapshot of the library list or the font list, then the import succeeds and `0116` criteria 23 (third device C gets the current state of every on-switched item, no history beyond it) and 27 (after a switch off the server's data directory holds no record or blob of the item) hold unchanged, for machines and materials and for the font variants of both. [ADR]
4. Given the library sync after criterion 3, then `0116` criterion 24 holds: the server's stored data holds none of the marker strings (`ZQX-FONT-7731`, `ZQX-MACH-7731`, `ZQX-MAT-7731`, `ZQX-TAG-7731`, the note text) and no history of an off-switched or deleted item; the way the snapshot is exported must not bring history back that the state-only snapshot kept out. [ADR]
5. Given an old project file whose last writer used loro 1.20.0 and that holds an operation without `op_settings` (`0150` criterion 15), when it is opened and saved again without any other change, then the saved file's document bytes are identical to the original (`0150` criteria 16 and 28, checked byte for byte), and the golden `operation_defaults_v59.curvyo` and the material pick goldens `material_pick_v66.curvyo` and `material_pick_damaged_v66.curvyo` (`0146` criterion 17) pass unchanged, with no golden file regenerated. Whether this stays achievable is Frage k9ms. [ADR]
6. Given every golden project file in `tests/fixtures/` (all `*_v<N>.curvyo`), when each is opened with the new build, then it opens exactly as before: same objects, same registers, same history length, same damaged-settings notices, no modified mark, no history step added by the open (reads never write).
7. Given a project saved by the new build (a file with edits, a file with branches, a file with `history_wiped`), when the previous release (built with loro 1.20.0) opens it, then it opens, shows the same content and the same history as the new build, and can save it again. If the architect finds that this does not hold for some way of writing, the story says which and the format is handled per `docs/guides/format-features.md` (ADR dqvc), not by a `format_version` bump. [ADR, depends on `adrs.md`]
8. Given a project last written by the previous release, when the new build opens it, edits it and saves it, then the previous release opens the result (criterion 7 in the other direction), and two copies of one project, one saved by each release, merge to the same content in the new build in either order.
9. Given a device group or a workspace room with one device on the new build and one on the previous release, when both edit the same document or library and sync, then both converge to the same state, in both directions and from a cold start (first import) as well as from a running connection; no room or record is refused as malformed. A mixed group is the rule during rollout, so this is tested with the sealed update and snapshot bytes of both builds as fixtures. [ADR]
10. Given the sealed room data already on a sync server written by loro 1.20.0 (library, workspace and machine rooms), when the new server and clients read it, then nothing needs a migration or a re-pairing and no stored envelope has to be rewritten; the sync protocol number and the server's data directory format do not change for this story (the architect confirms, or names the change and its number). [ADR]
11. Given the project's history features (undo, redo, branches of `0041` and `0042`, the step headers in commit messages of `0020`, `history_wiped`), when their existing acceptance tests run, then they pass unchanged; the history canary mentioned in the `format_version` plan (`specs/README.md`, row "none" for 0020) is run and its result is stated in the PR.
12. Given a document with 10 000 objects (the budget input of the existing `curvyo-editor-wasm/tests/cpu_time/` tests), when the existing timing tests run, then each stays within its current budget (thread CPU time, `CLAUDE.md` §5); the PR states opening time, save time and saved file size before and after for one large file (Proposal: no budget is loosened; a size or time change above 10 % is named in the PR).
13. Given the browser build (`curvyo-editor-wasm`) and every `*-core` crate that uses `loro`, then each still builds for `wasm32-unknown-unknown` and the wasm bundle size is stated in the PR before and after.
14. Given the PR, then it states: "What changes in the demo: Nothing changes in the demo.", the `format_version` stays as it is (no bump; ADR dqvc), the dependency change with licence and reason, the ADR on sync and file format, and the exact check run for criteria 3, 5 and 7 to 9.

## Out of scope

- `kurbo` (geometry library) or any other dependency bump: its own story.
- New Loro features (new container types, new history or shallow-snapshot options, new sync encodings): nothing is used because it became available.
- Any change to the sync protocol, the room or envelope format, the server's data directory format or the project file's `format_version`, unless the architect shows it cannot be avoided; then it is a Frage to the customer first.
- Rewriting or compacting stored files or server rooms to the new encoding (no migration pass; a file changes only when the maker saves it).
- Any UI change, copy change or notice; no UX notes.
- Fixing other debt found on the way (`docs/technical-debt.md`).

## UX notes

No UI changes; no UX notes.

## Open questions

Frage k9ms (LORO-BYTES): Must an unchanged file be saved back byte-identical?
- Context: `0150` criterion 16 and the goldens of `0146` and `0150` demand that opening and saving an old file without a change writes the same document bytes. Loro 1.21's snapshot encoding differs, so the new library may not be able to write the old bytes.
- A: Keep byte identity for an unchanged file. If the library cannot do it, the app keeps the original document bytes of the file when nothing changed (no re-encode on a plain save), and re-encodes only after a change.
- B: Byte identity becomes "content unchanged, bytes may differ": criteria 16 and 28 of `0150` and the golden comparisons are changed to compare content (objects, registers, history), and the goldens are regenerated once.
- C: Stay on loro 1.20.0 until upstream restores the old encoding (the Renovate hold stays).
- Recommendation: A, because the customer's promise is "nothing changes", a file in a synced or versioned folder shows no change when nothing was changed, and no accepted criterion is edited. Fall back to B only if A needs more than a small local change (the architect says so in `adrs.md`).
- Default if unanswered: A.

## Links

Requirements: R-SYS-002 (offline-capable), `docs/requirements.md` (file format and sync sections).
Related specs: `specs/0116-library-sync/specification.md` (criteria 23, 24, 27), `specs/0150-operation-always-has-numbers/specification.md` (criteria 15, 16, 28), `specs/0146-material-test-picks/specification.md` (criterion 17, goldens `material_pick_v66.curvyo`, `material_pick_damaged_v66.curvyo`), `specs/0020-undo-redo/`, `specs/0041-object-history/`.
Decision: Frage w2py (answer B, 2026-12-24). Renovate PR #694 (bump), PR #755 (hold rule). PR: not yet opened.
