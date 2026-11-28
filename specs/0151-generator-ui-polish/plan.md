# Plan for 0151 slice 2 (set up, then place)

Branch `story/generator-setup-first`. Criteria 9 to 18 of `specification.md`, with the architect notes of
`adrs.md` and the UX notes. Lead decisions of 2026-11-28 **(Proposal)**: subject line "New " plus the placed
object's name ("New path box", "New QR code", "New EAN-13"); Box from path keeps the shipped pick mode (and
ends in Select after a pick, as shipped); no knobs while armed.

Slice 1 (criteria 1 to 8) is Done, see the history of this file in git.

## Affected
- `curvyo-ui-core`: `instance.rs` (`new_record_with`, `new_ghost_record_with`, `place_with`),
  `instance_value.rs` (document-free `plan_value_snapshot`), `instance_switch.rs` (`switch_record`),
  `instance_source.rs` (`*_with` variants taking the starting params). No type changes.
- `curvyo-editor-wasm`: `session/generators.rs` (memory, pending object, ghost), `session/generators/panel.rs`
  (pending subject in the panel calls), `code_fonts.rs` (pending switch and font), `source.rs` (pick uses
  the remembered values), `session/history.rs` is untouched; `wasm_generators.rs` (two memory calls).
- `frontend`: `useEditorSession.ts` (memory handover on session swap), `PropertiesPanel.tsx` and
  `GeneratorBlock.tsx` (the pending block: "New <kind>" subject, no Stroke/Fill/object actions, Style tab on arming).

## Tasks
- [ ] 1. Tests first: `curvyo-editor-wasm/tests/generators_pending.rs` (9 to 17), CPU-time test per kind (18)
- [ ] 2. ui-core id-less variants (10, 11, 13, 14)
- [ ] 3. Session memory, pending record, panel/value/preview/switch/font on the pending subject (9, 12, 13, 15, 17)
- [ ] 4. Ghost from pending values, resting point, Enter places at the ghost (10, 11, 16)
- [ ] 5. Memory handover as opaque JSON on session swap (12, 18)
- [ ] 6. Frontend: pending block, subject line, Style tab on arming (9, 16, 17)
- [ ] 7. Spec, design-system and ux notes status; full gate into `gate-0151b.txt` (18)

## Not built / deviations (to be filled in)
