# ADR qhxy: The machine database, vendored from a pinned release, and the assistant's tool-change steps

**Status:** Superseded in part by ADR 5wxg (decisions 3 to 5); decision 6 in 1n95 slice F. Was: Proposed 2026-12-14 (architect). This covers the ADRs `machine-database` and
`machine-database-publication` of
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 8 (S8-C1 to S8-C17). It rests on the customer's answers:

- Frage 7z3y A: curated from vendors' public manuals, every entry cites its manual, LightBurn's
  and Fusion's files are never touched.
- Frage nzc7 A: CC0 1.0.
- The public repository `curvyo/machine-database`, created on 2026-12-13.

Nothing is fetched at run time and no data leaves the machine. Everything else is
**(Proposal)**. It extends [ADR s0nm](s0nm-setup-assistant-answers-and-class-table-in-library-core.md)
(the assistant), [ADR sznq](sznq-jog-points-work-zeros-and-machine-moves.md) (`MovePath`) and
[ADR 5r7c](5r7c-tool-change-description-sequence-and-tool-length.md) (the description).

## Context

- `deny.toml` has `unknown-git = "deny"` and allows only `vectrace`. A git dependency requires
  the data repository to be a Cargo crate, and `cargo build` would fetch it over the network
  the first time.
- `curvyo-library-core` already depends on `toml` and ships data (`online-sources.toml`, the
  keyword file).
- `library-core` cannot see the family crates. `cnc-core` and `laser-core` depend on it.
- Renovate here is the hosted app. It runs no post-upgrade commands, so it can bump a version
  string but cannot refresh copied files.

Options for how the app gets the data:

- **A. A vendored copy in this repository, pinned to a release tag, refreshed by a script**
  (chosen):
  - offline builds;
  - `Cargo.lock` and `deny.toml` stay as they are;
  - the data change is visible in the PR the customer reads.
- **B. A git dependency with a `tag`, like `vectrace`.** Rejected:
  - the data repository would carry a `Cargo.toml` and Rust glue that other programs do not
    want;
  - there is a network step on a cold build;
  - `deny.toml` would need one more git source.
- **C. Fetch at run time or in `build.rs`.** Rejected by the spec (never fetched) and by the
  no-network rule for builds.

## Decision

1. **The repository `curvyo/machine-database`** (first PR with slice 8) holds:
   - `LICENSE` with the CC0 1.0 text;
   - a `README.md` that names the licence and the entry shape;
   - `data/machines/<id>.toml`, one file per machine, where `<id>` is `[a-z0-9-]{3,48}` and
     equals the file name;
   - `scripts/check.py`, Python standard library only (`tomllib`), which checks the shape in that
     repository's CI.

   Releases are tags `vN`. The app is the authority on validity: the Python check is a courtesy
   to contributors and never decides what the app accepts.
2. **The entry shape, TOML, `schema = 1`:**
   ```toml
   schema = 1
   id = "acme-3018"
   name = "Acme 3018 Pro"
   [[sources]]
   id = "manual"
   title = "Acme 3018 Pro user manual, rev. C"
   url = "https://example.com/3018.pdf"
   [machine]
   kind        = { v = "cnc",  src = "manual", at = "p. 4" }   # cnc | laser
   controller  = { v = "grbl", src = "manual", at = "p. 4" }   # an OutputFormat key
   work_area   = { v = [300, 180], src = "manual", at = "p. 5" }
   z_travel    = { v = 45, src = "manual", at = "p. 5" }
   spindle_rpm = { v = [0, 10000], src = "manual", at = "p. 6" }
   [tool_change]                       # optional; the fields of ChangeSetup (5r7c)
   scenario = { v = "sensor", src = "manual", at = "p. 21" }
   sensor   = { v = [-5, -170, -60], src = "manual", at = "p. 21" }
   [settings]                          # optional; vendor-recommended `$` values
   "$110" = { v = 1500, src = "manual", at = "p. 30" }
   ```
   - Every value other than `schema`, `id`, `name` and `sources` is `{ v, src, at }`.
   - `src` must name a `[[sources]]` id.
   - An unknown key anywhere is an error, because the shape can only grow by a `schema` bump.
   - An entry shared from the app (S8-C15) has one source:
     `{ id = "own", title = "Own measurements" }` with no URL.
3. **Vendored copy.**
   - `curvyo-library-core/machine-database/` mirrors the release's `LICENSE`, `README.md` and
     `data/machines/`.
   - It also holds `PIN`: `tag`, commit SHA and a SHA-256 over the sorted file list and
     contents.
   - `scripts/update_machine_database.py <tag>` downloads the tag's archive in CI or on a
     developer machine, never inside `cargo`. It replaces the copy, writes `PIN` and regenerates
     `src/machine_db/entries.rs`, a list of `include_str!` with a "generated" header.
   - The test `the_entry_list_matches_the_folder` keeps that list honest.
   - The copy is never edited by hand. Entries are fixed in the database repository.
   - A Renovate `customManagers` regex on `PIN` (`github-tags`) opens the bump PR. The lead or a
     Haiku agent runs the script on that branch.
   - The CI job `machine-database-pin` downloads the tag, compares it with the copy and fails on
     any difference. It runs on every PR that touches the copy, and nightly.
