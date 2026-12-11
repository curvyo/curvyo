# ADRs for qg91 machine heads

Architect, 2026-12-09, for `specification.md` as it stood on 2026-12-09 (Frage 1d73 answered B;
889b, xrkb and n9jc designed on their defaults A, B and A). Everything is a **(Proposal)** unless
it quotes a criterion, an ADR or a customer answer.

**No new numbered ADR for slices 1 to 3.** Heads are new values in an existing record and in the
page's existing machine copy. That is the shape ADR 0065 (air assist) and `specs/0150` used:
amendment notes to ADR 0038 §2 and ADR 0039 §1 and §5. There is no crate, dependency, trait or
`unsafe`, and no change to sync rules.

**Slice 4 (add-ons) needs its own ADR**, `needs-customer` (H8): drafted 2026-12-10 as
[ADR gy9m](../../docs/adr/gy9m-connector-hooks.md), accepted 2026-12-11 (Frage f7gq: A).

## ADRs this feature depends on

- **ADR 0038** §2, §3 (profile record, damaged or newer records skipped and never touched) and
  **ADR 0062** (records synced per user): heads ride the record.
- **ADR 0039** §1, §5 (the page's machine copy, "Differs from profile"); **ADR 0098** (machine
  follow: Reset, Update after a local edit).
- **ADR 0065** §3, §4: `air_assist` writes `M8`/`M9` (`job_write_grbl.rs`); and the reason a copy
  key needs a bump (an older build rewrites the whole `mfg_profile` map and drops unknown keys).
- **ADR 0064** (the job and its feed clamp), **ADR 0004** §9 (an older build refuses a newer file),
  **ADR 0033** §7 (bump rule).

## Decisions

**H1. The record** (`curvyo-laser-core`, new module `machine_profile_heads.rs`; criteria 1, 2, 7,
11).
- **Why a new module.** `machine_profile.rs` is at 904 lines and has a debt entry
  (`docs/technical-debt.md`), so nothing more goes into it.
- **`Head` fields:**
  - `id`: a random UUID from caller bytes, as record ids are (ADR 0038);
  - `name`: 1 to 60 characters;
  - `optical_power: Option<OpticalPower>`: a newtype in whole tenths of a W, 0.1 to 1,000 W;
  - `max_feed: Option<FeedRate>`.
- **The list.** `ProfileValues` gains `heads: Vec<Head>`, at most 16, as the work areas are. An
  empty list means today's behaviour, and the first head is the default.
- **Not in slice 1:** acceleration overrides and spot size (finding 3). No slice-1 criterion reads
  them, so storing them now would be speculative (§5). Each comes with its own slice.
- **Laser profile record: the next record format** (the number is set at merge). The record is
  `deny_unknown_fields` and always written at the current version.
  - `heads` is always written, `[]` when empty. Older formats read it as empty.
  - **Sync consequence.** A device on an older build skips every laser record that the new build
    writes, heads or not. That machine disappears from its list until the device updates. The
    record is never overwritten (ADR 0038 §3, ADR 0062). Criterion 11 holds; this sentence goes
    in the PR.
  - **Spec correction.** "Older readers ignore it" is wrong.
- **Goldens** in `curvyo-laser-core/tests/fixtures/machine_profiles/`:
  - a three-head LM3 record (criterion 3);
  - the previous `newer_format.json` moves up one format.

**H2. The page copy** (`machine_profile_copy.rs`; criteria 3, 6, 9, 10).
- **New keys** in `mfg_profile`:
  - `heads`: one atomic JSON list, as embroidery's `work_areas` in `profile_copy.rs`;
  - `active_head`: the head `id`; absent means the first head.
- **The copy carries its own list.** So a head deleted or renamed in the machine list never changes
  a page (criterion 9; ADR 0098: the copy is the page's machine).
- **Embroidery comparison.** Embroidery needs no active key, because its page size is the pick.
  A head has no such proxy, so `active_head` is stored.
- **Reading `active_head`.** An id that is not in the copy's list reads as the first head, with the
  copy's damage notice. When the list is empty, it is ignored.
- **"Differs from profile"** compares `heads` exactly and never compares `active_head`, which is a
  page choice like the fixture pick.
- **Reset and Update** replace `heads`. They keep `active_head` when its id is still in the list,
  else the first head.
- **The edit.** Picking a head writes `active_head` in one commit, so one undo step (criterion 6).
  For co-editors it is a last-writer-wins register like any page-machine key.
- **`format_version`: one bump at the final PR** (ADR 0065 §4's reason: an older build would drop
  both keys on a field edit). A build before it refuses the file (ADR 0004 §9).
- **As built (H1, H2).** Record format 10; project format 110, shared with 0161 slice 15. The copy
  writes `heads`/`active_head` only when the copy has heads; the record always writes `heads`.
  A head's Max feed takes 1 to 24,000 mm/min as criterion 2 says (UX 1.4's chip); the reader still
  keeps any stored `FeedRate`, so nothing is refused on open.
  - **Migration:** none. An older file opens with no heads and is not rewritten (criterion 10).
- **Goldens** in `curvyo-document-core/tests/fixtures/`:
  - `laser_heads_v<N>.curvyo`: three heads, the second one active;
  - its damaged variant: an unknown `active_head`, and a head with power `"40 W"`;
  - every earlier golden stays byte-identical.

