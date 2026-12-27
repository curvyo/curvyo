# ADR 0hq1: Outputs from operations and the hand switch while a job is held

**Status:** Proposed (architect, 2026-12-27). Every part is **(Proposal)**. The concept is the customer's (Frage 0rf4 B,
Frage 4bxh B + C, 2026-12-27). Not `needs-customer`:
- the project's `format_version` stays 110 (one new Readonly feature, ADR dqvc);
- the machine config format stays 2, `connector.toml`'s `CONFIG_FORMAT` stays 11, the hook protocol stays 1, canonical
  stays version 1;
- `machine-formats-core` stays at v0.1.0;
- the wire gains one optional field and no message and no error code.

Spec [`bkdk`](../../specs/bkdk-canonical-machine-interface/specification.md), slice 2b (S2b-C1 to S2b-C16); feature note
C34 in its `adrs.md`. This ADR amends:
- [57jb](57jb-logical-outputs-in-the-machine-config.md) decisions 5 and 7 (`SetOutput` also takes pins and a held job;
  pins get an off word at a job's end);
- [e7py](e7py-open-connector-protocol.md): `Addons.pins`, an optional field;
- [dqvc](dqvc-project-file-features-instead-of-a-version-per-change.md): the feature `machine.operation_output`;
- [hg07](hg07-program-lines-in-the-machine-profile.md): `curvyo-library-core` holds a second type that both families
  share.

## Context

Read in the code on 2026-12-27 (branch `story/bkdk-slices-2-to-5`, crate checkout `machine-formats` 94bd52f = v0.1.0):
- The crate's canonical form, its resolver (`gcode/canonical/outputs.rs`) and both writers already take
  `Instruction::Output { word, index, level }`:
  - a hook becomes `G4 P0` plus its marker on every dialect;
  - a pin becomes its own word, on `*-grblhal` only;
  - a spindle hook between two cuts is refused;
  - an output that is the section's air output becomes the pump's flow.
- `from_laser_program` reads only `block.flow` and `block.air`; it ignores `LaserBlock.switches` and `end_switches`.
  `from_spindle_job_mapped` ignores `extras`. Both fields hold a resolved `Switch` (pin number or hook id), not a logical
  number. `Program.body` and `Instruction` are public.
- The page copy holds no output list. C28 decision 8: the laser profile pair holds only the air's entry; a CNC copy
  holds none. The session holds the connector's config in memory only (`config_links`, ADR x7wr decision 7, Frage
  hcqq B: nothing is stored for it).
- `SetOutput` refuses every pin (`NotForController`) and every state but no controller, Idle, Receiving, Ready and Done.
  While a job is active, `outputs_next` makes no call.
- `grbl/replies.rs` `on_answer` gives an `ok` to `owed` before the stream. A line outside the stream is therefore only
  safe while no stream line is in flight; `ChangeLine` is written only at a reported tool-change hold.
- In a feed hold the controller's planner is full and its receive buffer holds sent lines that are not answered. An
  `M64` written then is parsed only after Resume.
- The virtual GRBL is GRBL 1.1: its `M_CODES` hold no `M62` to `M68`, so a pin word gets `error:20`. The connector takes
  a `*-grblhal` key only from a controller whose banner says `GrblHAL` (`dialect_keys`).

## Decision

