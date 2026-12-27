# ADR 57jb: Logical outputs in the machine config: format 2, pins and hooks, the hand switch

**Status:** Proposed (architect, 2026-12-27). The concept is the customer's (Frage 2sqz A, 2026-12-16: logical `M62` to
`M68` in a job, a message outside one). Frage 0rf4 and Frage 4bxh are open with built defaults (spec, "Customer
questions"). Every other part is **(Proposal)**. Not `needs-customer`: format 2 follows the version rules of ADR x7wr
decision 2 without changing them, and the project's `format_version` is not touched.
Spec [`bkdk`](../../specs/bkdk-canonical-machine-interface/specification.md) slice 2 (S2-C1 to S2-C17), feature notes
C4 and C28 in its `adrs.md`. This ADR amends:
- [x7wr](x7wr-machine-config-held-by-the-connector.md) decision 1 (format 2) and decision 7 (what the app writes);
- [gy9m](gy9m-connector-hooks.md) (Accepted; its text is not edited): add-on kind `switch`, the safe value after `end`,
  the hand switch, `Addons.value`;
- [e7py](e7py-open-connector-protocol.md): one message and two optional fields, as minors;
- [g7d3](g7d3-machine-type-extension-points-are-descriptor-tables.md): one column of the dialect tables.

*Amended by [ADR 0hq1](0hq1-outputs-from-operations-and-the-held-hand-switch.md), 2026-12-27: decisions 5 and 7: `SetOutput` also takes pins and a held job; pins get an off word at a job's end.*

## Context

- The canonical parser already reads `M62` to `M65`, `M67`, `M68` (`Instruction::Output`, logical numbers, E3) and the
  marker (`Instruction::Addon`). Both translators refuse every `Output`; `to_cnc` refuses every marker, `to_laser` every
  marker but `air`.
- The air pump is a laser section's `AirChoice` (`Analog { output }` or `Marker { hook }`) and reaches the GRBL writer as
  `AirDrive` on `LaserBlock.flow`, deduplicated by `FlowState`. The golden `air_pump_hook.gcode` writes `G4 P0` and the
  marker straight after a burning `G1` under `M4`: a standstill under `M4` is dark, and under `M3` the writer writes `M5`
  first.
- The connector reads markers from the text it streams (`grbl/controller/job.rs`), runs `start` at the job's gate,
  `set` per marker after the dwell's `ok`, `end` with the result, and `end stopped` at its own start. Restart re-applies
  each add-on's last marker value (`addon::values_before`). The GRBL modal reader refuses every `M6x` word, `M67`
  included, so a restart after an output pin is refused today with the word.
- `connector.toml` add-ons: at most 2, kind `air-pump` only, `CONFIG_FORMAT` 10.

Options for where the output map lives:
- **A. A top-level `outputs` list of the machine config, the air choice naming an entry (chosen).** Outputs are the
  machine's, not a job mode's; a relay serves laser and spindle jobs alike.
- B. A list per section. Lost: one relay would be two entries that can disagree.
- C. In `connector.toml` beside the add-ons. Lost: a member cannot read it (`GetConfig` is an owner's), and the app's
  export needs the map.

## Decision

1. **Config format 2** (`machine_formats_core::gcode::config::outputs`, new module).
   - `MachineConfig.outputs: Vec<OutputEntry>`, at most 16, left out when empty.
   - `OutputEntry { output: OutputNo, name: Option<OutputName>, kind: OutputKind, target: OutputTarget }`:
     - `OutputNo` 1 to 999;
     - `OutputName` 1 to 24 printable ASCII;
     - `OutputKind` `digital` or `analog`;
     - `OutputTarget::Pin { number: PinNo }` (0 to 15) or `OutputTarget::Hook { id: HookId, safe: AirFlow }` (`safe`
       0 to 100, default 0, written only when above 0). `safe` sits in the hook variant, so a pin with a safe value is
       not representable and is refused as an unknown field with its path.
   - `AirChoice::Output { output: OutputNo, default_flow_pct: AirFlow }` beside `None`, `Analog` and `Marker`.
   - `MachineConfig::format()` is 2 when `outputs` is not empty or the air is `Output`, else 1; `FORMAT_NEWEST` is 2.
     A format-1 air choice is read as it is, never converted to an output (x7wr decision 1's "reads format 1's air
     choice as output 1" is replaced), so a format-1 file is rewritten byte for byte.
   - The rules that need no controller fact are the type's own (`try_from` of the stored form), so the app and the
     connector refuse alike, with the dotted path first: a repeated `output`; two entries on one hook; two entries of
     one kind on one pin number (a digital `P3` and an analog `E3` are different pins on grblHAL); more than 16; an
     air output that no entry holds or that is digital; an entry on the hook or the analog pin of a format-1 air
     choice (`Marker` or `Analog`), so one device is never switched by two paths. A hook id the connector has not
     announced is not refused.
2. **Translation** (`machine_formats_core::gcode::canonical::outputs`, new module; one function per family edge).
   - An `Output` instruction is resolved against the config into a `Switch` (`machine_formats_core::gcode::Switch`,
     new): `Pin { word: OutputWord, pin: PinNo, level: Option<u8> }` or `Hook { id: HookId, value: u8 }` (the whole percent types of the crate: `AirFlow` in the config, bare `u8` in the switch, a debt row).
     A `Switch` writes its own lines: the job's word with the pin's number, or `G4 P0` and the marker.
   - Pin words are a column of the dialect tables (`pin_outputs`, g7d3): true for `mill-grblhal` and `laser-grblhal`
     only. Any other key refuses a pin switch with its line and the dialect's name.
   - A hook switch is written on every dialect; the controller side is the connector's (decision 4).
   - A hook value is the word's (0 for `M63`/`M65`, 100 for `M62`/`M64`, `Q` for `M67`/`M68`, rounded to a whole
     percent); a digital entry writes 0 or 100. A `Q` outside 0 to 100 and a word whose kind is not the entry's (`M67`
     on a digital entry) are refused with their line.
   - A marker in the text: `(curvyo addon air <v>)` in a laser job whose section has an air choice is that air pump,
     as in slice 1b, so an older app's job still runs; every other marker is a hook switch on the add-on it names. The
     translator writes `G4 P0` before a marker that has none, so the hook always runs with the machine standing.
   - **Laser:** the air output folds into `LaserBlock.flow` and `AirDrive` (a pin is `AirDrive::Analog`, a hook
     `AirDrive::Marker`), so `FlowState` gives today's bytes. Every other switch is a new in-place element: `LaserBlock`
     gains `switches: Vec<BlockChange>` (`BlockChange::Output(Switch)` or `BlockChange::Flow(u8)`, a laser-private enum, so
     `gcode::Switch` stays Pin or Hook) written in program order at the block's start, after the air's own lines, with
     `M5` first under `M3` as the flow lines do. A flow that comes after a switch of the same stop stays after it. The
     changes of the closing travel's block are written before the end; changes after the last move go to
     `LaserProgram.end_switches`, written after the air's closing lines and the closing `M5`. Two changes of one add-on
     at one boundary keep file order.
   - **Spindle:** `Extra::Switch(Switch)`, written before the next move like the other extras; a switch before the
     spindle start or after the last move is allowed (`guard_extra` does not apply to it) and is written before the
     first move or before the end lines.
   - **Where the machine may not stop.** A laser job is never refused: the beam is off at the stop (decision above).
     A spindle job refuses a hook switch whose nearest motion before **and** nearest motion after are both working
     moves (feed, arc, drill), a cut in progress; a rapid on either side, a dwell, a pause, the job's start and end
     allow it. A pin switch is never refused by this rule.
   - `Translation.hooks: Vec<HookUse { line, output: Option<OutputNo>, id: HookId }>`, the first line per add-on, is
     what the connector checks (decision 4) and what the app's export check names.
3. **The app writes** `M67 E<n> Q<flow>` for an air output on a pin and `M68 E<n> Q<flow>` on a hook, where `n` is
   the logical number; `from_laser_program`'s `air_pump: bool` becomes an `AirWord` (`None`, `Marker`, `Output { n,
   word }`). A logical number is the lowest unused from 1, for a pin and a hook alike, kept once written; the pin's own
   number is only the target. Every `SetMachineConfig` the app sends carries the connector's current `outputs` with
   only the air's entry changed, so a Drive edit never drops the relay; the app reads the other rows from the
   `MachineConfig` push, never from the profile. The app writes format 2 only when `Welcome.formats.config` holds 2;
   otherwise Move writes slice 1b's format-1 air choice.
4. **The connector.**
   - Intake refuses, before the first byte, every output block on a LinuxCNC controller (no verified "wait until motion
     is complete" there, C4) and every `HookUse` whose add-on is not configured or not installed (missing,
     not-root-owned, writable, not-executable). A failed last call does not refuse: the job's own `start` retries it
     and the pause of criterion 51 applies. `Held` gains `unavailable`, the announced add-ons that cannot run with their cause (built; `installed` and `cause`
     were the first idea).
   - `connector.toml`: kind `switch` beside `air-pump`; a `switch` with `flow = true` is refused with
     `addons[i].flow`. `CONFIG_FORMAT` 11, `needed_format` 11 when any add-on is a `switch`, so an older connector
     says "written by a newer version". At most 2 add-ons and the hook protocol 1 stay.
   - The hook's `CURVYO_VALUE` for a `set` of an add-on without `flow` is 0 or 100 (`addon::environment`), one rule for
     markers, restart and the hand switch.
   - **Safe value.** The io hub's add-on part reads the safe values from the stored machine config the hub already
     holds (`inner.machine.machine_config()`) and is told on each change. After an `end` it runs `start`, then `set <safe>`
     (the hook contract: a `set` never follows an `end` without a `start`) where safe is above 0 (a job's gate and a hand switch then send no second `start`, so `start` and `end` stay paired): at a job's end, abort and alarm, at the link's loss, at its own start and when a config is stored while the connector runs. An add-on switched by hand with no
     job is owed its `end` and safe value too, at the link's loss and an alarm. A failed call here is a log line. The
     hand switch and the safe values live in a new `hub/addons/outputs.rs` (`hub/addons.rs` is at 489 lines).
5. **The wire** (additive, e7py minors; golden per message).
   - `SetOutput { output: u16, value: u8 }`, owner only. It runs `start` when the add-on has had none since its last
     `end` (a `set` never follows an `end` without a `start`, the hook contract), then `set`, and answers by pushing `Addons`. Refusals with existing codes only: `OwnerRequired`; a pin
     output `NotForController`; no config, an output it does not hold, or a value above 100 `InvalidConfig` naming
     `output`; a job running, held or paused `Busy`. A failed call shows in the entry's `cause`, `value` unchanged.
   - `AddonEntry.value: Option<u8>`: the value the last successful call left (`set v` gives v, `end` gives 0); left out
     when unknown.
   - `Formats.config: Vec<u32>` in `Welcome.formats`, the config formats read (`[1, 2]`); absent means `[1]`.
6. **Older and newer sides.**
   - Older app, newer connector: it ignores `value` (no `deny_unknown_fields`, e7py), shows a `switch` add-on by its raw
     kind and keeps it out of the air pump pick (`frontend/src/lib/addonsView.ts`), shows a format-2 config read-only
     (x7wr decision 6), and its `(curvyo addon air <v>)` jobs still run.
   - Newer app, older connector: `Formats.config` is absent, so no format 2 is written, the Outputs group is greyed and
     `SetOutput` is never sent; an older connector would answer `UnknownType`.
   - Older connector with a format-2 `machine-config.json` (downgrade): kept untouched, no canonical job (x7wr 6).
7. **Restart.** Hook outputs are rebuilt by `values_before` over the markers, unchanged. A pin word refuses a restart
   after it through the modal reader's existing word refusal, `M67` of the air included, as today.

## Consequences

- No new crate, no dependency, no error code, no hook protocol number, no project format step; canonical stays 1.
- Every format-1 golden and every byte of slices 1, 1b and qg91 slice 4 stays (S2-C17).
- Pins on dialects other than grblHAL's, outputs on LinuxCNC and the coolant word as a target wait for a machine that
  needs them; each is a dialect-table column or a connector check, not a new concept.
- Debts: `docs/technical-debt.md`, "What bkdk slice 2 leaves".
