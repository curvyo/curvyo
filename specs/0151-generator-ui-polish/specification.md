# Generator UI polish: nothing armed by itself, arm and disarm by hand, then a better look

Status: **Slice 1 Done (PR #527, 2026-11-27); slice 2 (set up, then place) Done (PR #535, 2026-11-28)**; slice 3 (generators in the Library) Draft (Idea)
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
5. Given a segment was placed once, then it **stays armed** (lead decision 2026-11-27 **(Proposal)**, replacing "disarmed after one placement, Shift keeps it armed"): the tool stays active, the new object is selected so the maker edits it at once, and the next click or Enter places another one; the maker releases the segment by pressing it again or with Escape. **Box from path** (`0149`) is armed only while a single closed object is selected; with another selection it is disabled with the hint "Select one closed shape first." and arming is refused (unchanged rule, now shown in the hint).
6. Given the bar, then every segment has a **tooltip** with its name, what it makes in one line and its shortcut if any ("Box: a laser box with finger joints"), and the hint line of criterion 2 is the single place the armed state is also written in words (not colour alone); each segment is reachable and operable by keyboard (Tab, Space or Enter to arm, Escape to disarm) and the pressed state is announced (`aria-pressed`).
7. Given save and reopen, then nothing about arming is stored (it is tool state, not document state); given the tool is left and entered again, then it starts unarmed again (criterion 1).
8. Given the gate, then acceptance tests cover criteria 1 to 5 (entry arms nothing; arm, place, undo; toggle off; switch; Escape cascade; stays armed after a placement; Box from path disabled without a closed selection) and a keyboard-only run of criterion 6.

## Built in slice 1 and left out (Proposal, 2026-11-27)

Built: criteria 1, 2 (arm), 3, 4, 5 (stays armed), 7 and the `aria-pressed` toggle buttons with Left, Right, Home and End moving
the focus without arming. **Not built:** the hint line of criteria 2 and 6 (the UX preview section 1.1 item 9 says "no hint
label, no notice"), the per-segment tooltips (only the Loading tooltip of the Code segment), the "Select one closed shape
first." hint and the keyboard-only acceptance run of criterion 6. A **Box from path** pick (`0149`) still ends in Select as
before; only the pointer-placed generators stay armed.

## Revised criteria (accepted behaviour that changes, customer-decided 2026-11-27)

- **`0141` criterion 1** ("pressing one places a generated object at the pointer") becomes: pressing a segment **arms** it; the **next click or Enter on the canvas** places the object (criteria 2 and 5 above). Entering the tool arms nothing.
- `0141` UX notes section 2 (Keyboard, Escape): the Escape cascade gets the step "disarm" first; the architect or UX engineer updates the notes text, not this spec.

## Customer decisions of 2026-11-28 (on `ux-preview.md` section 5)

- **GEN-FLOW (Frage 462; asked in chat as "Frage 408"): answered A**, set up, then place (concept A, slice 2). The customer adds that **C (generators in the Library with presets) "would also be great later"**: it becomes slice 3, Draft (Idea), not scheduled. Concept B (draw to size) is not chosen.
- **GEN-VALUES (Frage 463; asked in chat as "Frage 409"): answered "last used"** (the preview's option B): a new object starts with the values last used for that kind in this session.
- GEN-ESC was not asked; its default A (first Escape releases, second leaves the tool) is what slice 1 built.
- Numbering: `0158` already held Frage 408 and 409 (pen display), so the register records these two as Frage 462 (GEN-FLOW) and 463 (GEN-VALUES).

## Acceptance criteria (slice 2: set up, then place) (Ready for UX notes and the architect point below)

Words as in slice 1 ("armed", "segment"). A **pending object** is the not-yet-placed object of the armed kind with its parameter values; it exists only while a segment is armed.

9. Given the maker arms a segment (slice 1 criterion 2), then the Style tab opens and shows the **Generator block of that kind** under the subject line **"New <kind>"** ("New gear", "New box", "New rounded box", "New box from path", "New code"), with the same groups, fields, switches, strips, reset slots and clamps as for a placed object. Stroke and Fill sections are **not** shown (no object yet), and the on-canvas knobs are not shown. Given the maker releases the segment (press again or Escape) or leaves the tool, then the block goes and the tab shows what the selection shows, as before arming.
10. Given a segment is armed, when the maker changes any value in the block (type, drag, step, switch, strip), then the **ghost** at the pointer is redrawn from those values, live during a drag (reduced ghost drawing as in `0141`/`0147`). The ghost is true size. Given the pointer has not been over the canvas, or left it, then the ghost rests where it was last, else at the centre of the visible canvas.
11. Given a pending object with edited values, when the maker clicks the canvas (or presses Enter with the focus on the canvas, slice 1 criterion 2), then **one** object with exactly those values is placed at the click, selected, as one undo step "Add <kind>"; the segment **stays armed** (slice 1 criterion 5). The panel then shows the **placed object** (subject line "<Kind>", Stroke and Fill, knobs) so the maker edits it at once (each edit an undo step as today); the next ghost follows that object's values (criterion 12). A click in the panel never places and never disarms.
12. Given a kind has not been used in this session, then the pending object starts from the **factory values** (as today). Given an object of that kind was placed or one was edited in this session, then the pending object starts from the values of the **last placed or edited object of that kind** (placing in 3 mm plywood: the next box is 3 mm too). The reset slots show which fields differ from the factory value and lead back to it. These values are **session memory only: never saved in the document or in app settings**, gone on closing the app; opening another document keeps them **(Proposal)**. Edits made to a pending object before placing count as "last edited" for this memory.
13. Given a **Code** segment is armed, then the block shows **Symbology** and **Content** before placing: picking EAN-13 and typing its digits places that code at once; the bar glyph follows the symbology as today (`0144`). Content is part of the remembered values **(Proposal; the reset slot clears it)**. Given the content is invalid for the symbology, then the block's existing status line shows it and the ghost shows the last valid code or a placeholder box as `0144` does today; placing is not blocked.
14. Given **Box from path** is armed (needs one closed selected object, slice 1 criterion 5), then its block shows with the selected outline as source; the result is only built on placing (click or Enter). Given the selection stops being one closed object, then the segment is disarmed as slice 1 already does for a disabled segment. The corner marks on the outline before placing (UX preview section 2) are **not** part of this slice (UX notes decide, otherwise slice 2b).
15. Given values were edited before placing, then those edits are **not undo steps** (nothing exists to undo; **Proposal**); placing is exactly one step; Undo after placing removes the object and the segment stays armed with the same pending values. Releasing or leaving the tool discards nothing that matters: the values stay in the session memory of criterion 12 only when an object was placed or edited, a mere arming and releasing leaves the memory unchanged **(Proposal)**.
16. Given the keyboard, then: Tab moves from the bar into the block's fields; a field behaves as in the Properties panel (Enter commits it and does **not** place; Escape restores a field being typed first); Enter with the focus on the canvas places; with a segment armed and no field being typed, Escape releases it, a second Escape leaves the tool (slice 1 criterion 4, cascade now has "restore the field" in front). The block is operable without a pointer except placing, which is Enter on the canvas.
17. Given a selection exists when the maker arms a segment, then it **stays selected and unchanged** (only the panel shows "New <kind>" instead of its properties; the canvas keeps its selection marks). A click that places replaces the selection with the new object. Given the maker selects another object by other means while armed (layers list), then the panel shows that object, the segment stays armed, the ghost keeps the remembered values.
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

## Slice 3: generators in the Library with presets (Draft, Idea; not decided, not scheduled)

Customer 2026-11-28 on GEN-FLOW: "C would also be great later". Concept C of `ux-preview.md` section 2: generators become a Library set (`0137`, `0152`) with a tile per generator and the maker's **presets** ("Box 3 mm plywood", "Gear m2 z24") under it; a preset is a stored set of values for the block of slice 2; press, double-click, Enter or drag out places. **No criteria yet.** It needs a **customer decision before it can be written**: where presets are stored (a) in the document, (b) in app settings on this machine, (c) in the Library, shareable and synced (persistence/sync, so an ADR and a Frage under section 3 of CLAUDE.md). Recommendation for that future question: (c) if the Library gains per-user storage anyway, else (b). It also decides whether the Generators tool and bar stay next to the Library. Slice 2 is the base and does not block it; session memory (criterion 12) is the seed of presets.

## Later slices not covered (Draft, not decided)

The look of the Generators bar and block, the canvas marks of the rounded box and path box, and Box from path pick mode stay open in `ux-preview.md`; the customer's 2026-11-28 answers cover only the flow.

## Out of scope

- Any change to what a generator makes, its parameters, the file format (arming is tool state only).
- New generators; arming for other tools (Offset, Measure, Grid keep their behaviour).
- The later look-and-feel slices (above); concept B (draw to size); presets and the Library placement (slice 3, Draft); saving the remembered values anywhere.

## Questions for the customer

None open for slice 2: GEN-FLOW and GEN-VALUES are answered (above). For slice 1: "Stays armed after a placement" (criterion 5) and the placing by click, not at press, are Proposals; veto at the demo.

## UX notes

Slice 2: UX notes needed before Ready (the "New <kind>" subject line, tab opening on arming, ghost resting point, the panel switching to the placed object); preview concept A section 2 and mockup frames 1 to 3 are the base. Slice 1 needs none beyond the hints and tooltips of criteria 2 and 6; the UX engineer's preview (`ux-preview.md`) covers the later slices.

## Links

Requirements: R-EDIT-055
Related: `0141`, `0144`, `0147`, `0149`, `0052`
PR: same PR as `0144` slice 4 (customer 2026-11-27: all in one PR), #TBD