1. **The stored field.**
   - Each laser and CNC operation may hold one key, `output: { n, pct }`, in its `op_settings`. `n` is the logical
     output 1 to 999. `pct` is 0 to 100, for an analog output only. No pin or hook is stored: the target is the
     connector's.
   - The type is `OperationOutput` in `curvyo-library-core/src/operation_output.rs` (new). Its fields are newtypes,
     never bare numbers: `output: OutputNo` (the config crate's type, so the range 1 to 999 is written once) and
     `pct: Option<LevelPct>` (0 to 100, new in the same file). `OperationOutput::new(n, pct)` is the one way in from
     numbers, `None` when one is out of range. The bytes of the key do not change. It reads the key (a damaged key
     reads as damaged, as `air_flow_pct` does) and writes it.
   - It also gives the pair of canonical words for a config's entries:
     `fn words(&self, outputs: &[OutputEntry]) -> Result<[Instruction; 2], Missing>`, the on word then the off word.
     - A hook uses `M64` and `M65`, or `M68 Q<pct>` and `M68 Q<safe>`. The off word is the entry's `safe`; for a digital
       hook, `safe` above 0 is `M64`.
     - A pin uses `M62` and `M63`, or `M67 Q<pct>` and `M67 Q0`.
     - This mirrors `from_laser`'s `block_start`. It is one rule for both families.
   - For this, `curvyo-library-core` takes a new edge to the external `machine-formats-core` (the crate of the `curvyo/machine-formats` repository, pinned at tag v0.1.0, ADR g155). That is no new
     external crate, and it is pure and wasm32.
   - `curvyo-laser-core` (`operation_settings.rs`, `Stored.output`) and `curvyo-cnc-core` (`OperationSettings.output`,
     `operation_options_read.rs` and `operation_options_write.rs`) read and write it.
   - The feature is `machine.operation_output` v1, `Readonly`. `features_used::machine_operation_output` is true when
     any operation of a laser or CNC page holds `output`; `settings_hold` is laser-only, so this is a new helper over
     `any_operation` for both processes.
   - Golden: `curvyo-document-core/tests/fixtures/machine_operation_output_v1.curvyo`.
2. **Where the pick comes from: the config the session holds.**
   - The pick lists the config the session holds from the page machine's connector. It does not list the page copy,
     which has no outputs.
   - Without a held config (not connected), a stored field shows by its number. Send needs the connection anyway.
     Export of a job with an output is refused by name until the machine is connected (texts: `ux-notes.md`).
   - Rejected: the copy gains `outputs`. That is a laser record change and a CNC record change, a second project
     feature, and reopening the S1b-C19 and C22 copy comparison. It would also store the config, which Frage hcqq B
     says is not stored.
3. **The words in the canonical body, built in Curvyo.**
   - `curvyo-laser-core/src/job_write_outputs.rs` (new) builds the laser body:
     - `move_starts(program, body)` walks `from_laser_program`'s body in step with the program's moves. A travel, burn,
       mark, run-out or Z move takes one motion instruction. A sweep takes one `RasterLine` when one follows, else one
       `Feed` per run. A move without a block takes one instruction if it is a travel and none otherwise. The closing
       travel stands after `M5`.
     - The on word goes before the block's first motion instruction, so after its flow word and `M8`.
     - The off word goes after the block's last motion instruction, so before the next block's flow word. The last
       block's off word stands before the final `M5`, as `to_laser`'s `split_end` needs.
     - When the next block has the same pair, nothing is written between the two blocks. A block without an output that
       moves between two blocks with the same pair ends the run: the output is off for it ("directly after").
     - The marks span is remapped through the inserts.
   - `curvyo-cnc-core/src/gcode/canonical_outputs.rs` (new) builds the CNC body on `from_spindle_job_mapped`'s `starts`:
     - The on word goes before the operation's first feed, arc or drill. It therefore stands after the lead rapids and
       after any `T<n> M6` or `M3 S`.
     - The off word goes at the next operation's first start, stepped back over `ToolChange` and `SpindleOn`. The last
       operation's off word stands before the final `M5`.
     - Two operations in a row with the same pair carry the words once, unless an operation without an output has a move
       between them (it ends the run, as in the laser body) or the job changes the tool between them (**Proposal**: the
       output is off while the tool is swapped). A reference mark is no pass and ends no run.
     - `starts` is remapped for the job map and the pass starts.
     - So S2-C7 (as 57jb decision 1 restates it) never refuses a job Curvyo wrote.
   - The laser and CNC canonical entry points take one optional pair per block or operation.
   - Rejected: a crate change before this slice. A `from_laser_program_mapped` that returns per-move starts, as the
     spindle function does, is the cleaner API, but it waits for a tag. It is a debt row for `curvyo/machine-formats`.
4. **Export and the Send check: the connector's translation.**
   - A job with an operation output is exported as the connector writes it. Its canonical program goes through
     `canonical::write`, then `parse`, then `write_dialect(parsed, section key, Facts { s_max, air }, Setup { config })`
     with the held config. `s_max` is the copy's maximum power.
   - The same translation runs before Send. A `Refusal` on a line the session inserted for an operation reads
     "Operation <name>: <the words after `Line n: `>"; S2b-C4's words come out of the crate's own text.
   - S2b-C5 (no entry in the held config) and S2b-C6 (a hook target that `Addons` does not announce as usable) are
     the session's own checks. They run first.
   - A job without an output exports exactly as today.
   - Rejected: the dialect writer with resolved `Switch`es in `LaserBlock.switches` and CNC `extras`. That duplicates
     the resolver's rules and the block shape `to_laser` makes (`flow` the previous one,
     `switches = [Output(off), Flow(next), Output(on)]`), and nothing would tie the two byte streams together.
