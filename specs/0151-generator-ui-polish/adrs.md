# ADRs for the generator UI polish

Status: architect review of slice 2 (set up, then place), 2026-11-28. **No new ADR and no amendment for slice 2.**
Slice 3 (presets) adds ADR 0105, Proposed 2026-11-28 (section "Slice 3" below).
No public type of `curvyo-extension-core` or `curvyo-document-core` changes, and `format_version` stays.
Choices marked **(Proposal)** are the architect's and vetoable at the demo.

## ADRs this feature builds on

- [ADR 0080](../../docs/adr/0080-generated-objects-extension-trait-and-parametric-instances.md) §2 and §6: the generator contract and the instance
  mechanism. The pending object is one more arm of §6, held in the session.
- [ADR 0083](../../docs/adr/0083-box-from-a-closed-path.md) §2 and §13.13: the path box lands beside its source.
  `Edit::Draft` is what the ghost draws.
- [ADR 0089](../../docs/adr/0089-generator-joint-options-tabs-on-the-curve-and-joint-layout.md): `Param.initial`.
  Factory values are `Param::defaults`, as they are for a new object today.
- [ADR 0091](../../docs/adr/0091-qr-and-barcode-codes-extension.md) §3: `parts: []` is a refusal, and the last
  valid parts are kept.
- [ADR 0092](../../docs/adr/0092-codes-slice-2-1d-barcodes-symbology-switch-and-human-readable-text.md) §2 (the family), §3.3 (the one funnel
  that feeds glyphs) and §3.4 (Loading).

## Architect notes (2026-11-28)

1. **The pending target is implicit. The wasm API gets no new export for it.**
   - `generated_panel_json`, `set_generated_value`, `preview_generated_value`, `cancel_generated_preview`,
     `switch_generated_kind` and `set_code_font` act on the pending object while the panel's subject is pending.
     `generated_panel_json` then adds `"pending": true`.
   - The subject is pending while a segment is armed **and** the selection equals the one held when it was armed.
     Any other selection shows that selection (criterion 17). A placement selects the new object (criterion 11).
     Undo restores the step's earlier selection, so the panel shows "New <kind>" again (criterion 15).
   - On a pending subject the JSON leaves out the Parts rows, Convert, Replace outline and the knobs. The calls
     for them (`convert_selected_generated`, `begin_replace_outline`, `detach_generated_part` and
     `attach_generated_part`, the knob drag) refuse, because they act on the selection, which can be a real
     object (criterion 17). **(Proposal)**
2. **Ui-core gains id-less variants of four existing functions. No type is added or changed.**
   - `new_record`, `new_ghost_record` and `place` start from given `StoredParams`.
   - `plan_value` gets a document-free core over a `GeneratedSnapshot` (`NodeId::NONE`, as `ghost_path` already
     uses) plus the fill for the Finder-colour branch. A pending object takes the fill of the style a new
     object gets. `plan_value` remains its document wrapper.
   - `switch_kind` gets a pure arm built on `carried`.
   - `instance_source::preview` and `place_from_source` take the starting params.
   - `ValuePlan`, `Switched`, `GeneratedRecord`, `StoredParams` and `GenerateRequest` stay as they are. This is
     additive, reversible in one PR, and needs no ADR.
   - Rejected: calling `extensions::generate_object` from editor-wasm, because it skips the glyph funnel of
     ADR 0092 §3.3. Also rejected: a hidden scratch `Document` that holds the pending object, which costs a
     second Loro doc and commits nobody undoes.
