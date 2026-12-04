# ADR 0105: Generator presets: a fourth per-user library kind, a record per preset, synced only when its toggle is on

**Status:** Accepted with the story PR of `0151` slice 3 (#TBD), 2026-11-28; Proposed 2026-11-28
(architect). `needs-customer` (persistence/sync): the direction is the customer's decision of 2026-11-28
(Frage 464 PRESET-STORE: "Presets go into the profile and can be transferred via sync if you switch on the
button for it"); the decisions held as built; the **(Proposal)** items stay vetoable at the demo. Number to
be reserved on `main` by a chore PR (0097 to 0104 are reserved for the machine families). Spec:
[`0151`](../../specs/0151-generator-ui-polish/specification.md) slice 3, criteria 19 to 30. Extends
[ADR 0062](0062-synced-per-user-libraries.md) (a fourth entry family in the library stream; decision 4's
"on by default" does not apply to it). Uses [ADR 0080](0080-generated-objects-extension-trait-and-parametric-instances.md)
§2 (stored params, the read rule), [ADR 0089](0089-generator-joint-options-tabs-on-the-curve-and-joint-layout.md)
(`Param.initial`), [ADR 0038](0038-machine-profile-records.md) §1, §2 and [ADR 0055](0055-material-records.md)
§7 (the record envelope). Keeps [ADR 0044](0044-workspace-only-unit-of-sharing.md): presets never reach
another maker.

**In plain words (for the customer).** A preset is a small file in the same per-user folder as your machine
profiles and materials, never in a drawing. It stays on this computer until you switch its sync button on;
then it travels end-to-end encrypted to your own paired devices only, exactly as a machine profile does.
A preset made by a newer Curvyo, or for a generator this build does not have, is kept and shown greyed out,
never deleted or changed.

## Context

Curvyo has no general user profile or settings store. The per-user data on a computer is the per-user
libraries of `0116`: records in the Tauri `app_data_dir()` (`machines/<uuid>.json`, `materials/<uuid>.json`,
the `fonts/` folder, `devices/library.loro`), small choices in `app_config_dir()` (`machine-choice.json`,
`extensions.toml`, `font-library.toml`), and in the browser `localStorage` keys `curvyo.machines/<id>` and
`curvyo.materials/<id>` plus IndexedDB for font bytes. The record texts are read and written in Rust
(`curvyo-laser-core::record_envelope`, `library_merge`); `curvyo-app` commands and `frontend/src/platform/host.ts`
only move text. Sync is `curvyo-document-core::library_list` (a Loro map per kind of `{sync, text}`
registers, list format 2, gated only on `format_version`), carried by the device group room
(`curvyo-editor-wasm/src/device_group_library.rs`, `session/library_sync.rs`).

A generator's values are `StoredParams` (`curvyo-extension-core::param`, a JSON map of one-key unit values);
`Param::read` reads a missing, mistyped or out-of-range value as `default`, `Param::defaults` gives a new
object's values with `initial`. Kinds are named `<extension>/<kind>` (slice 2's memory key). Kinds come
from `curvyo-generators-core` **and** `curvyo-codes-core`.

## Options

**Where presets live**

| Option | Why it won or lost |
|---|---|
| **A. A fourth library kind: one record per preset beside machines and materials, a fourth map in `library_list` (chosen)** | The customer's "profile" is exactly this area; per-item toggle, merge, delete, removal and rotation of ADR 0062 apply unchanged; no new room, stream, crate or relay change. |
| B. One file `generator-presets.toml` in `app_config_dir()` | A whole-file register: two devices' edits of different presets conflict; cannot ride the per-item `{sync, text}` entries. |
| C. A library folder source of `0137` (presets as files the library index scans) | Presets are not pages or documents; would need a container format and sync through folder tools, not ADR 0062. |
| D. In the document | Refused by the customer (criterion 24). |

**Where the preset record and its rules live**

| Option | Why it won or lost |
|---|---|
| **A. `curvyo-ui-core` (chosen)** | Already knows the registry of all kinds (generators and codes), `StoredParams`, the kind id, and depends on `curvyo-laser-core`, so the envelope and `RecordMerge` are reused with no new edge. |
| B. `curvyo-extension-core` | The extension contract; a storage format is not its responsibility. |
| C. `curvyo-generators-core` | Misses the code kinds. |
| D. A new `*-core` crate | A crate for two small modules (CLAUDE.md §5). |

**The library list's format**

| Option | Why it won or lost |
|---|---|
| **A. A new root map `generator_presets`, list format unchanged (chosen)** | The format gate reads only `format_version`; a build without presets never reads the map and Loro keeps it in its replica and snapshots, so it keeps syncing everything else. Presets carry no blobs, so P22's pruning hazard does not arise. |
| B. Bump the list to format 3 | Every older build in the group would refuse the whole list and stop syncing fonts, machines and materials, for no safety gain. |

**Conflicts**: the 0062 rule (newest `modified` wins, the loser kept) is reused; silent last-writer-wins
lost for the same reason as in 0062 (an overwritten preset would vanish without trace).

## Decision

1. **Record.** `generator-presets/<uuid>.json` in `app_data_dir()` (desktop), `localStorage`
   `curvyo.generator-presets/<id>` (browser). Text, canonical pretty JSON as the other records:
   `{"format_version": 1, "id": "<uuid v4>", "generator": "<extension>/<kind>", "name": "...",
   "modified": <ms, passed in>, "params": {<StoredParams>}}`. `id` rule, file name, size gate and
   `format_version` gate are the shared envelope (ADR 0055 §7). Name 1 to 60 characters; uniqueness per
   kind is checked on Save and Rename only, so arrivals and conflict copies may repeat a name. Limits
   (Proposal): 64 KiB per record text (a QR's 8 KiB multiline text can escape to about 48 KiB of JSON),
   1,000 records; a Save or Update over the limit is refused with the reason. No seed: a placement draws
   its seed from the new node as today.
2. **What a preset holds.** The block's normalised `StoredParams` without every `ParamKind::Path` value
   (the outline comes from the selection, as slice 2's memory). **Content** is every `ParamKind::Text`
   value (today: the QR text and the 1D data); with "Keep the content" off its keys are left out.

   > **Note 2026-12-04 ([ADR 0108](0108-qr-content-types-typed-payload-builder-and-flat-content-keys.md)
   > decision 6):** content becomes every parameter marked `Param.content` (every Text value is marked, so
   > nothing changes for existing kinds); the QR content type and its typed fields are content.

3. **Version tolerance.** No per-kind schema version (speculative, §5); the read rule of ADR 0080 §2 is the
   tolerance.
   - **Apply** = `Param::defaults(schema)` (new-object values, `initial` included), overlaid by each preset
     key the current schema knows whose value `ParamValue::from_stored` reads and `Param::accept` takes
     (clamped); then the normal generate and normalise. Unknown keys are ignored, mistyped keys and
     removed choices fall back to the new-object value. The same preset gives the same object on pending,
     placed and Library targets. Two exceptions keep the target's value: every `ParamKind::Path` value (a
     placed path box keeps its outline; pending and Library place take the selected source's), and content
     keys the preset lacks (pending or placed: its own; Library place: slice 2's memory, else the factory
     value) **(Proposal)**.
   - **Update** writes the current block values (without outlines) plus the old record's keys the current
     schema does not know, so a newer build's values survive an older device. A preset without content
     stays without content; content enters only when the maker ticks "Keep the content" in the Update
     confirm. Rename rewrites only `name` and `modified`.
   - A record whose `generator` is unknown or disabled (`extensions.toml`), or whose `format_version` is
     newer, or which is damaged, is kept, listed disabled with the reason and synced verbatim; its
     `params` are never rewritten. Delete and the toggle work; Apply and Update do not; Rename works only
     for an unknown or disabled kind.
4. **Stream.** `LibraryKind::GeneratorPreset`, map `generator_presets`, entries `<uuid> = {sync, text}`,
   cap `MAX_PRESET_TEXT_BYTES` = 64 KiB (duplicated in document-core as plan P2 did). List format stays 2
   (1 without fonts). A test proves the map survives `snapshot_state`, `from_snapshot` and machine edits of
   a replica that never touches it.
5. **Toggle off by default (customer, Frage 464; overrides ADR 0062 decision 4 for presets).** A preset
   never switched on has **no entry**, not even a marker, so not even its id reaches the relay.
   `library_first_sync` and `set_library_new_items` skip presets; the first-sync confirm does not mention
   them. Switching on writes `{sync: true, text}`; switching off writes the 0062 marker and keeps every
   copy. A preset that arrives is on (the stream is the one source of truth). Without a device group the
   toggle is disabled (`0116` criterion 2).
6. **Merge.** `merge_preset_record` in ui-core: the envelope gate, then laser-core's newest-`modified`
   rule with the bytewise tie-break, returning laser-core's `RecordMerge`; `library_merge::decide` and
   `record_envelope::open` become public (additive). The "superseded without a copy" rule of `0116` holds.
   **Deviation from machines (Proposal):** a machine's loser is the hidden `<uuid>.conflict.json`; a
   preset's loser becomes a **visible local preset** with a fresh id (random bytes passed in), toggle off,
   named by `conflict_copy_name` ("<name> (from your devices)", P8: no device name travels), with the
   notice. Each device keeps its own copy locally; nothing duplicates in the stream.
7. **Delete.** Removes the entry; devices that hold the preset through sync remove their record (0062
   decision 4). No OS trash, no undo (criterion 23).
8. **Never in a document.** No `format_version` change; no preset text, id or name enters `.curvyo`,
   a recovery copy, a workspace room or the library index.
9. **Core/io split.** Core: `curvyo-ui-core::preset_record` (text, envelope, merge) and
   `preset_values` (save strip, apply overlay, update keep); `curvyo-document-core::library_list` (the
   kind). Session: `curvyo-editor-wasm` holds the parsed list, queues `LibraryWrite`s, applies a preset to a
   placed object as one named step "Apply preset" that writes the whole record (as `switch_generated_kind`
   does through `recording_named_guarded`), and feeds the glue. IO:
   `curvyo-app/src/generator_presets.rs` (list, write atomic, remove, ids gated) on `curvyo-storage-io`'s
   `read_dir_texts`, `write_atomic`, `remove_file`; browser `host.ts` prefix. A browser quota failure
   refuses the save with the reason. Every session loads the list at open and after each write, as
   machine profiles do. No new crate, dependency, relay or room change.
10. **Library.** The Library's Generators set is built in from the registry and the session's list; it is
    not a `LibrarySource`, never scanned or written to `library-index.json`.

## Consequences

- Goldens in `curvyo-ui-core/tests/fixtures/generator_presets/`: a box, a QR with and without content,
  an unknown kind, a newer format, a damaged text; a preset entry and its off marker in
  `curvyo-sync-core/tests/fixtures/library/`.
- Tests: apply on a schema with an added, removed and narrowed key; update keeps unknown keys; an unkept
  marker `ZQX-CODE-7731` absent from saved documents and the server data directory; the CPU-time test of
  criterion 30 (thread CPU time).
- Debt: the generic record envelope and merge rule live in `curvyo-laser-core` although presets are not
  laser; they move to a neutral crate when a further non-laser kind appears (`docs/technical-debt.md`).
- An older build in the group shows no presets and syncs everything else as before.