5. **The hand switch: a pin, and a held job.**
   - `addon/hand.rs` `hand_switch` returns `HandSwitch::{Hook { addon, value }, Pin { output, line }}`. `output` is the logical output the app asked for, for the answer and the readout. The line is
     `Switch::Pin { word: OnNow | OffNow | AnalogNow, .. }.lines()`: `M64 P<pin>`, `M65 P<pin>` or `M68 E<pin> Q<v>`.
   - A pin needs pin words in the dialect key. The key is that of the held job's mode, else the config's laser section,
     else its spindle section. Without pin words the answer is `NotForController`: "output 2 is a pin and mill-grbl
     writes no M64".
   - With no controller the answer is `WrongState`.
   - `Paused` joins the allowed states. Busy stays as it is for every other state, and also:
     - while an add-on call is in flight or being served;
     - while the job waits on a failed add-on (`addons.paused`; its Resume retries first).
   - A hook that the owner skipped for this job is "not available (skipped)".
   - Hub, hook, while held:
     - the `set` goes on the outputs queue, and `outputs_next` runs it while `job_active` only in `Paused` with nothing
       served;
     - the job's gate started every running add-on, so no `start` is sent;
     - a failure is the entry's cause (`own_reply`), never a pause.
   - Pin, a new `ControllerCommand::SetPin { line }`:
     - every other controller refuses it;
     - GRBL writes it in a new `grbl/pins.rs` with `Owed::Pin`, and only while no stream line is in flight and nothing
       else is owed. That is Idle, a reported tool-change hold, or a feed hold once the controller has taken every
       sent line.
     - Otherwise the answer is `Busy`, "The controller is still taking the job's lines". A word written behind
       unanswered lines would take a job line's `ok` and would act only after Resume.
     - A new `Event::PinAnswered { pin, error, busy }` carries the `ok`, the `error:n` or a `Busy` back; `busy` is internal to the connector (the pin word was not written because lines were still in flight) and is not on the wire: the hub turns it into the `Busy` answer. The hub answers `ok` with the
       `Addons` push and `error:n` with `Error { NotForController, <controller text> }`.
6. **Readout.**
   - `Addons.pins: Vec<PinValue { output: u16, value: u8 }>` in `addon/wire.rs`, keyed by logical output and left out
     when empty.
   - An entry exists only for a pin the connector set, by a job line it streamed or by hand, once the line was
     answered `ok`. It is pushed on change.
   - The GRBL controller keeps the values from the aux word of each line. The parser is a pure
     `gcode_words::pin_word(line) -> Option<(pin, value)>`: `M62` and `M64` give 100, `M63` and `M65` give 0, and `M67`
     and `M68` give `Q`.
   - The controller hands the values over through `Controller::pins()`, which is empty by default. The hub maps a pin
     to its output by the config.
   - `AddonEntry.value` stays for hooks. An older app ignores `pins` (no `deny_unknown_fields`).
   - Golden: one per message shape.