4. **Validation in the app.** `library-core/src/machine_db/`:
   - `entry.rs` holds `parse(text) -> Result<Entry, EntryError { file, field, why }>` and
     `Sourced<T> { v, src, at }`.
   - `similar.rs` holds `similar(shape, entries) -> Option<&Entry>` (S8-C8).
   - `write.rs` holds `write_entry(&Entry) -> String`, the S8-C15 export, which round-trips.
   - The family crates build the profile:
     - `cnc-core::profile_from_entry`, which runs `ChangeSetup::check` (S7-C4, S8-C4);
     - `laser-core::profile_from_entry`.
   - **"A bad entry fails the build" means it fails the gate**, not `cargo build`, because a
     `build.rs` would need the family crates. The tests are:
     - `every_entry_loads_into_a_valid_profile`, run in both family crates for their kinds;
     - the bad-entry fixture set `curvyo-library-core/tests/fixtures/machine_db_bad/*.toml`,
       each expected to fail with its file and field (S8-C3);
     - one golden per entry shape: laser, CNC manual, CNC sensor, CNC changer. Each one pins the
       TOML and the profile JSON (S8-C5).
   - At run time an entry that does not parse is left out and logged. By the gate this cannot
     happen.
5. **No network, no foreign data.**
   - A test parses every embedded entry with no I/O at all: the data is `&'static str`.
   - `scripts/check_docs.py` gains two checks:
     - no `github.com/curvyo/machine-database` URL outside `PIN`, `scripts/` and docs (S8-C2);
     - no `.lbdev` file name or Fusion machine-library extension anywhere in the tree (S8-C6).
6. **The assistant's tool-change steps** (S8-C9 to S8-C14). The state machine lives in
   `cnc-core/src/change_assistant.rs`, because it produces a `ChangeSetup`, which
   `library-core` cannot see.
   - It is `ChangeAssistant` with `fn step(&mut self, ev) -> Vec<AssistAction>`. The steps are
     ReadController, Choose, Locate (`Set from here`), Values, Trial and Save. Each one can be
     skipped.
   - `Set from here` takes `Status.machine_position` only while Idle and only for an owner.
     For the safe Z it is refused below `max(fixture or stock top) + 5 mm`, naming the first
     conflict (S8-C12). This uses `change_route::obstacles` of qyhc decision 4.
   - Route legs are checked by qyhc decision 4, and a flagged leg offers "Add a waypoint".
   - **The trial** moves one leg per press, each leg first raises Z to the safe Z, and the
     speed is the lower of the profile's rapid and 25 % of it. The moves use sznq's `MovePath`,
     whose legs are `$J=G53` and stop under the dead man.
   - The probe leg cannot be a jog. It is a new owner message, `ProbeZ { max_travel, feed }`,
     answered by `Probed { contact: Option<[Millimetres; 3]>, text: Option<String> }`:
     - it is taken from Idle only, and only on a homed controller;
     - `max_travel` is bounded by the `TravelBox` Z when `$132` is known, so the probe never
       runs below the Z travel (as S7-C8);
     - the connector sends `G91 G38.2 Z-<travel> F<feed>` and `G90`;
     - on `ALARM:4` or `ALARM:5` it answers `contact: None` with the controller's text and
       stays in Alarm, so the trial ends in "Probe did not touch" (S8-C14);
     - access kind `Motion`.
   - The editor holds the assistant (`session/machine_pane/change_assistant.rs`).
   - Save writes the profile through `edit_machine_record` and sends no byte (S8-C7,
     S8-C15).

## Consequences

- No dependency and no crate. `Cargo.lock` and `deny.toml` stay as they are.
- `format_version` does not change. An entry becomes a profile record, never project
  content.
- An update of the data is an ordinary PR with a readable data diff plus `PIN`.
- **Risk:** the vendored copy and the tag drift if someone edits the copy. The pin job and the
  SHA in `PIN` catch it.
- **Risk:** the Python check in the database repository and the Rust loader can disagree. The
  app wins, and a release whose entries fail the app's gate is not pinned.

## Amendment 2026-12-22: `cac8` slice 3

Architect, **(Proposal)**. See [`specs/cac8-machine-follows-the-controller/adrs.md`](../../specs/cac8-machine-follows-the-controller/adrs.md)
MS12 and MS17.

- **Context, corrected.** Renovate runs here as the self-hosted action
  (`.github/workflows/renovate.yml`), not as the hosted app. `postUpgradeTasks` are still not
  used: they need `allowedCommands` in its global config, plus Python and network in its
  container. Decision 3's manual script run on the bump branch stands.
  - The bump PR gets `automerge: false`, because a data change is read by a person.
- **Decision 5, the URL check.** The check exempts the vendored copy by name, because the
  release's `README.md` names its own repository.
- **Decision 5, the `.lbdev` and Fusion check.** It matches file names in the tree, not file
  text. An entry may cite a vendor's `.lbdev` download URL as its source, which the database's
  `SCHEMA.md` allows.
