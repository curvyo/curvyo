# ADR hg07: Program lines in the machine profile

**Status:** Proposed 2026-12-13 (architect). The customer answered Frage 72wk **A** on
2026-12-13: free text lines, one list per machine profile, in the profile's dialect, flagged but
never refused. This changes Frage 56dm A of `specs/t049-cnc-controllers` ("a controller is a
fixed set of rules"). Storage, feature level, placement in the output and what is left out are
the architect's **(Proposal)**. Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 3. Extends [ADR 0038](0038-machine-profile-records.md) (records),
[ADR 0039](0039-machine-profile-copy-in-the-project-file.md) (the page's copy) and
[ADR dqvc](dqvc-project-file-features-instead-of-a-version-per-change.md) (features).

*Amended by [ADR 0hq1](0hq1-outputs-from-operations-and-the-held-hand-switch.md), 2026-12-27: `curvyo-library-core` holds a second type, `OperationOutput`, that both families share.*

## Context

bCNC keeps header and footer G-code on the PC. The customer's request brings them back.

The G-code families are laser (`laser-core` `job_write_grbl.rs`, GRBL and grblHAL) and CNC
(`cnc-core` `gcode/`, eleven dialects). Both write from the page's **copy** of the profile (the
`mfg_profile` map, ADR 0039), which names each copied key explicitly. A value used by the writer
must therefore be in the copy, which makes it project content. The project `format_version` is
frozen, so new content is a dqvc feature. The profile **record** has its own format: laser 11,
CNC 14, with older builds skipping a newer record.

The connector refuses a job that is not ASCII (`RejectReason::NotAscii`).

Options:
- **A. Lines in the profile record and its page copy, with a feature** (chosen). This is what
  the customer asked for: per machine, and the job on a page writes what its copy says.
- **B. GRBL's own start-up blocks (`$N0`, `$N1`).** Rejected for this purpose: they run at every
  reset, not per job, and there is no footer. They are not part of `$$` (GRBL lists them with
  `$N`), so the Settings table of ADR fv64 does not show them.
- **C. Per page only.** Rejected: the customer's reference keeps them per machine, and a page
  already mirrors its machine.
- **D. A template language.** Rejected by the spec ("no template language").

## Decision

1. **`library-core/src/program_lines.rs`**, shared by laser and CNC as `connection` is:
   - `ProgramLines { header: Vec<String>, footer: Vec<String> }`.
   - At most 50 lines of at most 255 characters each (Proposal). Typing beyond that is limited
     with a notice; it is never refused.
   - `flags(line, max_line) -> Vec<LineFlag>` returns warnings only:
     - `NotAscii`: the connector refuses such a job, and the row says so;
     - `TooLong { max }`, against the dialect's line length;
     - `UnknownName(name)`, for a `{name}` that is not on the list;
     - `ModalChange`: `G20`, `G91`, `G18`, `G19`, `G93`, which break the moves Curvyo writes
       after them.
   - Every line is written as typed.
   - **Names, not a language.** A closed list per family, filled by that family's writer: laser
     `{s_max}`; CNC `{tool}` and `{rpm}` of the first run. An unknown `{x}` is written as typed and
     flagged.
2. **Record.**
   - Keys `program_header` and `program_footer` (string arrays, left out when empty) in the laser
     and the CNC record.
   - One record format bump per family in the slice 3 PR: the next number after slice 1b's
     (laser 12 to 13 and CNC 15 to 16 if 1b ships first).
3. **Page copy and features.**
   - The same two keys in the copy (`machine_profile_copy.rs`, `profile_copy.rs`).
   - New features `laser.program_lines` v1 and `cnc.program_lines` v1, level **readonly**, with
     `used` set when a copy holds a non-empty list.
   - The level follows the `laser.air_pump` precedent: an older build would write different
     output without a word and drop the lines on an edit of the copy.
   - Goldens `tests/fixtures/laser_program_lines_v1.curvyo` and `cnc_program_lines_v1.curvyo`, and
     the older-reader test (`docs/guides/format-features.md`).
4. **Where the lines go.**
   - Header lines come after the dialect's fixed preamble (Curvyo's own modal line stays, because
     the moves rely on it) and before the first spindle or laser word and the first move.
   - Footer lines come after the last move and the spindle or laser off, and before the program
     end word.
   - Every job file gets them, whether sent or exported (criterion: Send and Export use the same
     lines). Frame, focus pulse and the connector's own moves do not.
   - With no lines, the output is byte-identical to today's goldens.
5. **Left out (Proposal; a deviation from the spec's slice 3 list):** decimal digits, arc
   accuracy and a separate start-up line. The fixed rules per dialect stay (`t049`), and a
   start-up line is the first header line. Nothing in Frage 72wk asks for more, and each item
   would be more format content and another writer branch. A later story adds one if the customer
   asks.
6. **The UI** is the Program group of the Machine pane's Settings tab
   ([ADR me2y](me2y-machine-pane-as-a-side-pane-with-session-state.md)). It edits the profile
   record through `edit_machine_record`; a page's copy follows by the existing copy rules of
   ADR 0039. It is not part of Write, and locks do not apply (the lines are the app's data, not
   the controller's).
7. Cutter and embroidery profiles get nothing.

## Consequences

- An older build opens a page whose copy holds lines as view only. This is the readonly feature's
  purpose, and it is stated in the feature registry.
- A typed `G91` or `G20` can spoil a job. It is a warning on the row, never a block (permit over
  refuse). Header lines that hold motion are the maker's responsibility; the output check does not
  analyse them.
- One shared type and one flag function for two families. No trait, no new crate and no new
  dependency.

**2026-12-25 (bkdk slice 1b, Frage vg4t B, S1b-C25):** for a machine that is connected, the record holds a copy of the config the connector holds, and Send writes from the connector's config (the page's job goes as canonical text, bkdk S1b-C20); a config the connector holds and the app takes is a change of the record like a local edit, and R4's offer "Update <n> pages" (ADR 0098 decision 5) is made after it, too; the pages keep their copy until it is pressed. The mechanism of this ADR is unchanged.
