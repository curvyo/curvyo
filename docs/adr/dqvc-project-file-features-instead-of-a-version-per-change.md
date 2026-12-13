# ADR dqvc: Project file features instead of a format version per change

**Status:** Proposed 2026-12-12 (architect), built in PR #667 on the customer's go (2026-12-12); `needs-customer` (persistence, document model). Frage dqvc-1 answered B by the customer 2026-12-12 (cut at the first release); the rest awaits sign-off. Amends
[ADR 0004](0004-persistence-and-cross-machine-sync.md) §9 (the refusal rule); nothing else of it. Choices marked
**(Proposal)** are the architect's. Decided before the first release, because after it every file in the
wild is one a later build must read.

## Context

`format_version` (now 110, `document.rs`) rises with almost every story that adds a key. A build that
stops one number below refuses the file, although it would read nearly all of it: a file with one
Adaptive pocket is refused by a build that does not know pockets exist, and so is a file with none.
The number is also provisional ("the next free one at merge"), so each PR rebases, renumbers, renames its
`_vNNN.curvyo` goldens and rewrites the svg export fixtures (PR #660 did this against 0161 on 2026-12-11).
Loro already keeps keys it does not know and writes them back on save, so most additions do not need a
refusal at all; the few that do (an old build would draw, cut or burn wrongly) are the ones worth a gate.

## Decision

1. **Two things replace the running number.** `format_version` becomes the *container generation*: the
   layout of the zip, the manifest and the Loro snapshot. It stays 1 until one of those changes and is
   raised on purpose, not per story (a raise is a new ADR). The content of a document is described by
   **features**.
2. **A feature is a named capability** in `manifest.json`: `"features": { "<name>": { "v": <n>, "level": "optional" | "readonly" | "required" } }`.
   `v` counts the feature's own changes. A writer lists exactly the features the document *uses* (no
   `cnc.pocket_clearing` entry in a file with no Adaptive pocket), so most files stay readable by every build.
3. **Three levels, so a refusal is the last resort.** A build that meets a feature it does not know, or
   knows at a lower `v`, acts by the file's `level`:
   - `optional`: ignores it; its keys are kept on save (Loro keeps unknown keys). Nothing is lost, nothing
     is said. For information an old build can drop without a wrong drawing, cut or burn (colour history,
     thread link, palette copies).
   - `readonly` **(Proposal)**: the file opens **view only** (Proposal; Frage h62s, default A):
     it is shown, and editing, saving, "Save as" and the autosave recovery copy are off, with the notice "Made
     with a newer Curvyo (uses `<feature>`, new in Curvyo `<since>`). Editing and saving are off so nothing is
     lost." Edits that can never be saved would be lost work, and in a shared session they would reach newer
     peers. SVG export stays on; job output and Send are off (Proposal; Frage c53f, default B: a page that uses content
     this build cannot interpret would be cut or burned without it). For content an old build can show but
     would damage by editing (a new operation kind it would skip, a key whose meaning changed). The maker can
     still look and measure instead of being locked out. The backstops: while a read-only notice is set, core withholds history steps only (`commit_*`); the
     recovery copy, the relay update and the window-link update are withheld by guards in `curvyo-editor-wasm`
     (`recovery.rs`, `sync_events.rs`, `sync_records.rs`, `window_link.rs`), and `pack` refuses a save
     (`docs/guides/format-features.md`, "UX notes: view only and refusal").
   - `required`: refused, naming the feature and the first release that has it. For content an old build
     would draw, cut or burn wrongly and cannot even show safely.
   A newer container generation is always refused. Nothing is read partially: the check runs on the manifest
   before `document.loro` is touched, as now.
4. **Rules for a change, after the release (the architect checks them in review).**
   - *Add, never reinterpret.* A change of the meaning of an existing key, a new default for a missing key
     or a changed unit is a **new feature** (or a new key name); the old key keeps its meaning forever.
   - *A missing key reads as the default it had when the feature began;* the writer writes the key only when
     it is not that default, so a file made without the feature is bit-for-bit what an old build would write.
   - *Enums are open.* A reader maps an unknown variant to a stated fallback (`Unknown(raw)`, kept and written
     back untouched), never to the first variant. A new operation kind, node kind or paint kind is `readonly`
     at least; an old build shows it as a grey placeholder of its bounds and keeps its data.
   - *Nothing is deleted from the format.* A key that goes out of use stays readable for ever and is marked
     retired in the registry; a retired key is dropped on save only by the build that migrated it.
   - *Derived data is never required.* Caches, previews and thumbnails are rebuilt by any build; a file
     without them opens, and a build ignores the ones whose feature `v` it does not know.
   - *Pick the lowest level that is true.* `optional` unless an old build would produce a wrong result;
     `readonly` unless it cannot even show it right. Raising a level of a released feature is a new feature.
