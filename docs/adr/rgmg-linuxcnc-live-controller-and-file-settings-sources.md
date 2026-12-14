# ADR rgmg: LinuxCNC as a live controller kind, and settings that live in a file

**Status:** Proposed 2026-12-14 (architect). **needs-customer** in the spec (a new controller kind
with a remote-control surface). The lead's brief of 2026-12-14 records every customer decision as
made (Frage 8dpk: GRBL family, then LinuxCNC, then Smoothie and Duet), so no question is asked; the
lead confirms the flag at the demo of slice 10a. Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 10a (S10a-C1 to S10a-C12); 10b and 10c are in
[ADR xc9v](xc9v-smoothie-and-duet-settings-sources.md). Builds on
[0035](0035-machine-connector-protocol.md),
[g7d3](g7d3-machine-type-extension-points-are-descriptor-tables.md) (one arm per controller
kind), [fv64](fv64-machine-settings-read-and-write-through-the-connector.md) (Read and Write) and
[xw54](xw54-connector-value-locks-set-anywhere-lifted-at-the-host.md) (locks).

## Context

What exists: the `Controller` trait in `curvyo-connector-io` (`controller.rs`) already has four
implementations (fake, GRBL, HPGL, GP-GL) chosen by `controllers::controller_for` from a
`ControllerConfig` arm (g7d3). Settings reach GRBL as `ControllerCommand::ReadSettings` and
`WriteSettings` through that trait (`hub/settings_read.rs`, `hub/settings_write.rs`); HPGL and
GP-GL answer `NotAvailable`. The settings model in `curvyo-connector-core` is `$`-shaped:
`SettingKey` is a string, but `is_point()` is "not a `$` number" and `FromStr` accepts only `$n`,
a point name or `active-system`; `WriteValue` is a decimal number only; the catalogue is keyed by
`$` number; Load and Save are `$n=v` text.

LinuxCNC (verified from the simulator's config and guide, `firmware-configs/linuxcnc/` and
`docs/guides/linuxcnc.md` of `curvyo/machine-simulations`, LinuxCNC 2.9.9; everything else **to
verify against the LinuxCNC documentation**): it is driven over `linuxcncrsh`, a text protocol on
TCP (`hello EMC <name> 1.0`, `set enable EMCTOO`, `set estop off`, `set machine on`, `set mode
mdi`, `get ...`, `set abort`); upstream binds every interface, the simulator patches it to
loopback. Its settings are an INI file (`[TRAJ]`, `[AXIS_X]`, `[JOINT_0]` with `SCALE`,
`MAX_VELOCITY` in units per **second**, `MAX_ACCELERATION`, limits) read only at start.

CLAUDE.md §5 and §6: no trait without a second implementation, no universal machine abstraction
before the second family. LinuxCNC is the **second settings source** after GRBL's `$` table.

Options for the settings seam:
- **A. A closed enum `SettingsSource { Grbl, LinuxcncIni }` in core plus a key-kind enum; the
  hub routes a file source to an `-io` file store** (chosen). Two real variants today, a third
  and fourth (Smoothie, Duet, xc9v) are arms, not new abstractions; serde-friendly for the
  messages and the wasm session.
- **B. A `SettingsSource` trait** with `GrblTable` and `IniFile` implementations. Allowed by §5
  (two implementations), rejected: every call site is a `match` on what the connector config
  already names, the variants differ in flow (lines vs a file edit with a diff), and a trait
  object cannot cross the protocol or the wasm boundary.
- **C. LinuxCNC settings through `linuxcncrsh` only** (`get ini`, if it exists). Rejected for
  writing: the INI is a file, nothing in `linuxcncrsh` writes it; kept as an unverified way to
  show values when the connector is not on the host (decision 6).

## Decision

1. **Controller kind.** `ControllerConfig::LinuxcncRsh { host, port, ini: Option<PathBuf> }`
   (`kind = "linuxcnc-rsh"` in `connector.toml`, `needed_format()` 8) and one arm in
   `controller_for`; a new folder `curvyo-connector-io/src/linuxcnc/` implementing the existing
   `Controller` trait (no new trait): `rsh.rs` (the line protocol: hello, enable, the `get`s it
   polls, `set abort`), `status.rs` (replies to the shared `Status` fields). The export dialect
   `linuxcnc` of `t049` stays as it is; the live kind is a separate value (S10a-C1).
2. **What 10a sends.** Only the hello and enable lines, status `get`s and `set abort` for Stop
   (owner and member, S10a-C9). Every motion command (`Jog`, `JogBy`, `MovePath`, `Home`,
   `Frame`, `SetPoint`, `SubmitJob` + `Start`, `ProbeZ`, `Probe`, `FireTest`) is answered
   `Error { NotForController }` with "Not for LinuxCNC yet" and no byte (new additive error code).
   `set machine on` and `set estop off` are **not** sent by Curvyo in 10a.
