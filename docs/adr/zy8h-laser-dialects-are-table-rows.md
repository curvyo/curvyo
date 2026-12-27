# ADR zy8h: Laser dialects are rows of one table: Smoothieware, FluidNC and Marlin

**Status:** Proposed (architect, 2026-12-27). Every part is **(Proposal)**. Not `needs-customer`: the project's
`format_version` stays 110 (one new Readonly feature, ADR dqvc), the machine config format stays 2, `connector.toml`'s
`CONFIG_FORMAT` stays 11 and the wire gains no message and no field. Spec
[`bkdk`](../../specs/bkdk-canonical-machine-interface/specification.md) slice 4 (S4-C1 to S4-C15), feature note C30 in its
`adrs.md`. This ADR amends:
- [0064](0064-laser-job-builder-and-output-writers.md): the GRBL writer becomes the one laser writer that reads a table row;
- [0065](0065-laser-output-settings-and-air-assist.md) §3: `output_format`'s closed list gains `smoothie`, `fluidnc`, `marlin`
  (laser profile record 17, project feature `laser.gcode_dialects`);
- [g155](g155-machine-formats-core-in-its-own-repository.md): three `laser::Dialect` variants, the table type and
  `laser::Dialect` facts in the public API;
- [g7d3](g7d3-machine-type-extension-points-are-descriptor-tables.md): the laser side gets the descriptor table the CNC side has;
- [fmbs](fmbs-smoothie-and-duet-take-jobs.md) decision 1: `FamilyRow.laser` is true for Smoothie, and `dialect_keys` of
  Smoothie lists `laser-smoothie`;
- [5wxg](5wxg-machine-database-in-connector-core-synchronised-by-release.md) and `cac8`: `default_key(Laser, ...)` maps
  `fluidnc`, `smoothieware` and `marlin`;
- [e7py](e7py-open-connector-protocol.md): no message and no field; `ControllerInfo.dialect_keys` gains the values
  `laser-fluidnc` (GRBL family) and `laser-smoothie` (Smoothie).

## Context

Read in the code on 2026-12-27 (branch `story/bkdk-slices-2-to-5`):
- `machine_formats_core::laser::Dialect` is `Grbl | GrblHal`; `laser::write` calls `write_grbl_marked` for both. GRBL's words
  are literals in `laser/grbl.rs` (468 lines): `$H`, `G21`, `G90`/`G91`, `G17`, `M5`, `M3 S0`/`M4 S0`, `M3 S<s>` before a burn
  under constant power, `M5` before a travel under constant power, `M8`/`M9`, `S` as `round(tenths × max / 1000)`.
- The two rows differ only in `pin_outputs` and in `translate.rs::air_of`, which writes an analog air pump only when
  `dialect == GrblHal`.
- `curvyo-connector-core/src/canonical/intake.rs::s_max_of` refuses every laser job whose controller reports no `$30`
  ("The controller reports no S maximum"), whatever the key. The app's Send grey (`send/canonical.rs`, `NO_S_MAX`) does the
  same.
- `FamilyRow.laser` is false for Smoothie; `dialect_keys(Smoothie)` is `["mill-smoothie"]`.
- The GRBL banner parser (`curvyo-connector-io/src/grbl/reply.rs`) takes any line that starts `Grbl `; FluidNC's banner is
  documented by third parties as `Grbl 3.x [FluidNC v3.x ...]`, so it reads as the GRBL family (unverified).
- `curvyo-laser-core`: `OutputFormat` (`machine_profile.rs`), `job_write.rs` (`dialect`, `write_frame`, `name`, `extension`,
  `file_type`), `machine_config.rs` (`dialect_of`, `format_of`), `machine_db_profile.rs::output_format_of` each `match` the
  two values. Record format is 16; `grblhal` came with record 11 and the project feature `laser.grblhal` (Readonly).

**Sources, each fetched on 2026-12-27; every word below stays unverified against real firmware.**
- smoothieware.org, *Laser cutter guide*: `S` "from 0 (0%) to 1 (100%)", for example `G1 X10 F300 S0.2`; "when using G0 the
  laser stays off, and when using G1 the laser is on, only during movement". No `M3`/`M4`/`M5` for the laser module.