5. **One registry in `curvyo-document-core`** (`features.rs`): name, current `v`, level, the first release,
   the golden's file name, retired or not. A key written without a registry entry fails a test (the writer is
   checked against the registry on a document that uses every feature). Fixtures are named by feature, not by
   number: `cnc_pocket_clearing_v1.curvyo`, so a rebase no longer renames them.
6. **The release freezes the registry.** At each release CI stores the registry as `features.released.json`.
   A test compares the working registry with the last one: a released feature may gain a higher `v` with a
   migration and a golden, never lose a key, change its level downward or change what a key means; a removed
   entry fails. Two further tests keep the promise: a **future-file golden** (a hand-made file with an unknown
   optional feature, an unknown readonly feature, an unknown enum variant and unknown keys) must open, show,
   and for the optional case round-trip with those keys byte-identical; and the **last release's goldens**
   must open in the current build. Together they make an incompatible change a red build, not a bug report.
7. **Migration** stays per feature (`migrate_<feature>(from_v)`), on load, golden-tested. The Loro snapshot
   version keeps its own number and rule (ADR 0004 §9), since only it can change the bytes underneath.
8. **Files written before the first release** (the preview files) are **not read** (customer, Frage
   dqvc-1 B). The number is **frozen at 110 now** (built: no story raises it, the registry starts empty, the
   baseline is everything up to 110) and the cut is its own change at the release: raise the oldest readable
   `format_version`, delete the migrations below it and `migrate_page_kinds`, regenerate the goldens named by
   number under their feature names once. Cutting at the first registry, as first drafted, would have broken
   the golden tests of formats 100 to 108 for no gain before a release. After the cut an unreadable older
   file says "Made with a preview build of Curvyo, which this version cannot open." and offers nothing else.

