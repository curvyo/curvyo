# ADR 5wxg: The machine database in `connector-core`, embedded by app and connector, synchronised by release

**Status:** Accepted (customer, 2026-12-14) for the home: Frage ez1f C, one database with a copy
in the app and one in the connector; the customer added "connector and app can have different
states; they must then be synchronised". Where the one source copy and the parser live is **(Proposal)**. The
sync rule and its messages: accepted by the customer on 2026-12-14 with the approval of PR #690
(persistence and sync, CLAUDE.md §3). Spec
[`1n95`](../../specs/1n95-open-machine-connector/specification.md) slice A. **Supersedes in part
ADR qhxy** ("The machine database, vendored from a pinned release, and the assistant's tool-change
steps"; Proposed on PR #685, which is merged: the ADR is on main): decisions 3, 4 and 5
change as below, 1 and 2 stay, 6 moves to 1n95 slice F unchanged. Uses
[ADR 72h7](72h7-connector-in-its-own-repository.md) (the repository) and
[ADR e7py](e7py-open-connector-protocol.md) (minor protocol additions).

## Context

- qhxy puts the vendored copy and the parser in `curvyo-library-core`. The connector needs the
  same entries (for third-party clients and the connection hint), and after ADR 72h7 it lives in
  another repository. Two copies built from two sources need two parsers, two `PIN` files, two
  refresh scripts and a cross-repository equality check.
- The app and the connector ship separately (desktop app with its sibling binary, the web app, a
  connector on a Raspberry Pi updated by its owner). Different releases in the field are normal.
- An unknown key in an entry is an error (qhxy decision 2), so an older parser cannot read a
  newer `schema`.
- Nothing is fetched from the internet at build or run time (qhxy decision 5, R-SYS-002,
  R-SYS-007). The only channel is the app's paired connection to its own connector.

Options for the source copy:

- **A. Two vendored copies, one in `library-core`, one in the connector repository, tags kept
  equal by CI.** Lost: everything above twice, and the equality check needs the network in CI.
- **B. One copy and one parser in `curvyo-connector-core`; the app embeds it through its pinned
  connector dependency (chosen).** Both binaries carry a copy, as the customer chose, from one
  source. `connector-core` is pure and builds for wasm32, so the web app embeds it too.
- **C. Only the connector holds data, the app asks it** (Frage ez1f B). Not chosen by the
  customer: no picker without a running connector.

Options for the sync:

- **S1. No sync; each side uses its own and the UI shows the mismatch.** Lost: the customer asks
  for synchronisation.
- **S2. Merge per entry id.** Lost: an entry removed in a newer release comes back from the older
  side, and entries carry no version of their own.
- **S3. Whole release, the newer one wins, in both directions over the paired connection
  (chosen).**

## Decision

1. **Home.** `curvyo-connector-core/machine-database/` holds the vendored copy and `PIN` exactly
   as qhxy decision 3 (refresh script, generated `entries.rs`, never edited by hand, Renovate
   `customManagers` on `PIN`, CI job `machine-database-pin`). `curvyo-connector-core/src/machine_db/`
   holds `entry.rs`, `similar.rs` and `write.rs` as qhxy decision 4. Both are in this repository
   until the move of ADR 72h7, then in `curvyo/connector`. `profile_from_entry` stays in
   `curvyo-cnc-core` and `curvyo-laser-core`, which gain a dependency on `curvyo-connector-core`
   (`cutter-core` has one already; the direction is app to connector).
2. **Release identity.** `DbRelease { schema: u32, release: u32, sha256: String }`: `release` is
   `N` of the tag `vN`, `sha256` the content hash of `PIN`. The embedded copy is a constant.
3. **Exchange.** `Hello` and `Welcome` each gain an optional `machine_db: DbRelease`. Absent
   means that side does not take part, and nothing is transferred.
4. **The sync rule.** With the same `schema`, the higher `release` wins as a whole: the older
   side takes the newer side's complete release over the paired connection, checks its `sha256`
   and parses every entry, and keeps its own copy on any failure. With a different `schema`, or
   the same `release` and a different `sha256`, nothing is transferred and the Machine pane shows
   both releases.
5. **Directions.**
   - **Connector newer.** The app sends `GetMachineDb`; any paired role may. The connector
     answers in `MachineDb { release: DbRelease, page, pages, entries: [{ id, text }] }` frames
     of at most 512 KiB, never splitting an entry. The app keeps the release in memory for the
     session, and the Set up picker lists it. A profile filled from an entry holds its own
     values, so the app stores nothing else.
   - **App newer.** Only a client paired as **owner** sends `PutMachineDb` in the same frames. The
     connector checks the release by rule 4 and stores it atomically in its data directory
     (`machine-db/v<N>/`, written by `-io`), then answers `MachineDbTaken`, or `Error` with the new
     code `InvalidMachineDb`. It serves the stored release until its embedded release is equal or
     higher, then deletes the stored copy. Members and third-party clients never push.
   - A third-party client reads the connector's current release with `GetMachineDb`, and that is
     the database for other programs.
   - All three messages are one minor addition (ADR e7py). A connector that answers `UnknownType`
     takes no part, and each side uses its own copy.
6. **Entries are never safety limits.** The connector enforces limits from the controller's live
   settings and its own config (travel box, locks, motion rules of #685). An entry only fills
   values that a person confirms: profile fields in the app (qhxy, S8-C7) and the connection hint
   when the owner configures the connector. A pushed release therefore cannot widen a limit.
7. **No internet.** Neither side gets a release from anywhere but its own peer. The build fetches
   nothing, because the copy is in source. The refresh script downloads a tag only when a person
   or CI runs it (qhxy decision 3).
8. **The spec's new fields enter `schema = 1` before tag `v1`:** controller kind, maximum power
   and speed, laser data, the optional connection hint, placeholders (`status`, `note`) and
   `[[variants]]`. The parser expands variants into combinations exactly as the database's
   `scripts/machines.py` does (golden test), and lists placeholders without making them pickable. Nothing has been released, so `schema`
   stays 1. After `v1`, any new key raises `schema`.

## What happens to each decision of qhxy

| qhxy | Here |
|---|---|
| 1 Repository `curvyo/machine-database`, CC0, files, tags `vN`, `check.py` | stays |
| 2 Entry shape, `schema = 1`, `{ v, src, at }`, unknown key is an error | stays, extended by decision 8 before `v1` |
| 3 Vendored copy, `PIN`, script, `entries.rs`, Renovate, pin job | mechanism stays; it moves from `curvyo-library-core/machine-database/` to `curvyo-connector-core/machine-database/`, and with ADR 72h7 to `curvyo/connector` |
| 4 Parser, `similar`, `write` in `library-core`; `profile_from_entry` in the family crates; gate tests | the parser, `similar` and `write` move to `connector-core`. Parse and bad-entry fixtures run in the connector's gate, and `every_entry_loads_into_a_valid_profile` runs in this gate. A connector tag whose entries fail here is not pinned. A *received* release with a bad entry is refused whole (rule 4), instead of being left out per entry |
| 5 No network; `check_docs.py` checks | stays for the build; at run time the one exception is decision 5 (app and its own connector). The URL check stays here, and the `.lbdev`/Fusion check runs here; the database repository keeps profile files out by `.gitignore` (only its self-written test fixture is committed) and reads only profiles the vendor publishes |
| 6 Assistant tool-change steps, `ProbeZ` | unchanged, moved to 1n95 slice F, after impa's slices 1b and 7 |
| Consequence "`Cargo.lock` and `deny.toml` stay as they are" | no longer holds: ADR 72h7 adds the connector's git source |

## Consequences

- One source copy, one parser and one pin job.
- In the field the app and the connector converge on the newer release after one owner
  connection.
- A database update reaches a maker through either an app update or a connector update.
- The wire gains three messages and one error code. They are additive, and older peers are
  unaffected.
- **Risk:** a compromised owner client pushes a forged release with a high `N`. That client can
  already change the config and the controller's settings. Decision 6 keeps entries out of every
  limit, and the stored copy is dropped when the embedded release catches up.
- **Risk:** both sides show different machines while they are connected to different peers. This
  is accepted. The Machine pane names the release in use.

## Amendment 2026-12-22: `cac8` slice 3 builds the embedded copy first

Architect, **(Proposal)**. [`specs/cac8-machine-follows-the-controller`](../../specs/cac8-machine-follows-the-controller/adrs.md)
slice 3 builds 1n95 slice A's app side (`adrs.md` MS9 to MS17). Where it deviates from this ADR:

- **Decisions 2 to 5 are not built yet.** Slice 3 adds no `DbRelease`, no `machine_db` field on
  `Hello` or `Welcome`, and none of the three messages or the error code. Each side uses its own
  copy until 1n95 A-6 and A-7 are built.
- **Decision 1.** `similar.rs` and `write.rs` wait for the criteria that use them (S8-C8, S8-C15,
  1n95 slice F). Variant expansion lives in `machine_db/variants.rs`.
  - Correction: `cutter-core`'s edge to `connector-core` is a dev-dependency (test code only).
    So `laser-core` and `cnc-core` are the first family crates with a normal edge to it.
  - There is still no cycle, because `connector-core` depends on no `curvyo` crate.
  - `profile_from_entry` is built as `profile_from(&Combination)` in each family crate's
    `machine_db_profile.rs`, because a variant pick fills from the chosen combination.
- **Decision 2, until the database has a tag.** Under Frage sd6m's default B, `PIN` may read
  `tag = "main"` with the full commit SHA and the content hash. Such a copy has no release
  number. When decision 4 is built, a side whose copy has no `vN` tag sends no `machine_db`, and
  so takes no part.
  - **2026-12-24:** settled for slice 3. Frage sd6m was answered A, and the tag `v1` exists at the pinned
    commit `71ac7d9`, so `PIN` reads `tag = "v1"`. The rule above applies only to a later build that
    pins a commit without a tag.
- **qhxy decision 4, as kept in the table above:**
  - At run time an entry that does not parse is listed with its reason, not left out. This
    follows cac8 criterion 17: no entry is left out without a visible reason.
  - The goldens are laser, laser with variants, and CNC. The CNC sensor and changer goldens come
    with the `[tool_change]` mapping in 1n95 slice F.