3. **The settings seam, exactly.** In `curvyo-connector-core`:
   ```rust
   pub enum SettingsSource { Grbl, LinuxcncIni }          // settings_source.rs; xc9v adds two arms
   pub enum KeyKind { Dollar(u16), Point(PointKey), ActiveSystem, Ini { section: String, name: String } }
   impl SettingKey { pub fn kind(&self) -> KeyKind; pub fn of_ini(section: &str, name: &str) -> Self; }
   ```
   `SettingKey` keeps its string form. **Every file-source key carries its source as a prefix**,
   so `kind()` never needs the source to classify a key: `ini:AXIS_X.MAX_VELOCITY` (section,
   dot, name; upper case, digits, `_`), later `smoothie:<key>` and `duet:M92.X` (xc9v).
   **`is_point()` becomes `matches!(kind, Point(_) | ActiveSystem)`**, so `lock --all` and the
   point rules never take an INI key for a point. A lock key of kind `Ini` raises
   `needed_format()` to 8 like the kind itself. In a hand-written `[locks]` table such a key is
   quoted (`"ini:AXIS_X.MAX_VELOCITY" = {}`), as `"$110"` already is; the docs say so. The two
   implementations of the seam: `Grbl` (today's `$` path, unchanged bytes) and `LinuxcncIni`
   (decisions 4 and 5). `SettingsRead` gains `source: SettingsSource` (default `Grbl`, left out
   when Grbl) and `file: Option<SettingsFile { path, text, hash }>` (at most 256 KiB);
   `WriteSettings` gains `file_base: Option<FileHash>`. All additive.
4. **The INI model is pure** (`curvyo-connector-core/src/ini/`): `parse(text) -> IniDoc`
   keeping every byte (comments, blank lines, spacing, order, `#INCLUDE` lines as opaque lines);
   `IniDoc::rows() -> SettingsTable`; `apply(text, rows) -> Result<String, IniError>` that
   changes **only** the value text of each written key (S10a-C3); `unified_diff(old, new, path)
   -> String`. The catalogue gains a LinuxCNC table (`settings_catalogue_ini.rs`: names, groups
   of slice 1, units **as the file holds them**, mm/s, with "Takes effect after LinuxCNC
   restarts"); only mapped numeric keys are writable (`WriteValue` stays decimal-only), unknown
   keys are read-only rows (S10a-C2).
5. **Diff, Confirm, backup, atomic write.** The app computes the diff with the same pure `apply`
   on `SettingsRead.file` and shows it; Confirm sends `WriteSettings { rows, file_base: hash }`.
   The connector (`curvyo-connector-io/src/settings_file.rs`, shared by every file source):
   re-reads the file and refuses with `Changed` and the new text when the hash differs (the file
   counterpart of fv64's `base`); refuses while the machine is on or a program runs (state names
   from `linuxcncrsh`, **to verify**); applies `apply`; writes the backup
   `<state>/backups/<machine>/<name>.ini.<UTC time from the injected clock>.bak`, reads it back
   and compares size and SHA-256 (no backup, no write); writes `<name>.ini.curvyo-tmp` in the
   INI's own directory, `fsync`, `rename` over the INI; one `admin.log` line per key with file,
   key, old, new and the backup path. Owner only, locks per INI key, never automatic (S10a-C4
   to C6). Curvyo never restarts LinuxCNC.
6. **Where the connector runs.** The settings path needs the connector **on the LinuxCNC host**
   (the "Curvyo adapter" of S10a-C7 is the ordinary connector) with `ini` set. Without `ini` the
   Settings tab is read-only with the cause "Settings need the Curvyo adapter on the LinuxCNC
   host" and shows no rows (a `get ini` read is a later addition if `linuxcncrsh` has it).
   `host` defaults to `127.0.0.1`; a non-loopback host is allowed (permit over refuse) and the
   docs say `linuxcncrsh`'s password travels in clear text.
7. **Facts.** `status.rs` maps `linuxcncrsh` answers into the fact table of the spec ("What
   Curvyo can know"): one entry per fact, `Reported(field)` or `NotReported`, never empty
   (S10a-C8). The table is a `const` in core (`facts.rs`, one column per controller kind); the
   guide's rows stay You where a fact is not reported.
8. **`curvyoctl settings`** works unchanged in shape (S10a-C10): `get` prints the INI rows as
   `ini:SECTION.NAME=value`, `export` writes the INI text itself, `diff` prints the unified diff,
   `set` prints the diff and sends only with `--yes`.
9. **What stays GRBL-only** (each refuses on LinuxCNC with `NotForController`): jog and
   `JogBy`, `MovePath` and Go to, points (`ReadPoints`, `SetPoint`, `$#`, `$G`), Zero XY and Z,
   the job stream and Play, the tool hold and the change guide's Automatic rows, add-on markers,
   the setup assistant's `$` mapping, the test run, axis calibration (ADR p4a3), power tests,
   probing (ADR 658s), `$$`-text Load and Save.

## Consequences

- No new crate, no new dependency: the line protocol and the file store use `std`; SHA-256 is
  `sha2`, already a dependency of `curvyo-connector-io` (the hash travels as hex text, so core
  needs no hash crate).
- Config format 8 (`linuxcnc-rsh` kind or an INI lock key). `format_version` unchanged.
- Tests: core goldens for parse, round trip, `apply` and the diff on
  `tests/fixtures/linuxcnc_sample.ini`; `-io` against a recording `linuxcncrsh` double and a temp
  directory with an injected clock; S10a-C11 on the simulator (ADR g98j, partly runnable today).
- Risks: `linuxcncrsh` command names and states beyond those in the simulator's guide are
  unverified; `[JOINT_n]` and `[AXIS_x]` both hold velocities and the catalogue must say which
  one LinuxCNC enforces; an INI with `#INCLUDE` may hold a key in another file (shown read-only
  with the file named).
