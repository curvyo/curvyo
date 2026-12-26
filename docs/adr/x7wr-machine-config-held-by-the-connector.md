# ADR x7wr: The machine config held by the connector: type, file, versions, messages, migration

**Status:** Proposed (architect, 2026-12-23), **needs-customer** because it is persistence. The
home is the customer's own choice: the connector owns the machine config (Frage 3drq C,
2026-12-17). The customer answered on 2026-12-23: Reset keeps the stored config (Frage 2xpa B);
the page copies keep their copy and "Update n pages" is offered, so his answer Frage 434 C (ADR
0098 decision 5) stands (Frage vg4t B); a connected machine's copy stays editable offline (Frage
hcqq B); setup edits on the connector are not undoable (Frage 0wpc B); the controller's `$30`
scales a laser's `S` (Frage 7c26 A). Frage 9xh5 C (2026-12-24): only Move and Keep are built, no Use mine
and no `curvyoctl` verbs. Every other part is
**(Proposal)**.
Spec [`bkdk`](../../specs/bkdk-canonical-machine-interface/specification.md) slice 1b ("Machine
config", "Versions"), feature notes C7 and C15 to C17 in its `adrs.md`. This ADR touches:
- [0035](0035-machine-connector-protocol.md) and [e7py](e7py-open-connector-protocol.md): three
  messages and one error code, as minors;
- [rgmg](rgmg-linuxcnc-live-controller-and-file-settings-sources.md) decision 5: the `file_base`
  rule;
- [0039](0039-machine-profile-copy-in-the-project-file.md),
  [0098](0098-one-output-page-for-every-machine-family.md) decision 5 (R1, R4, R5),
  [hg07](hg07-program-lines-in-the-machine-profile.md),
  [5r7c](5r7c-tool-change-description-sequence-and-tool-length.md) and
  [qyhc](qyhc-atc-sequence-and-tool-change-pane.md): their notes come with slice 1b's PR.

## Context

- `connector.toml` follows a set of rules we keep: `CONFIG_FORMAT` is 10, `needed_format` writes
  the lowest format that holds the content, unknown fields are denied, and "written by a newer
  version (this one reads 1 to N)".
- `service.json` in the state directory reads formats 1 and 2.
- `GetConfig` is an owner's message; `GetServiceTasks` belongs to any paired client.
- The profile records hold the program lines, the tool-change description and the changer as the
  dqvc features `laser.program_lines`, `cnc.program_lines`, `cnc.tool_change` and
  `cnc.tool_changer`.

Options for the copy that the app keeps:
- **A. The app keeps the copy in its existing profile record fields (chosen).** The fields of a
  format-1 section are exactly what one profile holds today, so the mapping is lossless both ways,
  and no record, project or `format_version` step is needed.
- B. Keep the config's JSON as a new record field. Lost: it is a new dqvc feature and a second
  copy of the same values in one record.

## Decision

1. **The type.** `machine_formats_core::gcode::MachineConfig`, with serde. One connector drives one
   controller, and a GRBL controller takes spindle and laser jobs, but each profile today is of one
   family with its own dialect pick and its own program lines (`cnc.program_lines`,
   `laser.program_lines`). So the config has one optional section per job mode, and a canonical
   job is translated with the section of its E1 mode. The format-1 fields are:
   - `format`;
   - `spindle`, optional:
     - the dialect key, a `mill-*` key;
     - the header and footer lines of CNC jobs;
     - the tool-change description (3q0n scenarios A to D, with the manual pause's probe fields);
     - the changer: pockets with their tools, drawbar word and dwell;
   - `laser`, optional:
     - the dialect key, a `laser-*` key;
     - the header and footer lines of laser jobs;
     - today's air choice (`none`, `analog M67 E Q`, or the add-on marker).

   The `laser` section has no maximum field (Frage 7c26 A, customer 2026-12-23): the controller's
   `$30` scales a laser's `S` for a moved machine, and the machine-differences block shows where
   the profile's Max power differs. An `S` maximum for a kind that reports none (feature notes C7)
   is not in format 1 either: every kind that takes laser jobs in slices 1 and 1b is of the GRBL
   family and reports `$30`, and LinuxCNC takes spindle jobs only (Decision z3bf). A later format
   adds the field with such a kind. Export from the app's copy has no controller to ask, so it
   scales with the profile's Max power, as today **(Proposal)**; where Max power and `$30` differ,
   Export and Send differ, and the machine-differences block shows it.

   Not in format 1: "home first", which stays `connector.toml`'s Require Home, and peck re-entry,
   which the app has no field for and the translator keeps as today's constant. A section the
   config lacks is translated with the kind's defaults for that mode, as in slice 1. Two configs
   per connector, one per mode, lost: two files and two `base`s for one machine, and every
   message would need a mode key.

   The logical output map with its timing class and safe value is slice 2. It goes into format 2,
   which reads format 1's air choice as output 1.
2. **Format rules.** These are `connector.toml`'s rules, applied in the crate:
   - A reader reads formats 1 to N.
   - A writer writes the lowest format that holds the content.
   - Missing fields get defaults that write today's bytes.
   - An unknown field within a known format is refused with its name and is never dropped.
   - Goldens: one `config_v<n>.json` per format in the crate, and "read and write back gives the
     same bytes".
3. **The file.** `machine-config.json` in the connector's state directory, beside `service.json`.
   A `[machine]` table in `connector.toml` was the other option. It lost because `GetConfig` is an
   owner's message and replaces the whole file, while a member must read the machine config.
   - It is written atomically: a temp file, then a rename, as `identity.rs` does.
   - The stored bytes are `serde_json::to_string_pretty` of the config plus one `\n` (note 2026-12-25:
     step 2's `-io` writer must produce exactly these, because `base` hashes them). A `Coord` is not
     rounded, and `serde_json` has no `float_roundtrip` here, so step 2 must re-read the bytes it
     wrote before it hashes them, or enable that feature.
   - `base` is the SHA-256 of the file's bytes as lower-case hex, computed by `machine_config::file_text` and `load` in
     core with `sha2`, which core already uses for job hashes (no new crate, rgmg).
   - With no file, the connector holds no config and `base` is `null`.
   - **Reset** (Frage 2xpa B, customer 2026-12-23) clears the state directory except
     `machine-config.json`, so heights and safety values survive a re-pairing.
4. **Messages.** These follow the `GetServiceTasks` pattern.
   - `GetMachineConfig` is for any paired client. It is answered `MachineConfig { config?, base? }`,
     and the connection then gets one `MachineConfig` on every change.
   - `SetMachineConfig { config, base }` is an owner's only. A member gets `OwnerRequired`.
     - It is checked against the travel the connector knows.
     - It is stored, logged as one `admin.log` line, answered and pushed.
   - Refusals:
     - `InvalidConfig` names the field as a dotted path, the value and the rule in words (S1b-C4,
       S1b-C8): a position outside the known travel ("spindle.change.position.x: 900 is outside
       the travel (X 0 to 800)"); a safe Z above the Z travel or below its lower limit (3q0n S7-C4;
       "spindle.change.safe_z: -70 is below the Z travel (-60 to 0)"); a pocket within 1 mm of
       another ("spindle.changer.pockets.3: within 1 mm of pocket 2"); a number outside its
       field's range; a dialect key not of this controller or of the wrong mode
       ("spindle.dialect: mill-linuxcnc is not for a GRBL controller"). Every text is in table C18
       of the feature's `adrs.md`. Where the connector knows no travel, positions are not
       checked there; the app's check stays. JSON carries no non-finite number, so serde refuses
       one as malformed.
     - `InvalidConfig` with "written by a newer version (this one reads 1 to N)" for a newer
       format; N is 1 while format 1 is the only one ("format: 3 was written by a newer version
       (this one reads 1 to 1)").
     - A doubtful header or footer line is stored as typed and never refused (3q0n S3-C2).
     - A new code `ConfigChanged` when `base` is stale ("Changed by another owner"). The
       refusal stores nothing and is followed by the current `MachineConfig` to that connection.
       `ErrorCode::ALL` grows to 30, and gets a new golden `errors/codes_bkdk.json`.
     - **Format 1 has no merge per field or section (Proposal).** `base` is one hash of the
       whole file, so an owner's laser edit is refused after another owner's spindle change, too.
       What the owner sees is `ux-notes.md` 2.4:
       - the field or Set up step keeps the typed text;
       - every other row takes the current values;
       - a field shows "Changed by another owner";
       - a Set up step shows "Changed by another owner. Nothing was stored.";
       - the second commit writes on the new `base` (S1b-C14).

       Two owners editing at once is rare, and a merge rule would be a second conflict model. A
       merge would need its own decision and could come with a later format.
   - The config carries no machine key; 0177 adds one.
5. **Translation.**
   - A canonical job is translated with the stored config, and its `base` is recorded in the job's
     `blocks.json` (ADR 3vpj, decision 4).
   - A held job keeps its translation when the config changes, and its row shows nothing new
     (S1b-C29). Its counts are the connector's output lines.
   - `SubmitJob.tools: [{ number, description?, rpm? }]` is new and optional. It is the job's tool
     table, so the change comments read as today (S1b-C10, S1b-C20).
6. **Tolerance between versions.**
   - **Older connector.** It answers `UnknownType` to the config messages. The app treats it as
     holding no config and sends dialect text.
   - **Downgraded connector, newer file.** It leaves the file untouched and never rewrites it. It
     refuses canonical jobs with "This machine's config needs a newer connector", and still takes
     dialect text.
   - **Older app.** It knows no config and sends dialect text from its own profile. That text is
     streamed untranslated (a known limit: its header lines can differ from the config's).
   - **App crate older than the config's format.** The copy is read-only with "Needs a newer
     Curvyo to edit". Download says "This machine needs a newer Curvyo". Send still works.
7. **The app's copy and the migration.**
   - Each family crate gets a pair of functions:
     - `config_from_profile(profile, facts) -> MachineConfig`;
     - `profile_with_config(profile, &MachineConfig) -> Profile`.

     Each pair fills and reads only its family's section (`cnc-core`: `spindle`, `laser-core`:
     `laser`), so a CNC and a laser profile on one GRBL machine never overwrite each other's
     values. A round-trip test over every 3q0n profile golden checks that they are lossless.
   - "Moved" and "connected" are derived while connected, from the profile's connector address
     and the connector's `MachineConfig` answer, and are never stored. So no such state enters the
     page copy (ADR 0039), no dqvc feature is added, and no record field changes. While the connector
     is out of reach the Setup row is absent and the copy stays editable as 3q0n accepts today
     (Frage hcqq B, customer 2026-12-23), in the browser build too (Frage 0wpc B).
   - A push replaces the record's copy without asking. The open project's page copies keep their
     copy (Frage vg4t B, customer 2026-12-23; feature `adrs.md` C22), in the rows of `ux-notes.md`
     2.1 only (not Max power): ADR 0098 R4's offer "Update <n> pages" also stands after the config
     was taken, and until it is pressed a page shows "Differs from profile". ADRs 0039 and 0098 get
     a note in slice 1b's PR. Not chosen: pages that follow silently (vg4t A).
   - At connect the copy is compared once with the connector's section: equal, nothing happens;
     different, the owner picks (S1b-C19), and until the pick the copy is untouched. Nothing is held aside anywhere, so no store is needed for it.
   - "Moved" is per job mode. A profile counts as moved when the connector holds the section of
     its mode, and a connector that holds only the other mode's section counts as holding none for
     it. Curvyo sends canonical text only for a job whose E1 mode has a section at the connector,
     and dialect text from the profile otherwise. So a GRBL connector holding only `spindle` gets
     laser jobs as dialect text with their header lines and air choice (S1b-C18, S1b-C20).
   - Move is offered when the connector holds no section for the profile's mode ("holds no
     config" is per mode). It sends `SetMachineConfig` on the current `base` (`null` when the
     connector holds no config file at all), with the profile's section added to the sections the
     connector already holds.
   - There is no Use mine (Frage 9xh5 C, 2026-12-24): a copy that differs at connect has Keep alone. Not chosen: A and B's armed button.
   - Setup edits on the connector are not undoable (Frage 0wpc B, customer 2026-12-23; it changes
     accepted behaviour on his word). A `SetMachineConfig` is no History step, Ctrl+Z skips these
     rows, and no undo write path is built.
   - The app stores nothing for the config: no `base` and no "moved" mark (Frage hcqq B). Not
     chosen: hcqq A's stored mark for read-only offline rows.
8. **No `curvyoctl` verbs for the config (Frage 9xh5 C, 2026-12-24).** A foreign program sends the messages itself.

## Consequences

- One more file the connector writes. Its format is a fourth version number (C3), owned by the
  crate.
- Nothing leaves the LAN. The config travels only on the paired connection, so this needs no
  question about data leaving the machine.
- 3q0n is amended in slice 1b's PR (spec, "Accepted behaviour this story changes").

## Note, 2026-12-25: step 2 as built (store, Reset, messages)

- `SetMachineConfig.config` and `MachineConfig.config` are raw JSON on the wire, so a newer format, an unknown field or a number
  out of range reaches the handler and is answered `InvalidConfig` with the field's path, never a codec `Malformed`. `base` is
  `null` in both messages while there is no file.
- A `Set` is judged in this order: owner (the access table), the content (`format` first, then every field), the rules that need
  the machine (the controller's dialect keys, a pocket within 1 mm, positions and safe Z against the travel the job machine knows),
  a stored file of a newer format (refused, never rewritten), `base`, then the file is written before the answer. Paths name the real
  JSON fields (`spindle.change.safe_z_mm`, `spindle.change.change_at_mm.x`); the pocket spacing keeps the words of the feature's
  C18 (`spindle.changer.pockets.3: within 1 mm of pocket 2`); pocket numbers are list indices from 0 in every
  refusal, `spindle.changer.pockets.<i>` (Proposal, 2026-12-25).
- The caller of a `Set` gets the answer and no second push; every other connection that asked gets one `MachineConfig`.
- `serde_path_to_error` (MIT OR Apache-2.0, already locked) in `curvyo-connector-core` names the path of a refused field.
