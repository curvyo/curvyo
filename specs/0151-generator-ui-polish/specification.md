# Generator UI polish: nothing armed by itself, arm and disarm by hand, then a better look

Status: **Slice 1 Done (PR #527, 2026-11-27); slice 2 (set up, then place) Done (PR #535, 2026-11-28); slice 3 (generator presets in the profile and the Library, sync toggle) Done (PR #537, 2026-11-28); slice 4 (leftovers of the generator stories) Done (PR #540)** (ADR 0105 accepted with the story PR; Frage 465 default A, keep the content)
Priority: Should
Origin: Customer (2026-11-25, after PR #481: "functional now, the UI needs another pass"; 2026-11-27, translated: "nothing in the Generators tool is armed automatically"). Everything marked **(Proposal)** is the product owner's and vetoable at the demo.

## User value

As a maker I want the Generators tool to do nothing until I choose a generator, and to let me choose, change my mind and leave again with one click or Escape, so that I never place a box or gear I did not ask for.

## Relation to neighbouring specs

- **`0141` parametric generators** (Done, PR #455, revision 2): the Generators tool, its bar and the placing of a generated object. **Slice 1 revises criterion 1 of `0141`** (see Revised criteria). `0147` criterion 1 (Rounded box segment), `0149` criterion 1 (Box from path segment) and `0144` criterion 5 (Code segment) say "pressing it places ... at the pointer"; they read as **arm the segment, then place** from this slice on; their own text is not rewritten.
- **`0052` click to create shapes:** the same pattern (arm, click or press Enter on the canvas, one object); a generator behaves like a shape tool.
- **`0144`, `0147`, `0149`:** their segments are the segments of this bar; nothing here changes their parameters.

## Acceptance criteria (slice 1)

1. Given the maker presses the Generators tool (More tools card), then **no segment is armed**: the bar shows all segments (Box, Gear, Rounded box, Box from path, Code) unpressed, the pointer is the ordinary arrow, a click or Enter on the canvas places nothing, and no object is created or selected by entering the tool. Today the tool arms its first segment on entry; that is what changes.
2. Given no segment is armed and the maker presses one segment, then that segment is **armed** (pressed look, the pointer shows the placing cursor of `0052`); the bar's hint line names what the next click does ("Click the canvas to place a box.", **Proposal**); a click on the canvas (or Enter, `0141` UX notes section 2: at the pointer if over the canvas, else the centre of the visible canvas) then places one object with its defaults, selected, parameters in the Properties panel, one undo step "Add box" and so on as before.
3. Given a segment is armed, when the maker presses **the same segment again**, then it is **disarmed**: unpressed, ordinary pointer, nothing placed, the tool stays active; given another segment is armed, pressing a different segment **moves** the arming to it (exactly one armed at a time).
4. Given a segment is armed or not, when the maker presses **Escape**, then an armed segment is disarmed first (tool stays); a second Escape leaves the tool for Select, as the Escape cascade of `0141` UX notes section 2 says today (Proposal: the cascade gets one more step in front, nothing else changes).
5. Given a segment was placed once, then the tool **returns to Select** with the new object selected and the segment **released** (customer decision 2026-11-28, replacing the lead decision of 2026-11-27 "stays armed"; perhaps configurable later, not now). **Box from path** (`0149`) is armed only while a single closed object is selected; with another selection it is disabled with the hint "Select one closed shape first." and arming is refused (unchanged rule, now shown in the hint).
6. Given the bar, then every segment has a **tooltip** with its name, what it makes in one line and its shortcut if any ("Box: a laser box with finger joints"), and the hint line of criterion 2 is the single place the armed state is also written in words (not colour alone); each segment is reachable and operable by keyboard (Tab, Space or Enter to arm, Escape to disarm) and the pressed state is announced (`aria-pressed`).
7. Given save and reopen, then nothing about arming is stored (it is tool state, not document state); given the tool is left and entered again, then it starts unarmed again (criterion 1).
8. Given the gate, then acceptance tests cover criteria 1 to 5 (entry arms nothing; arm, place, undo; toggle off; switch; Escape cascade; a placement ends in Select with the segment released (revised 2026-11-28); Box from path disabled without a closed selection) and a keyboard-only run of criterion 6.

## Built in slice 1 and left out (Proposal, 2026-11-27)

Built: criteria 1, 2 (arm), 3, 4, 5 (stays armed; revised 2026-11-28, see below), 7 and the `aria-pressed` toggle buttons with Left, Right, Home and End moving
the focus without arming. **Not built:** the hint line of criteria 2 and 6 (the UX preview section 1.1 item 9 says "no hint
label, no notice"), the per-segment tooltips (only the Loading tooltip of the Code segment), the "Select one closed shape
first." hint and the keyboard-only acceptance run of criterion 6. A **Box from path** pick (`0149`) still ends in Select as
before; only the pointer-placed generators stay armed.

## Revised criteria (accepted behaviour that changes, customer-decided 2026-11-27)

- **`0141` criterion 1** ("pressing one places a generated object at the pointer") becomes: pressing a segment **arms** it; the **next click or Enter on the canvas** places the object (criteria 2 and 5 above). Entering the tool arms nothing.
- `0141` UX notes section 2 (Keyboard, Escape): the Escape cascade gets the step "disarm" first; the architect or UX engineer updates the notes text, not this spec.

## Customer decisions of 2026-11-28 (on the merged slice 2, PR #535)

These revise slices 1 and 2 (and apply to slice 3's Library placing); where a criterion below says otherwise, these win.

- **Placing ends in Select.** After a placement by click or Enter the tool returns to **Select** with the placed object selected and the segment released (no "stays armed"; perhaps configurable later, not now). Criteria 5, 11 and 15 read so: the panel shows the placed object in the Select tool; Undo removes it and nothing is armed. Placing from the Library (criterion 22) ends the same way.
- **The right mouse button never places** in the Generators tool: a right-button press or click does nothing (no placement, no arming change).
- **Nothing armed, a click on an object selects it.** In the Generators tool with no segment armed (after Escape, or on entry), a click on an object selects it and switches to the Select tool, as if Select had been active; a click on empty canvas does nothing.

## Customer decisions of 2026-11-28 (on `ux-preview.md` section 5)

- **GEN-FLOW (Frage 462; asked in chat as "Frage 408"): answered A**, set up, then place (concept A, slice 2). The customer adds that **C (generators in the Library with presets) "would also be great later"**: it becomes slice 3, Draft (Idea), not scheduled. Concept B (draw to size) is not chosen.
- **GEN-VALUES (Frage 463; asked in chat as "Frage 409"): answered "last used"** (the preview's option B): a new object starts with the values last used for that kind in this session.
- **PRESET-STORE (Frage 464): answered** (slice 3, translated: "Presets go into the profile and can be transferred via sync if you switch on the button for it."); see slice 3.
- GEN-ESC was not asked; its default A (first Escape releases, second leaves the tool) is what slice 1 built.
- Numbering: `0158` already held Frage 408 and 409 (pen display), so the register records these two as Frage 462 (GEN-FLOW) and 463 (GEN-VALUES).

## Acceptance criteria (slice 2: set up, then place) (Ready for UX notes and the architect point below)

Words as in slice 1 ("armed", "segment"). A **pending object** is the not-yet-placed object of the armed kind with its parameter values; it exists only while a segment is armed.

9. Given the maker arms a segment (slice 1 criterion 2), then the Style tab opens and shows the **Generator block of that kind** under the subject line **"New <kind>"** ("New gear", "New box", "New rounded box", "New box from path", "New code"), with the same groups, fields, switches, strips, reset slots and clamps as for a placed object. Stroke and Fill sections are **not** shown (no object yet), and the on-canvas knobs are not shown. Given the maker releases the segment (press again or Escape) or leaves the tool, then the block goes and the tab shows what the selection shows, as before arming.
10. Given a segment is armed, when the maker changes any value in the block (type, drag, step, switch, strip), then the **ghost** at the pointer is redrawn from those values, live during a drag (reduced ghost drawing as in `0141`/`0147`). The ghost is true size. Given the pointer has not been over the canvas, or left it, then the ghost rests where it was last, else at the centre of the visible canvas.
11. Given a pending object with edited values, when the maker clicks the canvas (or presses Enter with the focus on the canvas, slice 1 criterion 2), then **one** object with exactly those values is placed at the click, selected, as one undo step "Add <kind>"; the tool **returns to Select** and the segment is released (slice 1 criterion 5 as revised by the customer on 2026-11-28). The panel then shows the **placed object** (subject line "<Kind>", Stroke and Fill, knobs) so the maker edits it at once (each edit an undo step as today); the next ghost follows that object's values (criterion 12). A click in the panel never places and never disarms.
12. Given a kind has not been used in this session, then the pending object starts from the **factory values** (as today). Given an object of that kind was placed or one was edited in this session, then the pending object starts from the values of the **last placed or edited object of that kind** (placing in 3 mm plywood: the next box is 3 mm too). The reset slots show which fields differ from the factory value and lead back to it. These values are **session memory only: never saved in the document or in app settings**, gone on closing the app; opening another document keeps them **(Proposal)**. Edits made to a pending object before placing count as "last edited" for this memory.
13. Given a **Code** segment is armed, then the block shows **Symbology** and **Content** before placing: picking EAN-13 and typing its digits places that code at once; the bar glyph follows the symbology as today (`0144`). Content is part of the remembered values **(Proposal; the reset slot clears it)**. Given the content is invalid for the symbology, then the block's existing status line shows it and the ghost shows the last valid code or a placeholder box as `0144` does today; placing is not blocked.
14. Given **Box from path** is armed (needs one closed selected object, slice 1 criterion 5), then its block shows with the selected outline as source; the result is only built on placing (click or Enter). Given the selection stops being one closed object, then the segment is disarmed as slice 1 already does for a disabled segment. The corner marks on the outline before placing (UX preview section 2) are **not** part of this slice (UX notes decide, otherwise slice 2b).
15. Given values were edited before placing, then those edits are **not undo steps** (nothing exists to undo; **Proposal**); placing is exactly one step; Undo after placing removes the object and nothing is armed, and arming the kind again starts from the same values (remembered). Releasing or leaving the tool discards nothing that matters: the values stay in the session memory of criterion 12 only when an object was placed or edited, a mere arming and releasing leaves the memory unchanged **(Proposal)**.
16. Given the keyboard, then: Tab moves from the bar into the block's fields; a field behaves as in the Properties panel (Enter commits it and does **not** place; Escape restores a field being typed first); Enter with the focus on the canvas places; with a segment armed and no field being typed, Escape releases it, a second Escape leaves the tool (slice 1 criterion 4, cascade now has "restore the field" in front). The block is operable without a pointer except placing, which is Enter on the canvas.
17. Given a selection exists when the maker arms a segment, then it **stays selected and unchanged** (only the panel shows "New <kind>" instead of its properties; the canvas keeps its selection marks). A click that places replaces the selection with the new object. Given the maker selects another object by other means while armed (layers list), then the panel shows that object, the segment stays armed until a placement, the ghost keeps the remembered values.
18. Given the gate, then acceptance tests cover criteria 9 to 17: arming shows "New gear" without Stroke/Fill; changing Teeth redraws the ghost (CPU-time test per kind for the biggest default ghost, not wall time); placing uses the edited values; first-use factory values, second-use remembered values, factory values again after restart; code Symbology and Content before placing; one undo step; Escape order (field, release, leave); Enter in a field does not place; nothing of this is in the saved file (format version unchanged).

**Needs an architect?** Probably **no ADR**: the pending object is **tool state in the editor session** (`curvyo-editor-wasm/src/session/generators.rs`, next to `GeneratorsState`), not document state, no format change, no new crate, no dependency. One short **architect review, not an ADR**, before the plan: (a) the value and preview calls of ADR 0080 section 2 and the Draft of ADR 0083 section 13.13 today address a placed object by id; the pending object needs the same calls without an id, so the review decides whether that is one extra "pending" target on the existing wasm-bindgen API (preferred, no new public surface in a `*-core` crate) or a change to the core parameter types, and (b) that the session memory of criterion 12 lives in the session, not the core. If (a) needs a change to a public core type or to the `format_version`, that becomes an ADR amendment and the story goes back to Draft.

## Slice 2 as built (lead decisions of 2026-11-28, all **(Proposal)**, vetoable at the demo)

- Subject line: "New " plus the placed object's name ("New box", "New path box", "New QR code", "New EAN-13").
- Box from path keeps the shipped pick mode (never disabled; click an outline or Enter on the selection), and a pick
  still ends in Select (so "stays armed" does not apply to it, architect note 4); its block shows no source row. The
  Select bar's button builds with the values last used.
- No knobs while armed (they stay a Select-tool feature).
- An empty selection while armed also shows the pending block (UX notes 3.4); any other selection shows its own properties.
- The Tab bridge from the bar into the block, the "release returns to the earlier tab" rule and the memory write for a
  resize of one generated object are not built (resize of one object does not update the remembered values).
- Memory handover: the host reads `generator_memory_json` from the old session and passes it to the new one when
  another document becomes the editor's session; it is never stored.

## Slice 3: generator presets in the maker's profile and the Library, synced by a toggle (Done, PR #537)

Customer 2026-11-28 on GEN-FLOW: "C would also be great later"; and on PRESET-STORE (Frage 464, answered, translated): **"Presets go into the profile and can be transferred via sync if you switch on the button for it."**

**What "profile" is (product owner's reading, Proposal; there is no general user-profile or app-settings store).** The product has no per-user settings file; the maker's per-user data on a computer is the three **per-user libraries** of `0116` (Curvyo fonts, machine profile records `machines/<uuid>.json`, material records `materials/<uuid>.json`; browser: `curvyo.machines/<id>`), kept in the app data dir, never in a document, each row with a sync toggle that rides the device group room of `0096`/ADR 0040 (ADR 0062: second sealed stream `library_list`, entries `{sync, text}`). A **preset** becomes a **fourth library kind** of exactly that shape: a record file `generator-presets/<uuid>.json` (browser `curvyo.generator-presets/<id>`) in the app data dir, with the same per-item toggle, conflict rule and delete rule as machines and materials. ("Machine profile" of `0026` is a different thing and is not used.) The architect confirmed the mapping in **new ADR 0105** (not an amendment of ADR 0062; below); the customer's words "the button" are read as the per-item toggle of `0116`.

**Words.** A **preset** is a named set of the values of the block of one generator kind (the same values session memory of criterion 12 holds, including the Code content, criterion 13), saved by the maker. **Kind** as in slice 2 (box, gear, rounded box, box from path, code).

### Acceptance criteria (slice 3)

19. **Save.** Given a segment is armed (the pending block "New <kind>", criterion 9) or one placed object of a generator kind is selected (its block), then the block has a **Save as preset** button; pressing it asks for a name (default "<Kind> preset", then "<Kind> preset 2", ... as the `0026` rule; typed in place in the new list row, **Proposal**) and stores the current values of that block as a preset of that kind (a Code preset is per symbology, ADR 0105 kind `<extension>/<kind>`); the pending object and the placed object are unchanged, no document step, no undo step, the document is not marked changed. A name already used for that kind is refused with the reason on Save and Rename (no silent overwrite; arrivals and conflict copies may repeat a name); a name is trimmed, 1 to 60 characters. A record over 64 KiB or a 1,001st preset is refused with the reason (ADR 0105).
20. **List.** Given presets exist, then they are listed **per kind**: in the pending/placed block as a **Presets** row (a dropdown or short list, newest last, **Proposal**) showing only the presets of that kind, and in the **Library** browser as a built-in **Generators** set (`0137`, `0152`; not a scanned library source, never in `library-index.json`) with a tile per kind and its presets under it (concept C of `ux-preview.md` section 2; the Library surface is in this slice, customer wish C); both list the same records. A Code block lists the armed symbology's presets only (**Proposal**). A preset of a kind this build does not have, of a switched-off extension, of a newer `format_version` or a damaged text is shown **disabled with the reason**, kept and synced verbatim; Delete and the toggle work, Apply and Update do not. Given no preset of a kind, then the row shows "No presets yet" and the tile shows only the kind.
21. **Apply.** Given a segment is armed and the maker picks a preset in the block's row, then the pending values become the preset's (one undo-free change as criterion 15; the ghost is redrawn; the reset slots show the differences from factory; a value this build cannot take is clamped or reset with a notice, ADR 0105 decision 3; **a preset saved without content leaves the target's content as it is**, it never writes it empty) and the picked values enter the session memory of criterion 12; given a placed generated object is selected, then picking applies the preset's values to it as **one undo step** "Apply preset" (a path box keeps its own outline). A later edit does not change the stored preset.
22. **Place from the Library.** Given the Library tile or preset row, then press, double-click, Enter or a drag out places one object of that kind with the preset's values (tile: the last-used values, criterion 12; content a preset lacks comes from the session memory, else the factory value) at the pointer or the visible centre as slice 2, selected, one undo step "Add <kind>"; placing from the Library does **not** arm that kind's segment (the Library places, the bar arms; **Proposal**) and ends in Select (customer 2026-11-28). Box from path needs one closed selected object and is disabled otherwise with the reason.
23. **Rename, update, delete.** Given a preset, then it can be **renamed** (same name rule as 19), **updated** from the current block values ("Update preset", confirm; a preset without content gets content only if "Keep the content" is ticked there; values a newer build wrote that this one does not know survive), and **deleted** (armed trash as `0081`, no undo, **Proposal**); deleting a preset never changes an object already placed from it, and nothing links an object to its preset after placing (no live link).
24. **Where it lives.** Given a preset, then it is a record in the **app data dir** (desktop) or browser storage, in the maker's per-user area beside machines and materials, and it is **never written into a document file**: save a document, reopen it elsewhere, copy it to another maker: no preset text, name or Code content is in it (checked by a test on the saved bytes), the document `format_version` is unchanged, and a placed object carries only its own values as today. The record has its own `format_version` (record 1) and the usual envelope gate; an unknown or newer record is shown disabled with the reason and kept, never dropped.
25. **Sync toggle.** Given a preset row (and its Library row), then it carries the same symbol toggle "Sync to my devices" as a machine row (`0116` criterion 1): **off by default** (PRESET-SYNC default B, lead decision, **Proposal**, vetoable; customer: "if you switch on the button"; this differs from `0116` Frage 214, where the toggles default on); a preset never switched on has **no entry in the sync stream** (not even its id reaches the relay, ADR 0105 decision 5); disabled with the reason "Pair a device first" when no device is paired (criterion 2 of `0116`); the first pairing never switches presets on by itself (no confirm of `0116` criterion 3 for them).
26. **Transfer.** Given preset P1 with its toggle on on A and B paired (`0096`) and online, then P1 appears on B in the Library and the block's row within 30 s on a LAN server with the same values (Proposal, as `0116` 5), a notice "Generator preset <name> arrived." (built `0116` wording, no device name travels, **Proposal**), no input on B; a device offline gets it later; a browser device R behaves the same (`0116` 13). A later change on A (rename, update) reaches B within 2 s (Proposal); no document history step on either.
27. **Conflicts and removal.** Given the same preset edited on A and B offline, then the newer `modified` wins and the losing version is kept as a **visible local preset** (fresh id, toggle off) named "<name> (from your devices)" with a notice (rule of `0116` criterion 9, Frage 216 A; a machine's loser is a hidden `.conflict` file, a preset's is visible, ADR 0105 decision 6, **Proposal**); switching the toggle off keeps the copies on other devices as local presets with a notice (`0116` 10); deleting a synced preset deletes it on every paired device (`0116` 11); removing or leaving a device, a third device pairing and the key rotation follow `0116` 21 to 23 unchanged; presets whose toggle is off are never on the server (`0116` 4 and 27).
28. **Privacy.** Given presets, then nothing leaves the machine unless that preset's toggle is on **and** a device group exists; what leaves goes **only** through the maker's own end-to-end encrypted device group room (ADR 0040/0062), never to a workspace room, a collaborator, the catalogue, telemetry or any other service (R-SYS-007). **Code content** (a QR text, an EAN number) is part of a preset like any other value and can be personal (a Wi-Fi password, a URL): so (a) the Save as preset row of a generator with a text value (the Code family) has a checkbox "Keep the content", **on by default** to match slice 2 criterion 13 and `0144` (Frage 465 PRESET-CONTENT, default A, **Proposal**, customer may veto); off leaves every text value **out of the record** (not stored empty) and applying such a preset keeps the target's content; the same checkbox is in the Update confirm; (b) a preset with kept content shows a small "contains the code text" note on its row when its toggle is on; (c) the server holds only ciphertext (a preset with its toggle off is not on the server at all): a test with content `ZQX-CODE-7731` finds it nowhere in the server data (as `0116` 24), and not in a saved document.
29. **Library and bar.** Given the Library set is built, then the Generators tool and bar stay as slices 1 and 2 built them (concept C "in front of A's block", `ux-preview.md` section 2, not instead of it; the customer chose A for the flow and wished C for the Library); nothing in slices 1 and 2 changes.
30. **Keyboard and tests.** Given the keyboard, then Save as preset, the Presets row, rename, update and delete are operable without a pointer, and the toggle announces its state (`aria-pressed`). Given the gate, then acceptance tests cover 19 to 29: save from pending and from placed, name refusal, list per kind in both places, apply (pending: values and ghost; placed: one undo step), place from a preset, rename/update/delete, the saved document bytes free of presets (ZQX marker), record round trip and unknown-version handling, toggle off by default and disabled without pairing, A to B transfer, offline conflict copy, switch-off, delete, server data free of the marker, and a CPU-time test (thread CPU, not wall) that applying a preset to the biggest default ghost costs no more than a field edit.

### Slice 3 as built (implementer, 2026-11-28, all **(Proposal)**, vetoable at the demo)

- The preset button's label names the applied preset while the block still has the values it gave (compared, not
  stored as a flag): setting the values back by hand names it again (UX notes P1.3 says "Custom").
- "Keep the content" (Frage 465 A, on) is one checkbox under the preset row of a code block, read by Save; the Update
  confirm has its own, ticked when the preset holds content. The new row opens in rename with the automatic name.
- The Library Generators set is a section above the Sets view (not while searching): a row per kind and its presets;
  press or Enter places at the visible centre. **Not built (drag out, double-click and the drawn tile came in slice 4):** drag out of the Library, double-click, the tile drawn from
  the default ghost, the sync toggle in the Library rows (it is in the block's rows), roving focus across tiles.
- An arrival or a conflict copy whose record does not read is kept under a fresh id and listed disabled.
- A conflict notice names the loser's own name ("Preset <name> was edited on two devices; both kept.").

### Slice 3 customer decision (2026-11-28)

- **PRESET-STORE (Frage 464): answered** as quoted above: presets are stored in the maker's profile on this device and transfer through sync when the maker switches the sync button on. The product owner's readings that are **Proposal**: profile = the per-user library area (a fourth library kind), the button = the per-item toggle of `0116`, off by default, Code content kept by default with a checkbox, Library set and block row both, Library placing does not arm.

### Architect point (done)

**New ADR 0105** (Proposed 2026-11-28, `needs-customer` for persistence/sync; accepted with the story PR unless vetoed; not an ADR 0062 amendment): a fourth per-user library kind, record `generator-presets/<uuid>.json` (`format_version` 1), list map `generator_presets` (list format unchanged), record and rules in `curvyo-ui-core`, 0062 merge rule, toggle off by default with no stream entry until switched on, no document `format_version` change. See `adrs.md` slice 3.

## Slice 4: leftovers of the generator stories (Done, PR #540)

Closes gaps the earlier slices and `0144` slice 4 listed as "not built" or "left open". Nothing new is decided: each item
is an accepted criterion that was not built. Every gap was checked against `main` before it was built. No `format_version`
change, no new dependency, no new crate. Choices are **(Proposal)**, vetoable at the demo.

| # | Item | Source criterion | Built as |
|---|---|---|---|
| 1 | Hint line, per-segment tooltips, keyboard-only pass | `0151` slice 1 criteria 2 and 6, "Built in slice 1 and left out" | A status line right of the segment group says what the next click does ("Click the canvas to place a box.", "Click an outline to build a path box from it.") while a segment is armed, nothing otherwise; each segment has a tooltip "<Segment>: <what it makes>" (no built-in segment has a shortcut); Escape with the focus in the bar releases the armed segment, with none armed it returns the focus to the canvas where the second Escape leaves the tool. The keyboard-only run is a test of the bar's model (`frontend/tests/generatorsBar0151.test.ts`: one Tab stop, arrows move without arming, Escape), not a browser run. **Not built:** "Select one closed shape first." as a disabled Box from path segment: the pick flow of `0149` stays (it picks an outline under the pointer, no selection needed); the sentence is the Library set's. |
| 2 | Library Generators set: drag out, double-click, ghost tiles | `0151` slice 3 criterion 22, UX notes P9 | A drag out of a tile or preset row places one object at the drop point (badge "Add"); a double-click places exactly one object (the first press places, the second press of the pair does not); a tile shows the kind's default ghost as a small drawing (`library_generator_ghost_json`, once per kind; Box from path has none). **Not built:** roving focus across tiles and rows (P9.4), the sync toggle in the Library rows. |
| 3 | Shared colour picker with eyedropper for the Colour rows | `0144` slice 4 criterion 23, UX notes §3 | Finder colour and Background rows are the Fill's colour controls (swatch, eyedropper, hex, hue bar and saturation/value area, `ColourPicker`); a new eyedropper target `PaintTarget::GeneratedColour(n)` writes the pending or placed object's row (one step "Change finder colour" / "Change background" for a placed object, nothing for a pending one). Hex stays `#RRGGBB` (no alpha). |
| 4 | Detach part for the QR Finder | `0144` slice 4 amendments, "Detach part (item 4)" | The Parts group lists "Finder" for a QR code that has a Finder colour; the Background is never listed and stays refused in the core command. |
| 5 | SVG export, Strokes as paths, painted code | `0144` criterion 27 with `0024` criterion 146 | A painted code's part strokes follow the option: plain strokes without it, one filled outline path per part with it. |
| 6 | Budget tests measure wall time | `docs/technical-debt.md` entry, `CLAUDE.md` §5 | The listed tests (14 files still timed wall time; `clone_budget`, `stroke_to_path_golden` and `compound_path_interactivity` already used thread CPU time) take their time from `cpu_time` (`CpuInstant`, `cpu_time_of`, scaled by `CURVYO_BUDGET_FACTOR`) in geometry-core, document-core and editor-wasm; no budget changed; the debt entry is removed. |

## Later slices not covered (Draft, not decided)

The look of the Generators bar and block, the canvas marks of the rounded box and path box, and Box from path pick mode stay open in `ux-preview.md`; the customer's 2026-11-28 answers cover only the flow.

## Out of scope

- Any change to what a generator makes, its parameters, the file format (arming is tool state only).
- New generators; arming for other tools (Offset, Measure, Grid keep their behaviour).
- The later look-and-feel slices (above); concept B (draw to size); presets as a way to share with other makers (never; workspace stays the only unit of sharing, ADR 0044); saving the remembered values anywhere.

## Questions for the customer

**Frage 465 (PRESET-CONTENT): does a Code preset keep the code text?** A: yes by default, with a "Keep the content" checkbox on Save and Update (a Wi-Fi password or URL then sits in the preset and, if its toggle is on, travels encrypted to your own devices only). B: no by default (the checkbox starts off; the preset stores symbology and settings only). Recommendation: A. Default if unanswered: A. Customer may veto at the demo.

Lead decisions (Proposals, vetoable at the demo): PRESET-SYNC default B (a toggle per preset, off until switched on); the Library Generators set is in slice 3 (customer wish C), and placing from it does not arm the segment. PRESET-STORE (Frage 464) is answered. None open for slice 2: GEN-FLOW and GEN-VALUES are answered (above). For slice 1: "Stays armed after a placement" (criterion 5) and the placing by click, not at press, are Proposals; veto at the demo.

## UX notes

Slice 2: UX notes needed before Ready (the "New <kind>" subject line, tab opening on arming, ghost resting point, the panel switching to the placed object); preview concept A section 2 and mockup frames 1 to 3 are the base. Slice 1 needs none beyond the hints and tooltips of criteria 2 and 6; the UX engineer's preview (`ux-preview.md`) covers the later slices.

## Links

Requirements: R-EDIT-055
Related: `0141`, `0144`, `0147`, `0149`, `0052`
PR: same PR as `0144` slice 4 (customer 2026-11-27: all in one PR), #TBD