- smoothieware.org, *Laser options*: `laser_module_maximum_s_value` "Maximum S-value accepted from G-code commands", 1.0 the
  standard; `laser_module_proportional_power` "true by default", `actual_power = requested_power × (current_speed /
  nominal_speed)`, which is dynamic power. `M221 P1` disables it only "temporarily" (*Laser cutter guide*).
- smoothieware.org, *Supported G-codes*: comments begin at `;`; `M3`/`M5` are "the configured spindle output"; `M9` turns off
  "coolant/auxiliary output"; no `M7`, `M8`; switch modules take "an arbitrary command" from the config, so there is no fixed
  air word.
- smoothieware.org, *Endstops*: "To home in CNC/GRBL mode you issue `$H`, (or `G28.2`)"; in that mode `G28` "does not home,
  it goes to a predefined park position"; otherwise `G28` homes. Which mode a board runs is its build and config.
- marlinfw.org, *M3*, *M4*, *M5*, *Laser/Spindle (2.0.9)*: `M3 I` "Continuous Inline Mode", `M4 I` "Dynamic Inline Mode",
  "`M5 I` returns to Standard Mode"; in these modes `S` "applies on the next `G1`/`G2`/`G3`/`G5` move" and "G0 moves are
  unpowered"; `S` is "the configured value range: PWM (default), Percentage, or RPM" (`CUTTER_POWER_UNIT`), PWM 0..255;
  `M8`/`M9` drive the air pump "when `AIR_ASSIST`" is built in; needs `LASER_FEATURE`. No fetched page names `SPEED_POWER_MAX`.
- marlinfw.org, *G17-G19*: only "when `CNC_WORKSPACE_PLANES` is enabled". *G21*: listed with `INCH_MODE_SUPPORT`;
  millimetres are taken as Marlin's default without it (as remembered, the page does not say).
