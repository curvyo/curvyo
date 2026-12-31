# ADR fv64: Machine settings read and write through the connector

**Status:** Proposed 2026-12-13 (architect). It rests on the customer's answers of 2026-12-13:
Frage yyy0 A (amended: only an owner writes, a member's write is refused and nothing waits),
which changes Frage 546 of `specs/0174` ("never written back"); Frage 8dpk (GRBL family first);
Frage 4n3k A (members keep what they have). No `needs-customer` question remains open. The
message shapes, the catalogue and the file shape are the architect's choices **(Proposal)**,
vetoable at the demo. Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 1. Extends [ADR 0035](0035-machine-connector-protocol.md) (protocol 1 messages) and
[ADR 0071](0071-connector-api-ctl-and-maintenance-mode.md) (roles, `curvyoctl`, `admin.log`).

## Context

Today (`specs/0174` J13 to J17) `ReadSettings` sends one fresh `$$` and answers
`SettingsRead { settings: ControllerSettings }`, a **typed subset** (laser mode, `$30`, travel,
rates, accelerations). The full `$<n>=<value>` map exists only inside `curvyo-connector-io`
(`grbl/settings.rs`). Nothing writes a setting. `curvyoctl` has flat verbs; `client.rs` greets
every connector as `curvyo-app`, also from `curvyoctl`. The virtual GRBL (`connector-core`
`virtual_grbl/settings.rs`) already answers `$$` and `$n=v`.

Options weighed:
- **A. Additive messages in protocol 1** (chosen): the raw table rides on `SettingsRead`; a new
  `WriteSettings`/`SettingsWritten` pair. An older connector answers `UnknownType`, an older app
  ignores the new fields.
- **B. A raw line message** (`SendLine "$110=500"`). Rejected: it is the G-code console the epic
  keeps out of scope; locks, the audit and value checks would have to parse free text; one
  injected `\n` or realtime byte reaches the controller.
- **C. Every setting typed in `ControllerSettings`.** Rejected: grblHAL numbers differ by build
  and plugin, unknown numbers must still be listed, and each new number would be a protocol
  change.
- **D. grblHAL `$ES`/`$EG` (setting and group enumeration) now.** Deferred: the text varies by
  build and plugin, the simulators (SIM-S4) do not list it, and the static catalogue covers every
  row the slice names. It can later fill names into the same answer, additively.
- **E. A settings trait per controller family.** Rejected (`CLAUDE.md` §5, §6): one family now;
  LinuxCNC (slice 10a) brings the second implementation and decides then.

## Decision

1. **Types in `curvyo-connector-core`, module `settings_table.rs`** (pure, wasm32):
   - `SettingKey`, a string newtype. GRBL family: `$<n>` with `n` a `u16`; the parser takes
     `110` and `$110`. A string, not a number, so slice 4c can key `G28`, `G54` and the like.
   - `SettingText`, the controller's own text of a value as read. It is any printable text of up
     to 255 bytes, so a grblHAL string setting (a hostname) is kept and shown.
   - `WriteValue`, the only value a write carries. It is a decimal number
     (`-?[0-9]+(\.[0-9]+)?`) of at most 32 bytes, so no space, line break, `$`, `=` or realtime
     byte can reach the controller. A row whose read text is not a number is display-only.
   - `SettingsTable`, a `BTreeMap<SettingKey, SettingText>` ordered by number.
   - `SETTING_TOLERANCE`, a constant of 0.0005: half of GRBL's last printed digit. `same(a, b)`
     compares two numbers within it and other text exactly, so `0.010` and `0.01` are one value.
2. **Messages** (additive, protocol 1; the payload types live in their own modules and
   `message.rs` keeps only the variants):
   - `SettingsRead` gains `table: SettingsTable`. The field defaults to empty and is left out when
     empty. `settings` becomes `ControllerSettings::from_table(&table)`, moved from
     `connector-io` `grbl/settings.rs` into core: one parse, so the profile's fill rule
     (criterion 6) and the table are one value. Slice 2 adds `locks` ([ADR xw54](xw54-connector-value-locks-set-anywhere-lifted-at-the-host.md)).
     `Welcome`/`ControllerInfo` do not get the table.
   - `WriteSettings { rows: Vec<SettingWrite> }` with
     `SettingWrite { key, value: WriteValue, base: Option<SettingText> }`. `base` is the value
     the sender read. The connector skips the row when the controller's value has changed since
     that read **(Proposal)**. `curvyoctl settings set` sends no `base`.
   - `SettingsWritten { results: Vec<SettingResult>, table: SettingsTable }`. Each
     `SettingResult { key, outcome }` has one outcome: `Written`, `Unchanged` (already equal, not
     sent), `Refused { text }` (the controller's words, e.g. `error:3`), `Locked` (slice 2),
     `Changed` (the `base` no longer holds) or `NotSent` (after a refusal). `table` is the read
     taken after the writes.
3. **The connector's sequence for one `WriteSettings`.**
   1. Access and state checks.
   2. A fresh `$$`.
   3. For each row in order: `Locked`, `Unchanged` or `Changed` without sending anything;
      otherwise send `$<n>=<v>` and wait for `ok` or `error:<n>` (5 s per line, as the read).
   4. Stop at the first refusal; the rows after it are `NotSent` (criterion 2).
   5. A final `$$`, then the answer.

   Each written row is one `admin.log` line `setting-written` with the client, the key, the old
   value (from the connector's fresh read, never the app's word) and the new value. The rows that
   got `ok` update the connector's cached settings, which the job checks (`LaserModeOff`, S max)
   read.
4. **States.**
   - The job machine gets `settings_write_refusal()` beside `settings_read_refusal()`, with the
     same wording. Writes are taken in `Idle`, `Ready` and `Done` (spec slice 1 and criterion 3)
     and refused in every other state, `Alarm` and `Receiving` included.
   - The GRBL controller also refuses unless it reports `Idle` with nothing of its own in flight,
     as `read_settings` does.
   - A write never waits: not for an owner, and not under `--require-local-start`. Stop does not
     cancel it.
5. **Access** (`access.rs`): a new kind `Setting` for `WriteSettings`. In configured mode an
   owner may send it and a member gets `OwnerRequired`. In foreground mode, which has no owners,
   any paired client may send it, as `Motion` (the virtual-GRBL rigs run there). Maintenance mode
   refuses it. The access test gains these rows.
6. **Request checks:** at most 200 rows (Proposal), unique keys, and the `SettingKey` and
   `WriteValue` grammar of item 1. A violation is `Error { Malformed }` and nothing is written.
7. **Catalogue: `settings_catalogue.rs`**, const data with no I/O. For each GRBL 1.1 number that
   grblHAL shares it holds:
   - a name in words ("X max rate");
   - a group: Speeds, Accelerations, Travel, Axes (steps per mm), Spindle and laser, Homing,
     Motors, Directions and limits, Reports;
   - a unit tag;
   - an editor kind: a number with a range, a switch, or an axis mask.

   Typed values (`settings_units.rs`) reuse `Feed`, `Acceleration` and `Millimetres` and add
   `StepsPerMm`, `Rpm`, `Milliseconds`, `Microseconds` and `AxisMask`. A number that is not in
   the catalogue goes to the group Other, with its raw value. A value that is not a number (some
   grblHAL network settings) is shown and never written.
8. **File: `settings_text.rs`.**
   - `write_text(table, comment)` writes `$n=v` lines sorted by number, after an optional leading
     `; comment` line.
   - `read_text(text)` takes the `$n=v` lines. It ignores blank lines, `;` and `(...)` comments,
     `ok`, `[...]` and `<...>` lines (a pasted console `$$`). It returns every other line number as
     skipped (permit over refuse; the status line names them).
   - `diff(base, other)` lists `{ key, from, to }` using `same`.
   - Golden: `tests/fixtures/machine_settings_grbl.txt` at the workspace root, as spec criterion
     5 names it: the customer's Ortur `$$`.
9. **`curvyo-connector-io`:** `grbl/settings_write.rs` mirrors `grbl/settings_read.rs` (one
   request in flight), and `hub/settings_write.rs` mirrors `hub/settings_read.rs`. HPGL, GP-GL and
   the fake controller answer `NotAvailable`, as for a read.
10. **`curvyoctl settings`** is one verb with sub-verbs, in `curvyo-connector-ctl/src/settings.rs`:
    - `get [<key>...]` prints the `$$` shape.
    - `set <key>=<value>...` sends `WriteSettings`.
    - `export -f <file>` and `import -f <file>`. `import` reads the file and sends the rows that
      differ, each with `base` set from a fresh read.
    - `diff -f <file>` compares the controller with a file.
    - The exit code is 0 only when every row is `Written` or `Unchanged`.
    - The top-level `unlock` stays GRBL's alarm unlock (`$X`); lifting a lock is
      `settings unlock` (ADR xw54).
    - `--machine` is added when `specs/0177` is built, as an additive message field (`CLAUDE.md`
      §5: no speculative option).
11. **The desktop app:** `curvyo-app/src/connector_settings.rs` gains `connector_write_settings`
    beside `connector_read_settings`, over the same one-shot paired connection. Against a connector
    without `table` the pane shows the typed subset and says the connector is older.
12. **Clients name themselves.** `client::connect` takes the client kind and greets with
    `software: "curvyoctl"` from `curvyoctl` and `"curvyo-app"` from the app. ADR xw54 uses it.

## Consequences

- Changes accepted behaviour of `specs/0174` (Frage 546), by the customer's Frage yyy0.
- A write costs two `$$` reads and one line per changed row, which is milliseconds on the virtual
  GRBL and well inside criterion 1's 2 s.
- The static catalogue needs care per firmware. A number it does not know stays visible and
  editable as a number, so nothing is hidden.
- **Risk (`$10`, `$13`):** the connector's status parser depends on the report mask and on inch
  reports. The implementer checks that the io parser copes with every `$10` and `$13` against the
  virtual GRBL (SIM-S5). If it does not, the catalogue marks the two rows read-only in Curvyo
  (Proposal fallback) and the slice says so.
- **Risk (Ready):** a write of `$30` or `$32` in `Ready` must reach the job checks. The
  implementer verifies that `Start` checks the cached settings again, or refuses writes in `Ready`.
- No undo on the controller beyond Load of a saved file. Save before Write is the maker's choice.
  No success notice either way.
- No new crate and no new dependency. The project file does not change.

## Note 2026-12-30: several machines (ADR r7rs, accepted 2026-12-31)

ADR [r7rs](r7rs-several-machines-on-one-connector.md) replaces decision 10's last point. The machine is not an additive field of the settings messages but the envelope
of protocol 2, for every message of a machine. `curvyoctl settings --machine` then names the machine; today it is an alias
of `--connector`.