7. **Resume restores the job's value.**
   - At the first hand switch of an output in one hold, the hub notes the job's value:
     - for a hook, the add-on's last value, or the entry's `safe` when unknown;
     - for a pin, the controller's value, or 0.
   - A pin word by hand needs nothing in flight (decision 5), so this is the value at the last line the controller took.
   - On Resume, each noted output whose value now differs is restored first:
     - a hook by `set` on the outputs queue, with the Resume held in `resume_by`, which is `addon_resume`'s pattern;
     - a pin by `SetPin`.
   - Only when every restore has answered does the Resume reach the job machine.
     - Today `addons_turn` releases `resume_by` only when a served wait ends, and a plain feed hold serves none.
     - So the release point is new: after the last restore's successful `own_reply`, or its `PinAnswered`, with nothing
       left queued.
   - A failed restore leaves the job Paused with its cause. The notes are cleared at Resume, Stop and the job's end.
   - Continue job keeps S2-C11: a restart rebuilds hooks by `values_before`, and a pin word refuses it.
8. **Pins at the job's end.**
   - The GRBL controller keeps every pin a job line or a hand word set above 0 since the last job's end (or since the
     link opened). A pin switched by hand with no job is therefore off again at the next job's end (S2b-C10). The set is
     cleared after each job end's off words.
   - At Done, Stop or a failure, once the controller is Idle and nothing is owed, it writes each pin's off word:
     `M65 P<n>` for a pin last set by `M62` or `M64`, and `M68 E<n> Q0` for one last set by `M67` or `M68`. Nothing is
     written in Alarm or after the link is lost.
   - The air's analog pin is included: its safe value is off too.
   - An `error:n` is a log line, never a blocked end.
9. **The virtual GRBL proves it.**
   - `VirtualGrbl` gets a grblHAL identity, opted into by its constructor and by `grbl_virtual --grblhal`:
     - the banner is `GrblHAL 1.1f ['$' or '$HELP' for help]`;
     - `M62` to `M65 P0..15` and `M67` and `M68 E0..15 Q0..100` are non-motion actions;
     - `M64`, `M65` and `M68` act at parse, and `M62`, `M63` and `M67` act with the next block;
     - the pin states are readable for tests and are written to its log.
   - Without the flag it stays GRBL 1.1.
10. **Older and newer sides.**
    - An older connector of slice 2 translates and runs a job with operation outputs as it is. It answers a pin
      `SetOutput` with `NotForController` and a held one with `Busy`. The row shows the cause, and no ask flag is built.
    - An older app ignores `Addons.pins`; its hook switch is greyed while held, as before.
    - An older build opens a project with the field view only (Readonly).

## Consequences

- No new crate and no external dependency. One new edge: `curvyo-library-core` to the external `machine-formats-core` (pinned at v0.1.0, ADR g155; pure, wasm32, no new crate).
- No message, error code, config format or canonical version.
- `SetOutput` keeps its shape.
- New modules:
  - `curvyo-library-core/src/operation_output.rs`;
  - `curvyo-laser-core/src/job_write_outputs.rs`;
  - `curvyo-cnc-core/src/gcode/canonical_outputs.rs`;
  - `curvyo-connector-io/src/grbl/pins.rs` (`grbl/controller.rs` is at 478 lines);
  - `hub/addons/held.rs` if `hub/addons/outputs.rs` (305) passes 500.
- A pin by hand in a feed hold works only once the controller has taken the job's sent lines. In a long job's feed
  hold that is rare, and it is always true at a tool-change hold. This narrows S2b-C11 for pins.
- Debts are in `docs/technical-debt.md`, "What bkdk slice 2b leaves".

## Alternatives rejected

- The page copy gains `outputs` (decision 2).
- Writing resolved `Switch`es for Export (decision 4).
- A crate change first (decision 3).
- A pin word written behind unanswered job lines, counted in the stream's flow (decision 5). It acts only after Resume,
  so the hand switch and its restore would both run after the job went on.
