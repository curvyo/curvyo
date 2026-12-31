# ADR nht4: The machine's tool table held by the connector: type, file, messages, app copy

**Status:** Proposed (architect, 2026-12-27), **needs-customer** because it is persistence. The customer answered the
home and the mechanism with Frage wzq1 A: a second record at the connector beside the machine config, with the same
store and messages. Frage d8pk (the one-line meaning) is open with default A built, and Frage fr9x (whose cutting values a
job uses) is open with default A built. Every other part is **(Proposal)**. These stay as they are:
- the project's `format_version` and the dqvc features;
- the machine config format (2);
- `machine-formats-core`, which stays at v0.1.0 and needs no change;
- `connector.toml`.

Spec [`cac8`](../../specs/cac8-machine-follows-the-controller/specification.md) slice 4 (criteria 21 to 28, 35 to 41);
feature notes MS7 and MS18 to MS24 in its `adrs.md`. This ADR amends:
- [x7wr](x7wr-machine-config-held-by-the-connector.md): the store serves two records, and Reset keeps both;
- [e7py](e7py-open-connector-protocol.md): three messages, as minors;
- [0038](0038-machine-profile-records.md): the CNC record format goes to 21 for a record-only field.

## Context

The code was read on `story/cac8-tool-table` at `14101bba3`, together with the crate checkout `machine-formats` 94bd52f
(v0.1.0).
- **The connector's config record.** `machine-config.json` is handled by:
  - free functions in `curvyo-connector-io/src/machine_config_store.rs`, with constants for the two file names;
  - `curvyo-connector-core/src/machine_config.rs` for `read`, `file_text`, `load` and `Held { value, base, newer,
    unreadable }`;
  - `hub/machine_config.rs` and `session/machine_config.rs` for the subscribers and the push.
- **Pockets.** v0.1.0 has `Pocket { tool: u32, at_mm, pick_z_mm }` in `src/gcode/config/changer.rs`.
  - A pocket always holds a T number; there is no empty pocket.
  - The plan (`canonical/plan.rs` `pocket_of`) takes the first pocket whose `tool` equals the run's number.
  - `connector-core`'s `machine_config::check` refuses only pockets within 1 mm of each other. Two pockets with one
    number are refused only in the app (`cnc-core/changer_setup.rs`).
- **Job numbers.** `curvyo-cnc-core/src/tool_runs.rs` `tool_runs` numbers in order of first run. Its result
  `ToolRun.number` reaches the file, the canonical job, the change plan, the panel and the Toolpath view.
- **Tool ids.** A page's tool copies keep the library tool's id, and built-ins have fixed ids (`builtin-*`). So an
  operation's tool id is the library link.
- **Crate edges.** `cnc-core` and `laser-core` depend on `connector-core`, never the reverse. A test keeps them on
  `connector-core::machine_db` only (`cnc-core/tests/machine_db_cac8.rs`, which reads `src/`).
- **Ranges.** `FeedMmMin` (1 to 50,000) is `machine_formats_core::units`; the spindle speed is the table's own `TableRpm` (1 to 100,000). The library tool
  needs at least 1 rpm. `StepDown` (0.1 to 25) and the 40-character name are `cnc-core`'s.

## Options for the home of the type

- **A. `curvyo-connector-core`, module `tool_table` (chosen).** The table is Curvyo data: it links to a library tool
  and holds cutting values. It sits beside the config messages, it builds for wasm32, and the app, `-io` and
  `curvyoctl` all reach it.
- **B. `machine-formats-core`.** Lost: a writer crate would gain data that no writer reads, and every rule change would
  cost a tag and a bump (ADR g155).
- **C. `cnc-core`.** Lost: the connector and `curvyoctl` do not depend on it. The record is family-neutral, and the
  dependency would run the wrong way.

## Decision

