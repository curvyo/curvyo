# ADR x7wr: The machine config held by the connector: type, file, versions, messages, migration

**Status:** Proposed (architect, 2026-12-23), **needs-customer** because it is persistence. The
home is the customer's own choice: the connector owns the machine config (Frage 3drq C,
2026-12-17). The customer answered on 2026-12-23: Reset keeps the stored config (Frage 2xpa B);
the page copies keep their copy and "Update n pages" is offered, so his answer Frage 434 C (ADR
0098 decision 5) stands (Frage vg4t B); a connected machine's copy stays editable offline (Frage
hcqq B); setup edits on the connector are not undoable (Frage 0wpc B); the controller's `$30`
scales a laser's `S` (Frage 7c26 A). Frage 9xh5 C (2026-12-24): only Move and Keep are built, no Use mine
and no `curvyoctl` verbs. Frage r4q1 (2026-12-26): no fallback to dialect text for a moved machine,
extensions instead (decisions 9 to 12). Format 2, the logical outputs, is ADR
[57jb](57jb-logical-outputs-in-the-machine-config.md) (2026-12-27). The tool table is a second record in the same store
and kept on Reset, ADR [nht4](nht4-machine-tool-table-held-by-the-connector.md) (2026-12-27). Every other part is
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
     - the change height and the spin-up (decision 9, 2026-12-26);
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

   Not in format 1: peck re-entry, which the app has no field for and the translator keeps as
   today's constant. A laser job's "home first" is the page's Start and travels in the job's text
   (decision 10); `connector.toml`'s Require Home stays the connector's own gate. A section the
   config lacks is translated with the kind's defaults for that mode, as in slice 1. Two configs
   per connector, one per mode, lost: two files and two `base`s for one machine, and every
   message would need a mode key.

   The logical output map with its timing class and safe value is slice 2. It goes into format 2,
   which reads format 1's air choice as output 1.
   (Note 2026-12-27: replaced by ADR [57jb](57jb-logical-outputs-in-the-machine-config.md) decision 1: format 2
   adds `outputs` and `AirChoice::Output`; a format-1 air choice is read as it is, never converted.)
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
     2.1 only, which gain the change height and the spin-up with decision 9 (not Max power): ADR 0098 R4's offer "Update <n> pages" also stands after the config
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

## Decisions 9 to 12 (2026-12-26): every job of a moved machine goes canonical (Frage r4q1)

The customer answered Frage r4q1 on 2026-12-26 (his words, translated): "That should not exist. If it cannot be
expressed canonically we need a fitting extension." So r4q1 is answered **no fallback, extensions**, and none of its
options A, B or C is built. Frage ndek A stands as built. The fallback of S1b-C20 goes away: a job whose mode has a
section at the connector always goes as canonical text, and the connector translates it. Everything below is
**(Proposal)** except the customer's answer.

**Where a datum lives.** One rule decides each of the five cases:
- A value of the machine profile record is the same for every job on the machine. It goes into the config, and the
  lossless pair carries it.