**H3. One resolver for the effective limit** (criteria 4 to 6, 12).
- **The function.** `ProfileValues::effective(&self, active: Option<&str>) -> ProfileValues`
  returns the values with the active head's `max_feed`. An empty head feed means the machine's.
- **The cap.** The value is capped at the machine's `max_feed`: a head never makes the machine
  faster (finding 2).
- **Every job reader takes the effective values.** The editor builds `Job.machine` and the speed
  check context from `effective(..)`. So these follow by construction, with no change at each read:
  - the written feed clamp (`job_numbers.rs` `RunNumbers::of`);
  - the frame feed (`job_write_frame.rs`);
  - the time estimate (`job_timeline.rs`);
  - the gate (`operation_settings_rule.rs` `over_feed`).
- **The plan's first task** lists every `max_feed` read in `curvyo-editor-wasm/src/session` and
  routes it through the resolver. The Machines tab rows keep the record's own values.
- **The G-code.** It carries no head name and no watts. The `; Machine:` header stays the profile
  name.

**H4. Modes are heads** (Frage xrkb B). "LU3-40A 40 W" and "LU3-40A 20 W" are two entries. There
is no nested list and no mode concept.

**H5. Slice 2: watts in the job** (Frage 1d73 B, n9jc A).
- The laser **material record** gains the watts a setting was made for. That is its own record
  bump in slice 2's PR.
- The page's operation settings gain the watts they were set at. That is a project bump in slice
  2's PR.
- Scale power is a pure function in `curvyo-laser-core`: power x old W / new W, capped at 100 %.
  It needs exact percent arithmetic within `PowerPercent`'s step.
- Nothing is built for slice 2 in slice 1.

**H6. Slice 3: spot size** (Frage 41dv). `Head.spot` comes with its record bump, its line-interval
and kerf defaults and the test grid range. Nothing is built for it before.

**H7. CNC and embroidery.** No shared head type (§5, §6: one family until the second needs it). A
CNC spindle head would be a `curvyo-cnc-core` record field of its own, decided then.

**H8. Slice 4: a new ADR, "Machine add-ons driven by the connector" (`needs-customer`).** It
touches the platform (Raspberry Pi hardware access), the connector config and protocol, and
possibly a dependency.
- **Frage 908s answered 2026-12-10** (customer, translated): "A+B; it can also be a USB device. I
  would propose an installable hook for the connector." So both paths are built: the controller
  path (B: `M8`/`M9`, analog flow by `M67`) and a connector path (A) through a hook. What an
  "installable hook" is, is [ADR gy9m](../../docs/adr/gy9m-connector-hooks.md) (Accepted
  2026-12-11, Frage f7gq answered A: executable hooks in
  root-owned directories, enabled by name in `connector.toml` with integer arguments). Nothing is
  built before slice 4 starts; it then builds A. The options
  below are kept as asked.
- **Left to this file when slice 4 starts:** where the flow value lives (operation or machine
  profile, per add-on the controller or the connector path) and its record and project bumps;
  gy9m fixes only the connector side and the job marker.
- **Decision to make.** How the connector sets an air pump's flow.
- **A.** Linux PWM through sysfs (`/sys/class/pwm`) in `curvyo-connector-io`: plain file writes, no
  new dependency, Linux only. A `[addons]` table in `connector.toml`. The flow is a value in the job
  or in a message.
- **B.** Through the controller only: `M8`/`M9` as today (on/off). Analog flow by `M67`/`M68` where
  the firmware has an analog output (grblHAL). No connector hardware at all.
- **C.** A separate network device (an ESP relay) that the connector or app talks to: a new device
  protocol and a second device to pair.
- **Recommendation:** B for on/off (already built), then A for flow. **Default:** B (nothing new).
- **Answer:** A+B, by an installable hook (above).

## Slice order

1. **Slice 1, the first one the customer can try end to end** (criteria 1 to 12; one PR,
   record bump and project bump). The commits:
   - (a) core: `Head`, the record, the copy keys, `effective`, goldens;
   - (b) editor: the job built from `effective`, the Machines tab Heads rows, the page pick;
   - (c) frontend.

   To try it: the LM3 with three heads; the estimate and the speed check follow the pick.
2. Slice 2: watts, Scale power, head in the job summary (material record bump, project bump).
3. Slice 3: spot size (laser record bump).
4. Slice 4: add-ons, on ADR gy9m option A (H8; Frage f7gq answered A, 2026-12-11).

## Findings for the PO (each with its default)

1. **Criterion 12 contradicts the code.** `RunNumbers::of` writes an operation's `F` at most at
   `max_feed` (`0029` criterion 21), and the frame feed is clamped too. A head with a lower limit
   therefore changes the written G-code. Only a machine without heads stays byte-identical.
   - Default: reword as "byte-identical for a machine without heads; with a head, feeds above its
     limit are written at the limit, as with the machine's max feed today; no head name or watts in
     the file".
2. **Criterion 2: "feed 1 to the profile's range".** Default: the field takes `FeedRate`'s range,
   and the effective value is capped at the machine's max feed (H3). A higher value is kept but has
   no effect.
3. **Acceleration overrides** (Design) have no criterion. A 40 W head is heavier, so the PO may add
   one. Default: not in slice 1, which keeps one record bump per slice that reads the field.
4. **"What exists today" says `air_assist` is "only used by the job gate".** It writes `M8`/`M9`
   per block (ADR 0065). Default: correct the sentence.
5. **The sync side effect of H1** (older devices skip the record) should be stated in the spec's
   "What changes accepted behaviour". Default: add it.