1. **Type.** It lives in `curvyo-connector-core/src/tool_table/`.
   - `mod.rs` holds `ToolTable { format: u32, tools: Vec<TableTool> }` and `TableTool { number, name, tool_id:
     Option<String>, length_mm, feed_mm_min, plunge_mm_min, spindle_rpm, step_down_mm }`, where every value after
     `tool_id` is an `Option`. It uses serde `deny_unknown_fields`, and an absent `Option` is not written.
   - Units are newtypes:
     - `ToolNumber`: 1 to 99;
     - `ToolLength`: 0 to 500 mm;
     - `FeedMmMin` from `machine_formats_core::units` and the table's own `TableRpm` (at least 1);
     - `StepDownMm`: 0.1 to 25.
   - `read(&Value)` checks the format first, then every field, then criterion 35's rules. It refuses with a
     `TableRefusal(String)` that names a dotted path (`tools[1].number: 5 is used by tools[0]`). The path helper of
     `machine_config` becomes `pub(crate)` and is shared, not copied.
   - `file_text` is `to_string_pretty` plus `\n`, read back and written once more, as for the config.
   - `load(bytes) -> Result<HeldTable { value, base, newer: Option<u32> }, TableRefusal>`.
   - `changes(old, new) -> Vec<String>` gives the `admin.log` words (`T5 added`, `T5 length_mm`, `T3 removed`).
   - `numbers(&ToolTable) -> (Vec<(String, u32)>, Vec<u32>)` gives the linked rows' pairs and every row's number,
     blank rows included.
   - `pockets.rs` holds criterion 25's rules on a `MachineConfig` (decision 6).
   - `FORMAT_NEWEST = 1`. A file of format 1 that does not read is damaged. There is no "unreadable but held" case as
     the config has, because every addition to the table raises `format`.
2. **File.** `tool-table.json` in the state directory holds `{"format":1,"tools":[...]}`.
   - `base` is the SHA-256 of the file's bytes, separate from the config's `base`.
   - The file is written atomically before the answer.
   - A file of a newer format is held as it is, sent as it is, and never rewritten. A `SetToolTable` is then refused
     `InvalidConfig` "The stored tool table is of format N, written by a newer version".
   - An unreadable file becomes `tool-table.json.damaged`, and the connector holds no table.
   - **Reset keeps it**, as it keeps `machine-config.json`. The keep list is in `state_dir.rs`.
   - The store is the existing free functions, given the file names as a parameter. It reads the bytes, the hub calls
     `machine_config::load` or `tool_table::load`, and on an error the store sets the file aside under the record's
     `.damaged` name. There is no trait (§5). As built, `record_store.rs` has a `Record` struct (the file names of one record), `Loaded<T>` and a load that takes the parse closure; it serves two concrete types (`Held`, `HeldTable`), so no §5 rule is broken.
3. **Messages (e7py minors).**
   - `GetToolTable` is for any paired client. Its answer is `ToolTable`, and the connection is subscribed to every
     later change.
   - `SetToolTable { table: Value, base: Option<String> }` is for an owner only. A member gets `OwnerRequired` from
     the access table.
   - `ToolTable { table: Option<Value>, base: Option<String> }`. Both fields are `null` while the connector holds none.
   - The table is raw JSON on the wire, so every refusal names its field, as `SetMachineConfig` does (x7wr note
     2026-12-25).
   - A `Set` is judged in this order:
     1. owner;
     2. content (format, then fields and rules);
     3. a stored newer file;
     4. `base`: a stale one gives `Error { ConfigChanged }` followed by the current `ToolTable`;
     5. write;
     6. answer and push.
   - `ConfigChanged` and `InvalidConfig` are reused, because the app tells the two records apart by the request it
     sent.
   - The caller gets the answer and no second push.
   - A store failure is `WrongState` with a notice, as for the config.
   - `admin.log` gains:
     - `AdminEvent::ToolTableSet { base, changes }`: one line per `Set`, naming the client and every change;
     - `ToolTableDropped { detail }`.
   - There is no `Welcome.formats` entry for tables, because only one format exists. The app writes format 1.
4. **Older and newer peers.**
   - An older connector answers `UnknownType`. The app sends `GetToolTable` after `GetMachineConfig`, so
     `watch.rs`'s in-order matching gets `ToolTableUnsupported`.
   - An older app never asks, gets no push, and numbers its jobs per job, as before.
   - An app that receives a table of a format above 1 shows it read-only. It refuses Export and Send of that
     machine's CNC jobs with "Update Curvyo to read the machine's tool table" (the UX words win). The numbers are never guessed (the rule
     of x7wr S1b-C23 and Frage r4q1).