- A value of the page or of the session (a page register, a raise the maker chose, the page's stock) is job data. It
  goes into the job's canonical text, never into a new `SubmitJob` field.
  - An older connector ignores an unknown `SubmitJob` field (serde `default`, the 0035 minors rule), so such a field
    would be dropped silently.
  - The same connector refuses an unknown E1 version or an unknown `(curvyo ...)` line by name (ADR bw87 decisions 2
    and 4).
  - `SubmitJob` keeps carrying only what names things (`tools`), never what moves the machine.

Options:
- **A. Config fields for profile data, text extensions for job data (chosen).**
- B. All five in the config. Lost: Start, a raise and the stock belong to one page, so two pages of one machine would
  write each other's values.
- C. Job data as `SubmitJob` fields. Lost: an older connector drops them silently. A canonical file from disk (Send
  job...) also could not state its own job.

9. **Change height and spin-up go into the spindle section (case 2).** Both are fields of the CNC profile record
   (`change_height_mm` and `spin_up_s`, `curvyo-cnc-core/src/profile_copy.rs`), so they are settings of the machine.
   - `SpindleSection.change_height_mm: ChangeHeightMm` is the work Z above Z0 at which the head waits for the
     dialect's own (manual) change. It is a new unit in `machine-formats-core::units`, 0.5 to 1 000 mm (the profile's
     smallest safe height to its largest Z travel), rounded to whole micrometres. Default 30.
   - `SpindleSection.spin_up_s: SpinUpS` uses the existing unit, 0 to 30 s, rounded to milliseconds. Default 3.
   - Serde: `default`, and each is written only when it is not its default (`skip_serializing_if`). A config without
     them reads as today. `config_v1_stock.json` (the stock file without the fields) and every stored file keep their
     bytes and their `base`; `config_v1.json` gains both fields. The format stays 1,
     because it is unreleased (PR 767 is not merged), so no build ships that reads format 1 without these fields. The
     format-1 golden gains both fields at values other than the defaults, and a second test reads a file without them
     and writes it back byte for byte.
   - Translation: `change_numbers` takes both from the section; without a section the kind's defaults stay.
     - The change height written is the larger of the field and the program's safe height (its first `G0 Z`), as the
       app's `ToolChange::clamped` holds it. Only the manual change reads it.
     - The spin-up is the dwell of every change kind that writes one: the manual change, `M6`, a described change and
       the changer.
   - `SetMachineConfig` checks the unit's range only, in C18's form: "spindle.change_height_mm: 0.2 is outside 0.5 to
     1000", "spindle.spin_up_s: 40 is outside 0 to 30". The change height is a work Z, so the machine's travel cannot
     check it (the same as the touch point of a plate on the workpiece). The app's range, safe height to Z travel,
     stays the profile's check.
   - The `curvyo-cnc-core` pair:
     - `config_from_profile` fills both from the profile's `ToolChange`, and `profile_with_config` writes them back.
     - The round trip over the 3q0n profile goldens gains one profile with change height 45 mm and spin-up 7 s.
     - Known limit: only a foreign program can store a value outside the profile's range (above its Z travel). The
       copy holds such a value with `ToolChange::clamped`. That page then shows the C22 difference, and the connector
       writes the stored value, as for the probe distance.

     The `curvyo-laser-core` pair does not change.
   - What follows from the accepted answers: both are C22 keys (ux-notes 2.1 rows). A page whose change height or
     spin-up differs from the connector's gets the S1b-C19 block and Send greyed per Frage ndek A, and an edit of
     either at the connector is no History step (Frage 0wpc B). UX adds the two rows.
   - The sentence "Not in it: the work-Z Change height, the spin-up" leaves the `SpindleSection` doc.
