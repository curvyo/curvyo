# ADR 72h7: The connector in its own repository `curvyo/connector`, MIT OR Apache-2.0

**Status:** Accepted (customer, 2026-12-14) for the repository, the licences and the dependency
pattern: Frage hp73 B (own repository `https://github.com/curvyo/connector` now, taken in here as
a pinned git dependency like `vectrace`), Frage 438y A (protocol spec CC0, client and connector
crates MIT OR Apache-2.0). The crate set, the edges to cut, the move recipe and the timing are
**(Proposal)**. Spec [`1n95`](../../specs/1n95-open-machine-connector/specification.md). Follows
the pattern of [ADR 0048](0048-vectrace-crate.md). Amends by reader's notes
[ADR 0006](0006-license.md) (more crates are not AGPL; note added now) and
[ADR 0011](0011-workspace-and-crate-layout.md) (crates leave the workspace; note added with the move).

## Context

- The connector is four crates here: `curvyo-connector-core` (pure, wasm32), `-io`, `-server` and
  `-ctl` (`curvyoctl`). The workspace licence is AGPL-3.0-or-later (`Cargo.toml`, ADR 0006).
- Edges that keep it from building alone (main, 2026-12-14):
  - `-ctl` uses `curvyo-laser-core` (`gcode_read.rs`: `FeedRate`, `analysis`, `job::PointUm`) and
    `curvyo-storage-io` (`CredentialStore`, `credential_slot`);
  - `-io` uses `curvyo-dnssd-io` (feature `mdns`), which `curvyo-app` and `curvyo-sync-server`
    use as well.
- Users of the connector here: `curvyo-app` (local connector start, pairing, client),
  `curvyo-editor-wasm` (session glue, virtual GRBL preview), `curvyo-cutter-core` (wire types).
  The desktop app starts a sibling binary `curvyo-connector-server` (ADR 0107).
- PR #685 (`story/machine-setup`) changes the connector crates heavily. Nothing moves before it
  merges.
- `git subtree split` (the vectrace recipe, `specs/0108-trace-library-extraction/extraction.md`)
  takes one prefix. The connector is five directories.

Options:

- **A. Cut the edges here, then move with history (chosen).** The new repository builds and is
  tested alone from its first commit, and the history with its `Signed-off-by` lines (ADR 0006,
  DCO) is the record of who wrote the relicensed code.
- **B. Move the crates as they are and cut the edges there.** Lost: the new repository would
  need `curvyo-laser-core` and `curvyo-storage-io` (AGPL) as git dependencies, so it is neither
  standalone nor permissively licensable until the cut, and the cut would cross two repositories.
- **C. Start the repository fresh and copy the files.** Lost: history and authorship evidence
  are gone; the relicensing precondition below could no longer be shown.
- For the recipe: **`git mv` into one folder, then `git subtree split`** lost against
  `git filter-repo`: the `git mv` would be one commit here touching every connector path,
  conflicting with every open branch, only to suit the tool.

## Decision

1. **Repository `curvyo/connector`** holds:
   - the crates `curvyo-connector-core`, `-io`, `-server`, `-ctl` and `curvyo-dnssd-io`
     (names unchanged, so `use` lines here do not change);
   - the protocol spec and its examples (`docs/protocol/`, [ADR e7py](e7py-open-connector-protocol.md));
   - the conformance cases (`conformance/`, ADR e7py);
   - the vendored machine database copy ([ADR 5wxg](5wxg-machine-database-in-connector-core-synchronised-by-release.md));
   - its own CI: fmt, clippy `-D warnings`, nextest, wasm32 build of `connector-core`,
     `cargo deny` with no copyleft licence in its allow-list, doc `-D warnings`, DCO check;
   - releases as tags `vX.Y.Z`; crates.io later, as for vectrace.
2. **Licences.** Every crate `MIT OR Apache-2.0` with `LICENSE-MIT` and `LICENSE-APACHE`. The
   protocol spec, its examples and the conformance cases CC0-1.0 (`docs/protocol/LICENSE`,
   `conformance/LICENSE`). The machine database copy keeps its own CC0-1.0. Curvyo stays
   AGPL-3.0-or-later and links the permissive crates.