3. **The memory lives in the session, never in a core crate or a file.**
   - `GeneratorsState` holds one map from kind (`<extension>/<kind>`) to the full normalised `Generated.params`.
     A `ParamKind::Path` value (the path box's outline) is never kept: it comes from the selection.
   - "Last placed or edited" means the latest write by this session that changes the parameters of exactly one
     generated object: a placement, a value commit, a knob-drag commit, a resize of that object alone, a
     Symbology switch or a font pick. A commit to the pending object counts too (criterion 12). A preview step,
     a cancelled preview, arming or releasing do not.
   - Undo, redo, remote sync edits, paste and duplicate never change the memory. It records what the maker last
     used; it is not document state. Following undo would need history hooks for tool state. **(Proposal)**
   - Pending edits are not undo steps; they write the memory directly (criterion 15).
   - On a **Symbology switch**, memory is kept per kind. Switching a pending code moves the armed kind and
     `family_kind`, carries the values with the same `carried` rule as a placed code (`0144` criterion 20), and
     writes the result to the target kind's entry. The source kind's entry stays. **(Proposal)**
   - **Across opens:** `Session::open` builds a fresh `GeneratorsState`, so the host hands the map over as opaque
     JSON (`generator_memory_json` and `set_generator_memory_json`). It does so whenever another session becomes
     the editor's foreground session. Library, thumbnail and background-workspace sessions never take part. The
     JSON lives only in the page's memory and is never stored. No process-wide static: a new `Session` without the
     handover is the "restart" that criterion 18 tests. **(Proposal)**
   - A remembered `FontRef` that the new document lacks is kept. The existing missing-face rule (`0144`) applies.
4. **The ghost reuses the existing draft path.**
   - `generators_draw_list` draws a Draft generation of the pending params, memoised on (kind, params) instead
     of the kind alone, so hover frames generate nothing.
   - A value step plans with `Edit::Param(key)`, as an in-place preview of a placed object does, and the ghost
     draws the Draft of the normalised params. The CPU-time test per kind (criterion 18) holds both generations.
   - The ghost no longer needs `pointer_position`. It rests at the last hover point, else the centre of the
     visible canvas (criterion 10).
   - `publish_code_glyphs` also publishes the pending record's face.
   - The path box keeps no ghost (criterion 14 over 10). It is placed beside its selected source, ignoring the
     click point, and still ends in Select, because the new box breaks the one-closed-outline selection. That is
     the exception to "stays armed".
5. **Codes: content validation and refusal on a pending object.**
   - `view()` on the pending snapshot yields each row's `problem`, the same status line as for a placed code.
   - The pending record keeps its last valid parts through `record_keeping`. It starts from the parts of the
     factory record, which always generates (the ui-core test of ADR 0080 §1). So when remembered content is
     invalid, the parts come from the factory record.
   - Placing is never blocked, and the written record always has parts (`record_is_valid`). The new id enters
     `refusals` as refused, so it draws in the No solution look at once. `0144` has no "placeholder box"; this
     is its kept-outline look.
   - While the included sans is loading, the block and placing wait as they do today (ADR 0092 §3.4).

## Slice 3: generator presets (architect, 2026-11-28)

Customer decision 2026-11-28 (Frage 464 PRESET-STORE): presets live in the maker's profile and sync when
the maker switches their toggle on. **New ADR, not an amendment of ADR 0062**: 0062 is accepted, so its
decision text is not edited (`docs/adr/index.md`); presets add a record format of their own and a toggle
default that differs from 0062 decision 4.

- [ADR 0105](../../docs/adr/0105-generator-presets-as-a-synced-per-user-library-kind.md) (new, Proposed,
  `needs-customer`, accepted with the story PR; number to be reserved on `main`): presets as a fourth
  per-user library kind. Record `generator-presets/<uuid>.json` / `curvyo.generator-presets/<id>`,
  `format_version` 1; list map `generator_presets`, list format unchanged; off by default with no stream
  entry until switched on; 0062 merge rule; record and rules in `curvyo-ui-core`; no document
  `format_version` change.
- [ADR 0062](../../docs/adr/0062-synced-per-user-libraries.md): stream, toggle, merge, delete, removal,
  rotation, budgets reused; a note points at 0105.
- [ADR 0080](../../docs/adr/0080-generated-objects-extension-trait-and-parametric-instances.md) §2 and
  [ADR 0089](../../docs/adr/0089-generator-joint-options-tabs-on-the-curve-and-joint-layout.md): the read
  rule and `Param.initial` are the version tolerance.
- [ADR 0044](../../docs/adr/0044-workspace-only-unit-of-sharing.md): presets never reach another maker.

### Per criterion

- **19, 23 (save, rename, update, delete)**: ADR 0105 decisions 1, 2, 3 and 7. Update keeps the old
  record's keys the current schema does not know and never adds content to a preset saved without it
  unless "Keep the content" is ticked in its confirm; rename touches only `name` and `modified`; 64 KiB
  per record, a larger Save or Update is refused with the reason.
- **20, 22, 29 (list, Library)**: decision 10. The Generators set is built in from the registry and the
  session's list, never indexed. Presets list per kind; a Code family block lists the armed symbology's
  presets only **(Proposal)**.
- **21 (apply)**: decision 3. Placed object: one named step "Apply preset" writing the whole record, as
  `switch_generated_kind` does. Pending: no undo step, writes slice 2's memory. Outlines always stay the
  target's (a placed path box keeps its own).
- **24 (never in a document; unknown, newer)**: decisions 3 and 8.
- **25 (toggle off by default)**: decision 5. `library_first_sync` and `set_library_new_items` skip
  presets; no entry until the first switch-on.
- **26 to 28 (transfer, conflicts, privacy)**: decisions 4 to 6. Content = every `ParamKind::Text` value;
  with "Keep the content" off its keys are left out and applying keeps the target's content (decision 3,
  **Proposal**; the spec says "empty content", which would make a QR refuse).
- **30 (tests)**: ADR 0105 Consequences.

### Spec alignment (done by the product owner, 2026-11-28)

The spec names ADR 0105 (not an ADR 0062 amendment), uses the built `0116` texts ("from your devices"; no device name travels), makes the conflict loser a visible local preset, keeps the target's content for a preset saved without content (Frage 465 PRESET-CONTENT, default A keep content), and leaves the first-sync confirm unchanged. A Code block lists the armed symbology's presets only.