9. **An older build saves a newer file without damaging what it does not know (customer, 2026-12-12).**
   Reading is half of it; the rule is that *saving* keeps the new content whole. Spike
   `curvyo-document-core/tests/spike_future_file.rs` (a file with unknown keys, a feature list and an extra
   member, opened, edited, saved by today's build) found:

   | What a newer file carries | Survives an older build's save today |
   |---|---|
   | Unknown keys in the root map, in an object's meta, a whole unknown top-level map (Loro) | **Yes**, even while the known part of the object is edited or its neighbour deleted |
   | Unknown fields in `manifest.json` (a feature list) | **No**: `Manifest` has three fields and is rewritten from them |
   | Unknown members of the zip | **No**: `pack` writes only the members it knows |
   | The file's own stamp (`format_version`, `app_version`) | **Overwritten** by the saving build |

   So the Loro half needs no work and the container half needs a **pass-through**, which this ADR makes part of
   the format:
   - *Manifest.* Unknown top-level fields are kept (`#[serde(flatten)]` into a map) and written back. Under
     `features`, the saver rewrites only the entries it knows and **never drops one it does not know**: it
     cannot tell whether the content is still used, so the list may only grow in an older build (the newer
     build prunes it on its next save). No stamp needs a maximum: a file with a higher
     `format_version` or Loro snapshot version than the build knows is refused on open, so a save never lowers
     one. `app_version` stays (the latest build) and `written_by` lists the last four builds, newest first.
   - *Members.* A member the build does not know is copied byte for byte. Only the derived members
     (`document.json`, `library.json`, thumbnails) are regenerated, and they are on a list in the registry, so an
     unknown name is pass-through by default and "derived" is the exception that has to be declared.
   - *Sync.* The relay and the folder sync carry Loro updates, which keep unknown keys across devices by
     construction; `pack_snapshot` and `pack_recovery` use the same pass-through, so autosave and recovery of
     an older build lose nothing either.
   - *Which level may be saved.* An older build may **save** a file whose unknown features are all `optional`;
     for `readonly` it may not (decision 3), because a feature it cannot interpret may depend on content it is
     about to edit. This is why most features should be built `optional` on purpose, by the next point.
10. **How to build a feature so that it stays `optional`: the guard.** New data that is derived from or
    depends on older data (a thread link on an RGB, a cached outline of a shape, a clip of a bitmap) stores a
    **fingerprint of what it depends on** next to the value (for the thread link: the RGB it was made for, the
    rule 0022 R9 already has). A newer build uses the data only while the fingerprint still equals the current
    older data; if an older build edited that, the data is silently not in effect and the newer build rebuilds
    or drops it. So an edit by a build that knows nothing of the feature can never leave a wrong result, and the
    feature needs no `readonly`. Registry rule: a feature whose data has no fingerprint and depends on edited
    content is `readonly`, not `optional`.
11. **What cannot be kept.** (a) A newer *Loro snapshot version*: the old build cannot import it, so it is
    refused (decision 6); this is the single hard wall, which is why a Loro upgrade is a format migration with
    goldens (ADR 0004 §9) and is held back until a release can carry it. (b) A newer container generation. (c) A
    node kind the older build does not draw: kept as an opaque node (data untouched, children kept; open and
    save write it back, `format_features_dqvc.rs`); the node is accepted only when the file lists an unknown
    non-required feature, otherwise the file is Damaged as before. Under an `optional` feature deleting it
    works and editing inside it does not; under `readonly` nothing is edited. It has no
    snapshot, so it is not drawn yet: the grey bounds placeholder needs a bounds key that the first new node
    kind defines (open until then; no bounds convention exists for an unknown kind, and none is invented here).

## Consequences

- No renumbering at merge, no fixture renames; two stories that both add a feature cannot collide.
- Files stay readable by older builds as long as they do not use something that changes the result, and where
  they do, older builds can often still open them read-only instead of failing.
- The manifest grows by a few lines; the check on open stays one pass over it.
- More discipline in review: every key belongs to a feature and every feature to a level. The registry and
  freeze tests make a forgotten entry or a silent reinterpretation a red build.
- Sync: the relay carries Loro updates, not files, so a `required` or `readonly` feature the other device
  lacks is handled at the pairing step as well. Built: the joiner compares the manifest of every document of
  the joined snapshot with its registry; `required` refuses the join ("Nothing was joined.", nothing is
  written), `readonly` writes the file whole and it opens view only (updates in, none out). **Built (option A, customer-confirmed):** the manifest feature list (name -> `v`, `level`, `since`) of a
  shared document travels with the workspace snapshot (it is the snapshot's own manifest) and with every
  presence payload (`features`, JSON inside the seal, absent when empty). An already-joined build compares a
  peer's list with its `REGISTRY` exactly like the join (`features::check`): an unknown `required` or `readonly`
  feature switches the session to view only for the rest of the session (the existing view-only machinery; the
  notice line names the feature and `since`) and it sends no further update; an unknown `optional` one changes
  nothing. A peer or relay that sends no list counts as "no features". No Loro change, no `format_version`
  change; the presence payload keeps `PRESENCE_VERSION` 1 because the field is optional both ways (as
  `pen_peer`), so no protocol ADR was needed. Unsaved local edits of the paused session stay in memory; the
  next save is refused like any view-only save (the rejected option C's gap, narrowed to that case).
  The options weighed were: **(A)** the room's snapshot and each presence record carry the sender's feature list
  (chosen); **(B)** a Loro-level marker (a format change, a new ADR); **(C)** accept the gap.
- The pass-through is the same code for Save, autosave, recovery and relay snapshots (`pack_members`), so one
  change and one test set covers all four; the spike's three `#[ignore]`d tests become its acceptance tests.
- The read-only mode is new UI (a notice, saving off): a UX note and the customer's word on the wording come
  with the story.
- Work: one slice (`features.rs`, manifest read and write, the three levels in `unpack` and the editor's save
  guard, the registry and freeze tests, the future-file golden, the cut of the old numbers). Touches
  `container*.rs`, `document.rs` constants and the golden tests; the frontend only for the read-only notice.