- wiki.fluidnc.com: connection refused on 2026-12-27. Secondary pages (third-party wikis, LightBurn forum) say FluidNC maps
  `S` through the spindle's `speed_map` (often `0=0% 1000=100%`) and speaks GRBL's line protocol. No documented difference
  to GRBL's laser words was found, so every FluidNC row is GRBL's (S4-C3's rule).

Options:
- **A. One writer, one `const` row per dialect (chosen).** `laser/grbl.rs` becomes `laser/writer.rs` and reads
  `Dialect::row()`; the rows live in `laser/dialects/*.rs`, one file each, as the CNC `Rules`. Five rows, one `match`.
- B. A writer per dialect (copy `grbl.rs` three times). Rejected: 3 × 400 lines that drift, and S4-C1's guard could not hold.
- C. Template strings per command (RayForge's idea taken literally: `"M3 S{s}"`). Rejected: a runtime template engine for five
  rows, and the per-dialect behaviour (when to toggle, how `S` is spelled) is logic, not text.

## Decision

1. **The table.** `machine_formats_core::laser::Dialect` gains `Smoothie`, `FluidNc`, `Marlin` (keys `laser-smoothie`,
   `laser-fluidnc`, `laser-marlin`; `ALL` in the pick's order GRBL, grblHAL, Smoothieware, FluidNC, Marlin). `Dialect::row()`
   is `pub(crate)` and gives `LaserRules`; a new column is added only when a row needs it. The columns:

   | Column | GRBL | grblHAL | FluidNC | Smoothieware | Marlin |
   |---|---|---|---|---|---|
   | `name` (refusal words) | GRBL | grblHAL | FluidNC | Smoothieware | Marlin |
   | `home` | `$H` | `$H` | `$H` | none (refused, item 4) | `G28` |
   | `units` (writes `G21`) | yes | yes | yes | yes | no |
   | `plane` (writes `G17`) | yes | yes | yes | yes | no |
   | `power: PowerWords` | `Spindle` | `Spindle` | `Spindle` | `Motion` | `Inline` |
   | `modes` (constant, dynamic) | both | both | both | dynamic only | both |
   | `scale: Scale` | `Controller` | `Controller` | `Controller` | `Fraction` | `Fixed(255)` |
   | `air` (`M8`/`M9`) | yes | yes | yes | no | yes |
   | `pin_outputs` (`M62` to `M68`) | no | yes | no | no | no |
   | `analog_air: AnalogAir` (the air pump's `M67 E Q`) | `Drop` | `Write` | `Refuse` | `Refuse` | `Refuse` |
   | `hooks` (markers, hook outputs) | yes | yes | yes | no | no |

   - `PowerWords::Spindle` is today's bytes: start `M5` then `M3 S0` or `M4 S0`; under `M3`, `M5` before a travel and
     `M3 S<s>` before a burn; end `M5`.
   - `PowerWords::Inline` (Marlin): start `M5` then `M3 I S0` (constant) or `M4 I S0` (dynamic); no `M5`/`M3` around travels
     (G0 is unpowered); every burn's `S` rides the `G1` when it changes; end `M5 I`. Under constant power an unburned raster
     stretch is a `G0`, as under GRBL's `M3`.
   - `PowerWords::Motion` (Smoothie): no start, toggle or end word; `G1` fires at its `S`, `G0` is dark, an unburned stretch
     is `G1 ... S0` as under GRBL's `M4`.
   - `Scale::Controller` writes `round(tenths × s_max / 1000)` as an integer with `s_max` from the caller (`$30` at send,
     Max power at export; S1b-C21 stands). `Scale::Fixed(255)` writes the same integer with 255 and ignores the caller's
     maximum. `Scale::Fraction` writes `tenths / 1000` with three decimals (`S0.500`; exact, a tenth of a percent is a per
     mille) and ignores it too. `{s_max}` fills to the caller's maximum, `255`, or `1`.
   - Comments stay `; ` on all five (Smoothie and Marlin document `;`).
   - `Writer.s` stays a `u32` of the row's integer (per mille for `Fraction`), so the sweep grouping is unchanged.
2. **No dialect word outside the table.** `laser/writer.rs` holds no `M`, `$` or `G` word literal except `G0`, `G1`, `G90`,
   `G91` and the `X`, `Y`, `Z`, `F`, `S` letters. A guard test in `machine-formats-core/tests/laser_dialect_guard.rs`
   lists the words found outside `laser/dialects/` (S4-C1). `air_of`'s `dialect == GrblHal` becomes `analog_air`: `Write` writes `M67`, `Drop` is `laser-grbl`'s accepted behaviour
   of 2026-12-25 (no `M67`, bytes unchanged, S4-C1), `Refuse` is item 3. The writer's `write_grbl` and `write_grbl_marked`
   have no caller outside the crate and become the private `writer::write_marked`; `laser::write` stays the one public
   entry. `s_value` (the `Controller` integer rule) and `coordinate` keep their names and bytes.
3. **Refuse by name, never drop.** The translation (`canonical/translate.rs::laser`, `outputs.rs::resolve`) refuses
   (`NotCanonical`, the instruction's line) before any byte is written:
   - air assist on a row without `air`: "Line n: Smoothieware has no air assist word yet";
   - an analog air pump on an `analog_air: Refuse` row: "Line n: FluidNC has no analog air output yet";
   - on a row with neither `pin_outputs` nor `hooks` (Smoothieware, Marlin), every output, marker and hook output: "Line n:
     Smoothieware takes no outputs yet", "Line n: Marlin takes no outputs yet" (the Smoothie intake's words, S3j-C6, so Export
     and Send agree); on FluidNC a pin output gets S2-C4's words ("... laser-fluidnc writes no M64") and a marker or hook
     output is written as on `laser-grbl`;
   - constant power on a row without it: "Line n: Smoothieware has no constant power mode" (the line of the mode word);
   - a homing job on a row without `home`: "Line n: Smoothieware cannot home from a job yet" (the E8 line).
   The app's Export and Send share one predicate set, the `LaserRules` methods (`can_air`, `can_constant`, `can_home`,
   `takes_outputs`, `refuses_analog_air`), called by the translation (`gcode/canonical/row_refusal.rs`, the line's words)
   and by the app's lacks (`laser/lacks.rs` and `curvyo-laser-core/src/job_write_lacks.rs`, the pick's words). The two
   word sets differ on purpose: the connector names the line and the word it refused, the app names what the machine lacks.
   The core writer drops nothing silently only because its callers refuse first (`job_refusals`; Export and Send call it
   before any byte).
4. **Smoothie does not home from a job.** `G28` homes or parks by the board's `grbl_mode`, and the job cannot know which; a
   wrong guess moves the head to a park position with the beam's job following. Refused (S4-C4's default).
5. **The `S` maximum is the row's.** `intake.rs::s_max_of(mode, dialect, reported)` asks `$30` only for `Scale::Controller`;
   a `Fraction` or `Fixed` row translates with no report. The app's `NO_S_MAX` grey follows the same rule. No guessed or
   clamped maximum anywhere.
6. **Links.** FluidNC is the GRBL family: `dialect_keys(Grbl)` lists `laser-fluidnc` (grblHAL's does not: no FluidNC banner
   says `GrblHAL`). Smoothie: `FamilyRow.laser` true, `dialect_keys(Smoothie)` is `["mill-smoothie", "laser-smoothie"]`,
   `default_key(Laser, Smoothie)` is `laser-smoothie`. A new `FamilyRow` column `laser_continue` (Grbl, GrblHal true; others
   false) answers Continue job of a laser job `NotForController` "Not for laser jobs yet". Marlin has no family and no kind.
   A second new column `takes_either_mode` (Smoothie only) lets a Smoothieware connector take a dialect-text job of either
   mode (a mill or a laser): `arrival.rs` gives no `ModeMismatch` for it and `canonize`'s controller check accepts either.
7. **The app.** `OutputFormat` gains `Smoothie`, `FluidNc`, `Marlin`, stored `smoothie`, `fluidnc`, `marlin`.
   - Laser profile record format 17 (`RECORD_FORMAT_DIALECTS`); a record of format 16 or older with one of them is damaged,
     as `grblhal` below 11.
   - Project feature `laser.gcode_dialects` v1, **Readonly**: an older build reads the copy's `output_format` as damaged and
     would write another format on an edit. `used`: a laser copy's `output_format` is one of the three. Golden
     `curvyo-document-core/tests/fixtures/laser_gcode_dialects_v1.curvyo` and its older-reading test. `laser.grblhal` is
     unchanged.
   - `write_frame`: FluidNC writes GRBL's frame; Smoothie and Marlin none (Frame is greyed on Smoothie, Marlin has no link).
     `extension` and `file_type` are `.gcode` for all three. `hardware_tested` false, `has_analog_output` false.
   - `machine_db_profile::output_format_of` and connector-core `default_key(Laser, ...)`: `smoothieware`, `fluidnc`, `marlin`
     map to the three; every other key stays `None`.
   - `send.rs`'s `grbl_family` prefix test becomes the key list of the GRBL family (`laser-fluidnc` is GRBL-family);
     `spindle_only_cause` keeps LinuxCNC and Duet only.

## Consequences

- An older app reads a config whose laser section names a new key as unreadable (S1b-C23, "This machine needs a newer
  Curvyo" on Export); an older connector answers `InvalidConfig` at `Set` with "is not a laser-* dialect this version knows".
- A board configured otherwise than the row assumes (Smoothie `maximum_s_value` 100 or 255, Marlin `CUTTER_POWER_UNIT`
  `PERCENT` or `RPM`, Marlin without `AIR_ASSIST`) burns at another power or runs without air: a debt entry, never a silent
  rescale. Marlin's `G0` may run at the last `F` (G0 = G1 unless built otherwise): slower travels, not wrong burns.
- `laser-fluidnc` writes `laser-grbl`'s bytes; it exists so the pick names the firmware and so FluidNC's own rows (its
  `M62` to `M68`, a later slice) attach to one key.
- Not touched: the CNC rows and goldens, the sync server, canonical versions `[1, 2]`, the dependencies.
