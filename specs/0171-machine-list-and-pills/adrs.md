# ADRs for the machine list and the operation pill on every output page

Architect, 2026-12-05, for criteria 1 to 14 of `specification.md` (Frage 517 A, customer). Everything
is a **(Proposal)** unless it quotes a criterion, an ADR or a customer answer.

## ADRs this feature depends on

- [ADR 0101](../../docs/adr/0101-deletable-built-in-machines-as-a-synced-hidden-set.md) (new,
  `needs-customer`) decides how a deleted built-in is remembered and synced (slice 1).
- [ADR 0038](../../docs/adr/0038-machine-profile-records.md) §4 and §6: built-ins in code and the
  last pick. ADR 0101 amends both by a note.
- [ADR 0039](../../docs/adr/0039-machine-profile-copy-in-the-project-file.md): the page's copy,
  which is why the list can be empty.
- [ADR 0062](../../docs/adr/0062-synced-per-user-libraries.md) decision 2: one more map in the
  library list.
- [ADR 0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md) §4 and
  [ADR 0098](../../docs/adr/0098-one-output-page-for-every-machine-family.md) decision 4: the four
  libraries in one Machines tab.
- [ADR 0046](../../docs/adr/0046-laser-operations-record.md): operation nodes, shared by every family
  (slice 3).

## Decisions

**ML1. No project format change and no document migration** (criteria 3, 4, 5 and 14).
- **Pages.** Every output page already stores its machine as a copy (`mfg_profile`) with the
  machine's id. Deleting a machine, a built-in included, writes nothing into any project. A page
  draws, outputs and opens from its copy as before.
- **Projects.** `format_version` stays (100 on `main` today). Existing projects open unchanged.
- **Records.** Machine record formats are unchanged in all four families.
- **Test.** Criterion 4's guard: hide Generic GRBL router, then the CNC page's export equals
  `cnc_grbl_*.nc` byte for byte.

**ML2. Deleted built-ins are a synced hidden set** (criteria 2, 3 and 5; ADR 0101).
- **Storage.** `machines-hidden.json` beside `machines/`, or the browser key
  `curvyo.machines-hidden`. The library list map is `hidden_machines`.
- **No un-hide.** A hidden id is never removed. Add machine always adds an own copy with a fresh
  UUID (criterion 1), even for a machine that is still listed. The copy's name follows
  `copy_name`, so a second "Generic GRBL router" reads "Generic GRBL router 2".
- **Not an undo step.** Deleting a built-in is not an undo step: the inline confirm is the guard,
  and Undo would need an un-hide. Deleting an own machine keeps today's journal behaviour.
- **Upgrade.** Nothing is hidden at first, so every maker's list looks as before the update. No
  seeding and no migration step.
- **Older builds** ignore the file and the map, so a deleted built-in shows again there. Accepted:
  that build cannot delete built-ins anyway.

**ML3. Two lookups per family** (criteria 1, 4 and 5).
- **`predefined(id)`** covers the code built-ins and Blank machine of the kind (the profile
  type's defaults). It serves:
  - the Add machine pick, grouped by kind;
  - Add page when no machine of the kind is listed. That page's copy keeps the built-in's id, so
    a device where it is not hidden still matches it.
- **`listed(id)`** covers the built-ins that are not hidden, plus the records. It serves the
  Machines list, the page's machine picker, "in my machines" and Differs, Reset, Update, Use
  machine size and the connection.
- **Call sites.** Every `builtin(id).or_else(find)` (each family's `session/<family>/commands.rs`,
  `machines/mod.rs`, `view_json.rs`) moves to `listed`. The laser's `MachineProfiles.builtin`
  becomes `Option`.
- **"Add to my machines"** (criterion 4) is the existing Save as profile path. A built-in id gets a
  fresh UUID, and a deleted own id is saved under that id.
- **Built-in ids.** A test asserts that they are unique across the four families, because the
  hidden set is family-neutral.

**ML4. Collapsed rows are a local preference** (criteria 6 to 8).
- **Key.** One per-user key, `curvyo.machine-rows-open`: the set of open machine ids (UX MP). A
  missing id means closed, so a machine never seen before (after an update, or from sync) starts
  closed (criterion 6). Ids no longer in the list are dropped at the next write.
- **What opens a row.** Only three paths add an id: Add machine, Duplicate, and the Document tab's
  "..." request (built `requestRow`), which also focuses the header. The chevron, Collapse all and
  Expand all (criterion 7) toggle ids as the maker asks.
- **Not synced, not in the project, not an undo step.** It works like `curvyo.stitch-kinds-row2`.
- **Code.** Frontend only. No Rust change beyond the view's row data.

**ML5. One pill path for every kind** (criteria 9 to 13).
- **One operation model.** Every family stores its operations as ADR 0046 nodes with their
  members, so one family-neutral read of "operations holding this object, by own key or through a
  group or pick" serves the pill's draw (`look_overlay.rs`) and `pill_remove.rs`.
- **What goes.** Any per-family branch in those two files, which the plan's first task lists
  (criterion 13).
- **Kind symbol.** The symbol comes from the operation's kind through the family's kind list
  (`family_kinds.rs`), the same table the Select bars use.
- **Scope.** No crate, public API or format change. Everything stays in `curvyo-editor-wasm`.

**ML6. Budgets.** No new budget. The pill keeps `0165`'s frame budget on every kind, and the
Machines view stays a list of at most a few dozen rows.

## Central files

- **Slice 1:**
  - `curvyo-library-core/src/hidden_builtins.rs` (new);
  - `curvyo-document-core/src/library_list.rs`;
  - `curvyo-laser-core/src/machine_profiles.rs`;
  - `curvyo-editor-wasm/src/session/machines/mod.rs` and `session/{cnc,plotter,embroidery}/commands.rs`;
  - `curvyo-editor-wasm/src/session/library_sync_kinds.rs`;
  - `curvyo-app/src/machine_profiles.rs`.
- **Slice 3:** `curvyo-editor-wasm/src/session/operations/{look_overlay,pill_remove,family_look}.rs`.

## Findings for the PO

1. **Criterion 1:** "Picking one adds a copy as the maker's own machine". A deleted built-in
   therefore comes back as an own copy with a new id (ML2), never as the live built-in. A page
   whose copy still has the built-in's id keeps showing "Add to my machines" until it is picked
   again. State this in criterion 1 or 4.
2. **Criterion 5:** "a delete syncs as a delete" holds for built-ins through ADR 0101. A device on
   an older build still shows them.
3. **ADR 0101 is `needs-customer`** (persistence/sync). The lead batches the question. Default: the
   synced set, because criterion 5 already says so.