3. **Relicensing precondition (not resolved by this ADR).** Moving code from AGPL-3.0-or-later
   to MIT OR Apache-2.0 needs the consent of every copyright holder of that code. Before the move
   the lead runs, on the merge commit of #685 or later,
   `git log --format='%an <%ae>%n%(trailers:key=Co-authored-by,valueonly)' -- <paths> | sort -u`
   over every moved path and every path code is moved in from (decision 4). On 2026-12-14 this
   gives, on main and on #685, one human author (Marc-Hendric Luehr / Lühr, `marc@luehr.dev`);
   the co-author trailers name AI models only. The move PR records the customer's written
   consent as holder, and the new repository's README states "relicensed from
   AGPL-3.0-or-later by its author, <date>". Any other human author found needs written consent,
   or that code is rewritten before the move. Third-party code inside the moved paths keeps its
   notice; copyleft third-party code does not move.
4. **Edges cut here first** (commits on the slice-D branch of 1n95, brought forward; behaviour
   preserving, no wire change):
   - `-ctl`'s G-code reader takes the types it needs from `connector-core` (the reader and its
     segments move there); `curvyo-laser-core` leaves `-ctl`'s `Cargo.toml`;
   - the credential store `-ctl` needs moves into `curvyo-connector-io` (a copy of the parts of
     `storage-io` it uses; `storage-io` keeps its own); `curvyo-storage-io` leaves `-ctl`;
   - `curvyo-dnssd-io` moves along (decision 1); app and sync server take it from the new
     repository.
   - Check, kept in CI of the new repository: `cargo tree` of every moved crate lists no
     `curvyo-*` crate outside the moved set.
5. **When.** In this order: #685 merges; decision 3's check and consent; decision 4's edges;
   the move. Slices B to J of 1n95 are then built in `curvyo/connector`, with their product spec
   and ADRs staying here (one global ADR numbering).
6. **The move.**
   1. A fresh clone of main at the commit after decision 4; `git filter-repo` with one `--path`
      per moved directory and per old path of moved-in code, so `git log --follow` works and
      every `Signed-off-by` line stays.
   2. Add the workspace `Cargo.toml`, licence files, README, CI and `deny.toml`; push to `main`
      of `curvyo/connector`; tag `v0.1.0` at the first commit whose CI is green.
   3. One `chore/` PR here: the workspace `Cargo.toml` names `curvyo-connector-core`,
      `curvyo-connector-io` and `curvyo-dnssd-io` as
      `{ version = "0.1.0", git = "https://github.com/curvyo/connector", tag = "v0.1.0" }`; the
      directories and workspace members go; `deny.toml` `allow-git` gains
      `https://github.com/curvyo/connector`; Renovate tracks the tag as for vectrace; ADR 0011 gets its
      note; the lead adds the repository to `CLAUDE.md` §6.
   4. The desktop package builds the `curvyo-connector-server` binary from the pinned tag
      (`cargo install --git … --tag … --root <package dir>`) instead of the workspace.
7. **What stays here:** the app's use of the client (`curvyo-app`: `connector_local*.rs`,
   `connector_settings.rs`, pairing records), the editor-wasm connector session, `cutter-core`'s
   use of the wire types, the front end's Machine and Connector panes, the job generators, the
   machine profiles, and the product spec `specs/1n95-…`.
8. **Working across two repositories.** A wire change is a PR in `curvyo/connector`, a tag, then
   a bump PR here (Renovate or the lead). A local `[patch."https://github.com/curvyo/connector"]`
   path entry is for trying and is never committed. As for vectrace: fixes go to that repository.

## Consequences

- `deny.toml` gains one `allow-git` entry; `Cargo.lock` shows a second git source.
- The wasm32 check of `connector-core` moves to the new repository's CI; this repo still builds
  it for wasm32 through `editor-wasm`.
- A protocol change costs two PRs. Mitigation: slice B's version negotiation (ADR e7py) lets the
  app and the connector be bumped in either order.
- The customer reviews PRs in two repositories; story PRs here still carry the demo.
- **Risk:** the edge cut takes longer than expected and holds the move. Slices B and C may then
  start here; they move with the filter, since their files are inside the moved paths.
