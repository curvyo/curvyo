# ADR dqvc: Project file features instead of a format version per change

**Status:** Proposed 2026-12-12 (architect); `needs-customer` (persistence, document model). Amends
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
2. **A feature is a named capability** in `manifest.json`: `"features": { "<name>": { "v": <n>, "required": <bool> } }`.
   `v` counts the feature's own changes; `required` says an old build must not open the file.
   A writer lists exactly the features the document *uses* (no `cnc.pocket_clearing` entry in a file with
   no Adaptive pocket), so most files stay readable by every build.
3. **Reading.** A build refuses a file when the generation is newer than its own, or when a `required`
   feature is missing from its registry or has a higher `v` than it knows. The message names the feature
   and the first build that has it ("Opening this needs Pocket clearing, added in Curvyo 1.4."). An optional
   feature it does not know is ignored on read and its keys are kept on save, as the Loro keys are today.
   Nothing is read partially: the check runs on the manifest before `document.loro` is touched, as now.
4. **Which is which (the rule the architect checks in review).** *Optional*: the key adds information a
   build without it can drop or ignore with the drawing, the cut and the burn staying right (a colour
   history, a thread link, palette copies). *Required*: an old build would give a different result
   (a reinterpreted key, a default that changed, a new operation kind whose job it would skip). A change of
   the meaning of an existing key is a new feature name, never a new `v` of the old one that readers
   mistake for it.
5. **One registry in `curvyo-document-core`** (`features.rs`): name, current `v`, required, the first
   release, the golden's file name. A key written without a registry entry fails a test (the writer is
   checked against the registry on a document that uses every feature). Fixtures are named by feature, not
   by number: `cnc_pocket_clearing_v1.curvyo`, so a rebase no longer renames them. Doc comments on the
   constant give way to the registry's one line per feature.
6. **Migration** stays per feature (`migrate_<feature>(from_v)`), on load, golden-tested. The Loro snapshot
   version keeps its own number and rule (ADR 0004 §9), since only it can change the bytes underneath.
7. **Files written before this ADR** (`format_version` 1 to 110, the preview files) are read once through a
   table `legacy: format_version -> features`, the features that number added, so their old migrations
   keep working and are removed one by one when the customer says old files may go.
   **(Proposal)** *Cut at the first release instead:* drop the legacy table and every migration below the
   baseline now, as ADRs 0089 and 0106 did for single keys ("old files do not matter, pre-release").
   Less code, but every file a maker saved so far no longer opens. This is the customer's call (Frage dqvc-1).

## Consequences

- No renumbering at merge, no fixture renames; two stories that both add a feature cannot collide.
- Files stay readable by older builds as long as they do not use something that changes the result.
- The manifest grows by a few lines; the check on open stays one pass over it.
- More discipline in review: every key belongs to a feature and every feature to optional or required.
  The registry test makes a forgotten entry a red build, not a silent break.
- Sync: the relay carries Loro updates, not files, so a required feature the other device lacks must be
  refused at the pairing step as well (the same registry, compared on join). Open point for the PR that
  builds this; the file side does not depend on it.
- Work: one slice (`features.rs`, manifest read and write, the registry test, the legacy table, a
  migration of the goldens named by number). Rough size: small; touches `container*.rs`, `document.rs`
  constants and the golden tests only.