10. **Job data travels in the canonical text as three extensions of canonical version 2 (cases 1, 3 and 4).** The
    grammar, the parse refusals and the goldens are in ADR bw87, note of 2026-12-26.
    - **`(curvyo change_safe_z <z>)`** is the changer's safe Z for the next `T<n> M6` only, in machine Z, mm.
      - It carries the maker's "Raise safe Z" over a fixture (3q0n S9-C4). That is session state of the page, so it is
        job data.
      - It is a parameter of the change strategy, not a move. bw87's rule that "a machine move in machine coordinates
        is written only by the change strategy, from the machine config" holds: the strategy still writes every move,
        and the job raises its height for one change.
      - The connector checks at translation, with the line of the extension:
        - the section has a changer whose path is `written`: "Line n: a raised change needs a changer with written
          moves";
        - z is at or above the changer's `safe_z_mm`: "Line n: change safe Z -20 is below the changer's safe Z (Z -10)";
        - z is at or below the Z travel's top, where the connector knows the travel: "Line n: change safe Z 5 is above
          the Z travel (Z -60 to 0)".
      - It never clamps. The app sends the value its Export writes, already held to the travel top it knows
        (`plan::changer_block`), so two clamps can never disagree.
      - The translator raises the changer as the app's `ChangerSetup::with_safe_z` does, for that change only:
        `safe_z_mm` becomes z, and `max_probe_travel_mm` grows by the same amount (z minus the stored `safe_z_mm`), so
        the probe still reaches the sensor. A z equal to the stored safe Z changes nothing.
    - **`(curvyo stock_centre <x> <y>)`** is the centre of the page's stock top, in work X and Y, mm, once per
      program.
      - It is a fact of the job: what `StockTop::centre` gives the app's Export (X and Y only; no Z of the stock reaches
        the bytes). The app writes it from the numbers its dialect writer prints (three decimals), so a midpoint on a
        half micrometre is rounded once, the same way in both texts.
      - The translator reads it only where the section's change measure is `plate_on_stock` without `at_mm`. A stored
        touch point wins, so no conflict rule is needed.
      - A job that changes tools there and lacks it keeps today's refusal, reworded: "Line n: a plate on the workpiece
        needs its touch point in the machine config or the job's stock centre".
    - **`(curvyo home)`** is the page's Start "Home, then machine origin" (`Start::HomeThenOrigin`,
      `curvyo-laser-core/src/output_settings.rs`). It is taken in laser jobs only.
      - Start is a page register, so it is job data, not a config setting: two pages of one laser with different Starts
        would otherwise share one value.
      - The translator writes the dialect's home command where the dialect writer writes it today: `$H` after the
        header comments, before `G21`. `LaserContext.homes` is read from the program instead of the `false` that
        `translate.rs` passes now.
      - It is not `connector.toml`'s Require Home, which stays the connector's gate before Start, unchanged.
    - The app writes each extension only where its Export writes the datum:
      - a raise only for the changes whose Export lines it changes;
      - the stock centre only for a job that changes tools with a plate on the workpiece and no stored touch point;
      - home only for that Start.

      Every other job stays canonical 1, byte for byte.
11. **Reference marks need no new datum (case 5).**
    - The GRBL writer writes a laser mark as a burn (one arm for `Burn` and `Mark` in `laser/grbl.rs`), so the
      canonical text already holds the bytes.
    - The connector already maps the `marks` of a canonical job's map from block lines to output lines
      (`Blocks::to_output`, slice 1), and the writer's air and flow lines lie inside the span of their move.
    - The app's laser canonical writer returns the canonical lines of the job's first move and of its last mark move.
      Send sends `SubmitJobMap { references, marks }` named in those lines, as the CNC map is named.
    - Test: the mapped map equals the dialect text's map (step 5's pattern). If it does not, the fix is in the line
      map. An extension would then be a new decision, reported, never a fallback.
12. **Older and newer sides.**
    - **Older connector.** A connector that reads canonical 1 only (slice 1, or a build of PR 767 before these
      decisions) refuses a version-2 job with "Line 1: canonical 2 needs a newer connector" (bw87 decision 2), and
      streams no part of it. Before sending, the app reads `Welcome.formats.canonical` and greys Send of a version-2
      job with "This machine needs a newer connector" (C18's words).
    - **Older connector, new config fields.** The same connector refuses a `SetMachineConfig` with the new fields
      ("unknown field spindle.change_height_mm", S1b-C6). Only unreleased builds are such connectors, so this needs no
      rule of its own.
    - **App.** It never falls back to dialect text for a moved machine. The only dialect-text paths left are the ones
      decisions 6 and 7 name: a connector without the config, a mode without a section, an older app. One more is the
      Calibrate step's laser ticks (`machine_pane/calibrate.rs`): a measurement written from the controller's own
      `$` settings that carries no profile or config value, so it stays dialect text (Proposal). The Frame is a
      command, not a job.
    - **Wire.** No `SubmitJob` field, message or error code changes. The connector wire stays additive: the grammar
      gains three lines and one version.

## Note 2026-12-30: several machines (ADR r7rs, accepted 2026-12-31)

ADR [r7rs](r7rs-several-machines-on-one-connector.md): "one connector drives one controller" (decision 1) becomes one controller per machine. The record is one per
machine, in `machines/<id>/machine-config.json`. Reset keeps it with the machine's name. Remove sets it aside in
`removed/<id>/`, where nothing reads it (Frage f4j7 B).