5. **App copy and numbers.**
   - **Copy.** The CNC profile record gains `tool_table`, record-only. It holds the connector's table JSON as received,
     with no `base`.
     - The record format goes 20 → 21, and 21 is written only when the field is present.
     - The copy is never copied to a page, so no project feature is added.
     - `cnc-core` keeps it as an opaque JSON object, and `editor-wasm` reads it with `connector-core::tool_table::read`.
       That keeps MS14's guard as it is.
     - A connector's `null` removes the copy. `UnknownType` leaves it as stored.
     - Equal content writes nothing.
   - **Numbers.** `cnc-core` `tool_runs.rs` gains
     `renumber(runs: &mut [ToolRun], linked: &[(&str, u32)], taken: &[u32])`:
     - a tool whose id is in `linked` takes that number;
     - every other tool takes the next number in order of first run that is in no row, so not in `taken`. A blank row
       matches no tool, but its number is still taken (criteria 26, 27).
     - `editor-wasm` calls it at every CNC job build, from one session helper. Its job caches key on the pairs.
   - **Ranges.** A test in `cnc-core/tests/` asserts that the table's step-down range and name limit are `StepDown`'s
     and `MAX_TOOL_NAME_CHARS`. That test reads `tests/`, which the guard does not read.
6. **Pockets (criterion 25), with no change to `machine-formats`.**
   - A row's pocket is the first pocket whose `tool` is the row's number, the one the plan takes. It is shown as its
     index `i`, as in `spindle.changer.pockets.<i>`.
   - Picking pocket `p` for row T_a swaps numbers. `pockets[p].tool = a`, and if T_a had a pocket `q`, then `q` takes
     `p`'s old number. When T_a had no pocket, pocket `p` takes `a` and its old number is replaced; the tab allows that only
     when no row holds that number, and refuses a pocket another row's number sits in ("Pocket 2 holds T2 Two"). No
     number a row holds is doubled or lost, and positions and pick heights stay. It is one `SetMachineConfig`
     with the config's own `base`, through the config link's send path. This agrees with the UX recommendation
     (`ux-notes.md` open point 18 (a)).
   - Which pockets the pick offers is the spec's and the UX notes' call (UX 11.5 lists another row's pocket as
     unavailable). The swap rule holds either way.
   - The table file is not touched.
   - There is no "—" pick, because v0.1.0 has no empty pocket.
7. **`curvyoctl tools print | apply <file>`** goes in `curvyo-connector-ctl/src/tools.rs`.
   - `print` prints the table JSON, or nothing when the connector holds none.
   - `apply` reads the table first and sets it with that `base`. A refusal's text goes to stderr.

## Consequences

- **Connecting writes the copy.** On connect, `tool_table_set_copy` writes the CNC record (format 21) and bumps its
  `modified` without a user action when the connector's table differs from the copy. On a synced data folder this has
  two effects: (a) an older Curvyo skips that machine as newer (format 21); (b) the whole-record newer-wins merge
  (`library-core/src/record_merge.rs`) can make another device's real edit of the same machine the conflict loser.
  The PR names both with format 21.
- One more file at the connector that a Reset keeps. If the customer wants it cleared, an owner applies an empty table.
- An app older than slice 4 numbers jobs per job while the pockets hold the table's numbers. Its manual-change comment
  then names the wrong T. This is accepted: that app does not show the table either, and the canonical change plan
  still checks every run against the changer.
- Swapping pockets from the table edits the machine config. Each such edit is one `SetMachineConfig` in `admin.log`.
- The cutting-value ranges are copied into `connector-core` and guarded by a test (`docs/technical-debt.md`).

## Note 2026-12-30: several machines (ADR r7rs, accepted 2026-12-31)

ADR [r7rs](r7rs-several-machines-on-one-connector.md): the tool table is one per machine, in `machines/<id>/tool-table.json`. Reset keeps it with the machine's name.
Remove sets it aside in `removed/<id>/`, where nothing reads it (Frage f4j7 B).
