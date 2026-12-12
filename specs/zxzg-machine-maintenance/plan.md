# Plan for zxzg Machine maintenance, slice 1 (job-hour tasks on a laser connector)

Implementer, 2026-12-11. Criteria 1 to 17 of `specification.md`; decisions from `adrs.md` (MM1 to MM7) and
`ux-notes.md` (MU1 to MU14). Frage answers built: dn40 A (state directory), 78a8 A (pick, nothing preloaded),
ckqt B (slice 2, not built here), 12nj B (red from due only), ph9z (every machine has a connector). Everything
marked **(Proposal)** is vetoable at the demo.

## Numbers

| What | Number |
|---|---|
| Project `CURRENT_FORMAT_VERSION` (`curvyo-document-core/src/document.rs`) | stays **109**, no bump (nothing in the project file or a record) |
| `CONFIG_FORMAT` (`curvyo-connector-core/src/config.rs`) | stays **3** |
| Connector `PROTOCOL_VERSION` (`handshake.rs`) | stays **1**; the handshake needs equality, so the messages are additive and an older connector answers `Error { UnknownType }` |
| Relay protocol (ADR 0070) | stays 4, core frames are unchanged inside |
| `service.json` in the connector state directory | new, **`format: 1`**, golden file; slice 2 reads format 2 additively |
| Browser `localStorage` | new key `curvyo.service-seen` (last known due state per connector fingerprint), guarded like `machinesTabMemory.ts` |

## Affected crates and modules

- `curvyo-connector-core`: new `src/service/` (`mod.rs`, `clock.rs`, `rights.rs`, `stored.rs`, `wire.rs`); arms in
  `message.rs` (669 lines already, only enum arms), `access.rs`, `lib.rs`; new `ErrorCode::UnknownTask`.
- `curvyo-connector-io`: new `src/service_store.rs`, `src/hub/service.rs`, `src/session/service.rs`; small hooks in
  `hub.rs` (581 lines: fields and the call in `apply`), `job_store.rs` (one writer op), `session.rs` (521 lines:
  dispatch only), `watch.rs`, `admin_log.rs` (new events).
- `curvyo-connector-ctl`: Reset wording (`reset.rs`, `texts.rs`).
- `curvyo-app`: new `src/connector_service.rs` (host commands), arms in `connector.rs` (934 lines: only the
  `WatchView::Service` variant and the watcher arm; the commands go in the new file), registration in `main.rs`.
- `curvyo-editor-wasm`: new `src/session/machines/service.rs` (prepared tasks per family, field validation on
  core's rules) and its export.
- `frontend`: `src/lib/serviceState.ts` (pure state, counts, texts), `src/lib/serviceSeen.ts` (cache),
  `src/hooks/useServiceTasks.ts`, `src/components/workbench/MaintenanceGroup.tsx`, edits in `MachineBody.tsx`,
  `MachinesTab.tsx` (row pill, arm), `panel/PanelStrip.tsx` (badge, name, tooltip line 2).
- Docs: ADR 0071 dated amendment and its `docs/adr/index.md` row; `docs/design-system.md` two rows;
  `docs/guides/connector-service-linux.md` (state file, Reset, Pi clock note is slice 2); spec status line.

## Tasks (build order, each test-first)

- [x] **1. Core: units, task, validation, counter** (AC 2, 3, 4, 7, 9). `service/mod.rs`: newtypes
  `ServiceInterval` (tenths of an hour, 1 to 1,000,000) and `RunSeconds(u64)`; `ServiceTask { task_id, name,
  interval, counted, since, last_done }`; `ServiceList` (max 32 tasks) with `add`, `edit`, `remove`, `mark_done`,
  `due()`; `ServiceError` (`thiserror`). Time and ids come in (`task_id: Uuid`, dates as RFC 3339 `String`
  stamps), so no clock or rng in core. Shown hours = `(seconds + 180) / 360` tenths, integer round-half-up
  **(Proposal)**, so 3 min reads 0.1 h and 6 min 0.1 h; due is `counted >= interval * 360` in integers.
  Tests first (unit): 6 min gives 0.1 h, due at the interval, overshoot kept, edit of the interval re-evaluates
  due, second Mark done on 0 changes nothing, name trim and 1 to 60 chars, interval 0.1 to 100,000 h, 33rd task
  refused.
- [x] **2. Core: `RunClock`** (AC 4, 5, 6, 17). `service/clock.rs`: fed with `(State before, State after,
  at: Duration)` as the hub sees them; adds `at - entered` to every task on each exit from `State::Running`
  (to Paused, Done, Alarm, NoController); a `checkpoint(at)` adds the time so far and restarts the run (for the
  60 s write). Nothing for Receiving, Ready, Homing, Jogging, Framing, Focusing, Pulsing (those are other
  states, so Frame, Jog, Home and Go to point never count) and nothing for a job that was rejected or discarded
  (it never reached Running). Tests first: Running 3 min then Done(Stopped/Failed), Alarm, controller lost each
  count 3 min; Running 2 min, Paused 10 min, Running 1 min counts 3 min; Framing and Jogging count 0; a tool
  change hold is `Paused` (`machine/zero.rs` `on_change_held` sets `State::Paused`), so it is excluded without
  an extra rule (resolves the ADR's "to verify").
- [x] **3. Core: stored form and rights** (AC 10, 11). `service/stored.rs`: `StoredService { format: 1, tasks }`
  with `restore` (unknown newer format refused with a reason, not guessed); `service/rights.rs`: add, edit,
  remove owner only, Mark done any paired client, foreground connectors act as owner (table test like
  `job_list/rights.rs`).
- [x] **4. Core: messages, access, goldens** (AC 1, 11). `service/wire.rs`: `ServiceEntry { task_id, name,
  interval_tenths, counted_s, since, last_done, due }`; `Message::{GetServiceTasks, ServiceTasks { tasks },
  AddServiceTask { name, interval_tenths }, EditServiceTask { task_id, name, interval_tenths },
  RemoveServiceTask { task_id }, MarkServiceDone { task_id }}`; `ErrorCode::UnknownTask`; `access.rs`: new kind
  `OwnerService` (Add, Edit, Remove: member gets `OwnerRequired`, maintenance mode gets `Maintenance`) and
  `Get` and `Mark done` as `Kind::Job` (members pass). Tests first: golden files in `tests/fixtures/messages/`
  one per new message plus `service_tasks_due.json` (`golden_service_0zxzg.rs`, shape of `golden_list_0132.rs`),
  access table rows, a codec round trip.
- [x] **5. io: store and hub hooks** (AC 4, 5, 6, 10, 17). `service_store.rs`: `load(state_dir)` (missing file is
  empty; unreadable file is kept as `service.json.damaged`, start empty, `admin.log` `service-dropped`);
  writing goes through the job store's one ordered writer thread as a new `Op` (`write_private`, temp, fsync,
  rename, 0600), never under the hub lock. `hub/service.rs`: `Inner.service` (list plus `RunClock`), the call
  from `Hub::apply` after `log_outcome` (state before and after, `at`), the 60 s checkpoint from `turn`, write
  on every exit from Running and every change. Tests first (integration, fake controller, `tests/service_0zxzg.rs`):
  job completed, stopped, failed (fake alarm) each count; paused time excluded; Frame, Jog, Home do not change
  counters; restart of the hub keeps tasks and counters (criterion 10); damaged file starts empty. Time is the
  synthetic `Instant`s the hub is already driven with, never wall time (§5).
- [x] **6. io: session and owner calls** (AC 1, 10, 11). `session/service.rs`: `GetServiceTasks` answers
  `ServiceTasks` and subscribes this connection (a second `Receiver`, drained in `flush_statuses` and sent at
  once); the four calls apply through the hub, validate with core, answer `ServiceTasks` directly (so a fresh
  one-press connection gets its answer) and push to every subscribed connection; unknown id is `UnknownTask`;
  `admin.log` gets `service-added`, `service-edited`, `service-removed`, `service-done` (client, task name,
  counter at reset). Tests first (`service_roles_0zxzg.rs`, shape of `service_roles_0128.rs`): owner may all, member
  only Mark done, second client sees the same counters and gets the push, an old-style connection that never
  asked gets no `ServiceTasks`.
- [x] **7. io: watcher** (AC 1, 14). `watch.rs`: after the first `Status` send `GetServiceTasks`; new
  `WatchEvent::Service(Message)` and `WatchEvent::ServiceUnsupported` (the `Error { UnknownType }` an older
  connector answers). Test first: fake older server answering `UnknownType` yields `ServiceUnsupported`, the
  connection stays open.
- [x] **8. ctl and Reset** (AC 16). `reset.rs` line "stopped, configuration, key, clients and logs deleted"
  becomes "... clients, maintenance tasks and logs deleted"; `texts.rs` reset help names tasks and counters.
  Test first: a state directory with `service.json` is empty after `state_dir::empty` and the ctl output names
  the tasks.
- [x] **9. App host commands** (AC 1, 9, 11, 14). `curvyo-app/src/connector_service.rs`: commands
  `connector_service_add/edit/remove/done` over a fresh connection as `connector_list_command` does, answer
  `Done | OwnerRequired | UnknownTask | Failed`; `WatchView::Service { tasks }` and `ServiceUnsupported` in
  `connector.rs`. Test first: the answer mapping (as the `connector.rs` unit tests), one against
  `RunningServer` with the fake controller.
- [x] **10. wasm: prepared tasks and validation** (AC 2, 15). `session/machines/service.rs`: const table per
  family (laser: Clean lens 10 h, Clean mirrors 50 h, Check belts and rails 100 h, Clean the fan and exhaust
  50 h; other families empty in slice 1), export `machine_service_picks(family)` and `validate_service_task(name,
  interval_text)` that calls core's rules so field marking equals the connector's. Tests first: table equals the
  spec's, validation messages ("Enter a name of 1 to 60 characters.", "Interval is 0.1 to 100,000 h.").
- [x] **11. Frontend: state, cache, counts** (AC 3, 7, 8, 14). `serviceState.ts` (pure; no React, no `@/`, loads in
  tests without a bundler like `connectorLink.ts`): per profile the tasks, `unsupported`, `lastSeen`;
  `dueCount` over machines **once per connector fingerprint** (two profiles with one connector count once, ADR
  finding 1); texts ("3.2 of 10 h", "12.4 of 10 h", "since 9 Dec", "Machines, 2 maintenance tasks due");
  `serviceSeen.ts` (`curvyo.service-seen`, try/catch around every access). Hook `useServiceTasks` rides
  `linkStore` (`useLinkEntry`): watched where a reader exists, cache elsewhere; opening the Machines tab acquires
  a watcher per laser row in view. Tests first (node test runner like `jobList` tests): badge counts 1 and 2,
  fingerprint dedupe, name text, offline shows last known and "Last seen", never-read shows "Not reachable", no
  maintenance key in the saved project (AC 14: wasm save of a document with tasks known contains no `service` or
  `maintenance` text).
- [x] **12. Frontend: UI** (AC 1, 2, 3, 7, 8, 9, 11, 12, 13, 15). `MaintenanceGroup.tsx` after `ConnectionGroup`
  for a maker's laser row only (gate on the section family, not on `row.connection`, which plotter and CNC rows
  carry too); heading line with the inline Add task pick, task blocks (Name, Interval, Mark done, counter line,
  `Due` pill), member plain lines, six states of ux-notes 5, drafts (MU6), inline delete confirm on the tab's
  `arm`, Mark done busy/failure. `MachinesTab` row pill ("Due", "2 due") and name suffixes; `PanelStrip` red count
  badge ("9+"), accessible name and tooltip line 2. Tests first (frontend, `npm test`): pill and badge are
  `aria-hidden` with the words in the names (AC 8), draft is never written (AC 2), inline delete arms then
  deletes (AC 12), member sees no Add/fields/trash (AC 11), Send, Start, Frame components render no maintenance
  text with a due task (AC 13). Browser check by the lead afterwards (only one agent drives a browser).
- [x] **13. Docs and status** (AC 16 text). ADR 0071 amendment (dated, messages, `service.json`, rights rows),
  index row; design-system rows ("Strip count badge", "Machine maintenance"); service guide; spec `Status:` line
  `In progress` at branch start, `Slice 1 Done` with the PR number in the PR commit; plan boxes checked.

## As built (deviations, all accepted)

No `rights.rs` (the access table gates owners); invalid name or interval is `Malformed`; the prepared
tasks and the validation live in `curvyo-editor-wasm/src/session/machines/service.rs` with thin
exports in `wasm_service.rs`; the machines view says per section whether it keeps maintenance tasks
(`maintenance`, true for the laser) because no shell source may name the laser; the page's state sits
in the link store (`LinkEntry.service`) and the last known state in `curvyo.service-seen`.

## Commits (CLAUDE.md §8: 1 to 5, all `git commit -s` with the Co-Authored-By trailer)

1. `feat(curvyo-connector-core): service tasks, run clock, messages` (tasks 1 to 4)
2. `feat(curvyo-connector-io): count job hours, keep service.json, serve tasks` (tasks 5 to 8)
3. `feat(curvyo-app): maintenance commands and the prepared tasks` (tasks 9, 10)
4. `feat(frontend): Maintenance section, Due pill and red Machines badge` (tasks 11, 12)
5. `docs: ADR 0071 amendment and design system rows for maintenance` (task 13)

## Validation

- Per commit only the touched crates: `cargo nextest run --workspace -E 'package(<crate>)'`; before the push the
  full gate of CLAUDE.md §7 once into a file.
- Fake-connector try: `curvyo-connector-server` with the fake controller, task "Test" 0.1 h, run the shortest
  job and Mark done; two clients paired to one connector show equal counters.
- Review guide for the PR: central files `service/mod.rs`, `service/clock.rs`, `service/wire.rs`,
  `hub/service.rs`, `session/service.rs`, `MaintenanceGroup.tsx`; no dependency change (core already has `serde`,
  `uuid`; no `time`), no `format_version` change, `service.json` format 1.

## Open points (spec, ADR, code disagree) with proposals

1. The spec's "ADR 0128 addendum" is ADR 0071 (adrs.md already says so): amendment goes there.
2. `docs/requirements.md` has two rows `R-MFG-013` (maintenance line 128, "job runs to its end" line 132, from
   `yccg-cloud`): ids clash. (Proposal) PO renumbers one; not touched here.
3. UX note 3.1 and the code comment say `row.connection` is "laser only", but plotter and CNC rows carry a
   connection too (`set_plotter_connection`, `set_cnc_connection`). (Proposal) gate the section on the
   section's family key, laser only in slice 1.
4. ADR MM4 leaves the answer to Add/Edit/Remove/Mark done open; the app's one-press commands use a fresh
   connection that never subscribed. (Proposal) each call is answered with `ServiceTasks` directly and pushed to
   subscribers.
5. ADR "to verify" tool-change hold: it is `State::Paused` (`zero.rs`), so `RunClock` needs no extra rule.
6. Rounding of 0.1 h is not stated (3 min = 0.05 h). (Proposal) integer round-half-up of tenths; due compares the
   exact seconds, so a task can read "10.0 of 10 h" for a moment before it is due.
7. ADR MM6 shows the badge live only for watched connectors; with the Machines tab closed and no page using the
   machine a finished job changes the badge only after the next watch. (Proposal) accept as written.
8. `message.rs` is 669 lines and `hub.rs` 581, `session.rs` 521, `connector.rs` 934: new code goes to new files; the
   PR states the counts; add a `docs/technical-debt.md` row if none names `message.rs`.

## Size estimate

About 3,000 lines in total: core 450 plus 350 tests, io 450 plus 400 tests, app 250, wasm 150, frontend 700 plus
400 tests, docs 150. Five commits; the two heaviest tasks are 5 (hub hooks) and 12 (UI).

---

# Plan for slice 2 (Days and the history of Mark done)

Implementer, 2026-12-12. Criteria 18 to 27; decisions `adrs.md` MM8 to MM12 (the Days and history part
only; Spindle hours, Cut metres and `RunMeasure` come with slice 3), `ux-notes.md` 13, 14, 16 and MU15 to
MU23, MU27, MU29 to MU31. Built on `story/machine-followups-hooks`.

## Numbers

| What | Number |
|---|---|
| `service.json` | **1 to 2**, written only when needed (MM10): 1 while every task is Job hours with at most one history entry of the current interval |
| `PROTOCOL_VERSION` | stays **1**: a `units` flag per call (MM11) |
| Project format, laser/material records, `CONFIG_FORMAT` | untouched |

## Tasks (test first)

- [x] **S2-1. Core: unit, `Now`, Days** (AC 18 to 21, 26). `service/unit.rs`: `ServiceUnit { JobHours, Days,
  Unknown }` (kebab-case, `#[serde(other)]` for a newer connector's unit), `DayCount` 1 to 3,650, `Now { unix_s,
  text }`, `TaskInterval` (the interval in its unit). Days count = `max(0, now - since_s) / 86,400`; due per unit in
  integers; `add_run` skips Days tasks; the unit is fixed at Add. Tests: whole days, the clock stepping back reads
  0, due at the interval, an interval change judges at once, Mark done of a Days task.
- [x] **S2-2. Core: history** (AC 21, 22, 25). `service/history.rs`: `DoneEntry { at, counted, interval }`, newest
  first, at most 10; Mark done on 0 writes nothing. Tests: eleventh drops the oldest, no entry at 0.
- [x] **S2-3. Core: `service.json` 2** (AC 24). `service/stored.rs` reads 1 and 2 (`from_json` reads `format` first),
  writes `needed_format()`; slice 1's `last_done` becomes the one entry. Goldens `service_v1.json` (byte-identical),
  `service_v2.json` (round trip), `service_v1_then_days.json` (written as 2), and the format 1 to 2 switch when an
  interval is changed after a Mark done.
- [x] **S2-4. Core: wire** (AC 27). `service/wire.rs`: `UnitEntry`, the legacy filter (Job hours only, `last_done` =
  newest entry); `GetServiceTasks { units }`, `AddServiceTask`/`EditServiceTask` with `interval_tenths` or `unit` +
  `interval` (exactly one, else `Malformed`), `units` on every call, `ServiceTasks { units, tasks, unit_tasks }`.
  Goldens: slice-1 files unchanged, `get_service_tasks_units`, `add_service_task_days`, `service_tasks_units`,
  `service_tasks_legacy_filtered`; a copy of the slice-1 enum pins that an older connector ignores `units` and
  refuses a Days Add as malformed.
- [x] **S2-5. io: hub, session, tick, store** (AC 20, 24, 27). The hub keeps the neutral units form; each session
  answers in the form its connection asked for (units-aware after any call with `units: true`); the server's 60 s
  timer calls `Hub::service_tick(now, wall)` and pushes when a day count or `due` changed; `service_store` reads
  through `StoredService::from_json`. Tests: the tick with a given `Now`, a units and an older connection side by
  side (the older one never sees the Days task), a v1 file on disk opens and is written as 2 after a Days Add.
- [x] **S2-6. App** (AC 18, 27). `connector_service.rs`: Add and Edit carry the unit; Job hours keep the slice-1
  `interval_tenths` form (an older connector still takes them), Days use `unit` + `interval`; every call and the
  watcher send `units: true`.
- [x] **S2-7. wasm** (AC 18, 19). `service_tasks.rs`: picks carry their unit; units per family (laser: Job hours,
  Days); `service_check_json(name, interval, unit)` with the Days chip "Interval is 1 to 3,650 days.".
- [x] **S2-8. Frontend** (AC 18, 19, 21, 22, 23). One normaliser of both answer forms (`serviceState.ts`; the
  last-known cache of slice 1 is normalised on read); Unit strip in the Custom draft (`MaintenanceDraft.tsx`),
  counter lines per unit, History fold (`ServiceHistory.tsx`, fold state in `machinesTabMemory.ts`), "Update the
  app" for an unknown unit; a connector without `units` offers Job hours only. Tests: node tests for the texts,
  the normaliser, the history lines and the units offered.
- [x] **S2-9. Docs** (AC 24, 26). ADR 0071 amendment 2026-12-12 (units flag, `service.json` 2), service guide
  sentences (clock, update together), design-system row.

## Own choices (Proposal)

- `units` form `ServiceTasks` carries `tasks: []` so a reader that ignores `units` sees no task rather than a wrong one.
- A Job hours Add or Edit from the new app keeps the slice-1 `interval_tenths` form (with `units: true`), so an older
  connector still takes it; only a Days call uses `unit` + `interval` and is refused as `Malformed` by an older one.
- The Days tick runs on its own server timer, not in the controller's turn, so it runs without a controller too.

## Commits

1. `feat(curvyo-connector-core): Days unit, history of ten and service.json 2` (S2-1 to S2-4, call sites kept building)
2. `feat(curvyo-connector-io): units form per connection, Days tick; app sends units` (S2-5, S2-6)
3. `feat(frontend): Unit strip, Days counter lines and the History fold` (S2-7 to S2-9)

---

# Plan for slice 3 (other families: Spindle hours, Cut metres, the section on every family)

Implementer, 2026-12-12. Criteria 28 to 38; decisions `adrs.md` MM8 (the two other units), MM13 to MM16,
`ux-notes.md` 13.2 to 13.5, 15, 16 and MU16, MU17, MU19, MU24 to MU28; mismatches MUX7 to MUX13 on their
defaults. Built on `story/machine-followups-hooks`.

## Numbers

| What | Number |
|---|---|
| `service.json` | stays **2**; a Spindle hours or Cut metres task needs 2 (`needed_format`); `unmeasured` is an optional key of a format 2 task |
| `PROTOCOL_VERSION` | stays **1**: `SubmitJob.step_um` is optional and left out when absent; an older connector ignores it |
| Project format, records, `CONFIG_FORMAT`, `list.json` | untouched (`step_um` is kept beside the job in the hub, never in `list.json`) |

## Tasks (test first)

- [x] **S3-1. Core: the two units** (AC 29, 35, 36, 37). `ServiceUnit::{SpindleHours, CutMetres}` (`spindle-hours`,
  `cut-metres`); `MetreCount` 1 to 1,000,000 with `ServiceError::Metres` ("Interval is 1 to 1,000,000 m.");
  `CutMm(u64)`; `Measure` moves to `service/measure.rs` with `SpindleHours { interval, counted }` and
  `CutMetres { interval, counted, unmeasured }`; `RunMeasure { job_s, spindle_s, cut: Option<CutMm> }` and
  `ServiceList::add_run(&RunMeasure)`: each unit takes its part, Days nothing, `cut: None` marks every Cut metres
  task unmeasured, a measured run clears it, Mark done clears it. Tests: due at 1,000 mm per metre, an hour unit
  of each kind takes only its own seconds, the unmeasured flag set and cleared.
- [x] **S3-2. Core: `SpindleClock`** (AC 31, 32, 38). `service/spindle.rs`: the spindle word and `S` of each
  acknowledged line (through `gcode_words`), `observe(before, after, at)` for the job state; it counts while
  `Running` and `M3`/`M4` with S above 0; `Paused` (feed hold and the tool-change hold, both `State::Paused`)
  stops it; `M2`/`M30` turn it off. Tests: 6 minutes read 360 s; a pause and a tool-change hold of 10 minutes
  are not counted with the spindle still on; S0 and a job without `M3` count nothing.
- [x] **S3-3. Core: `CutMeter` per dialect** (AC 33, 34). `service/cut_length.rs`: HPGL `PU`/`PD`/`PA`/`PR`
  (several commands on one line, `step_um` or 25 µm), GP-GL `M`/`D` (needs `step_um`, else unmeasured),
  G-code `G1` and `G2`/`G3` (I/J arc length, R form as the chord) below the Z of the job's first Z move (no Z:
  unmeasured); µm as `f64` summed into whole µm, whole millimetres handed out, the rest kept. Goldens
  `tests/fixtures/service/cut/` (a 100 x 100 mm square: HPGL, GP-GL at 50 and 100 µm, CutcutGo; each 400 mm
  within max(0.1 %, 1 mm)), plus the 50 mm squares of `curvyo-cutter-core/tests/fixtures` read by path (no new
  dependency edge).
- [x] **S3-4. Core: `JobMeter`** (AC 31, 33). `service/meter.rs`: one per started job (not per run, so a pause
  keeps the spindle word, the pen and the position): the job's commands split as `Dialect::command_count`
  counts them, `progress(line, at)` feeds the commands up to the line the controller reported, a restart's
  lines before its line are read for their modal state only, `take(at)` hands out spindle seconds and cut
  millimetres.
- [x] **S3-5. Core: wire, store, goldens** (AC 34, 37). `SubmitJob.step_um: Option<u32>` (skipped when none);
  `UnitEntry.unmeasured` (skipped when false); `TaskV2.unmeasured`. Goldens: `submit_job_step_um.json` new,
  the existing `SubmitJob` goldens unchanged, `service_tasks_units.json` and `service_v2.json` gain a Spindle
  hours and a Cut metres task (MM10, MM11), the v1 goldens stay byte-identical; an older `SubmitJob` shape
  ignores `step_um` (a copy of the slice-1 variant decodes the new golden).
- [x] **S3-6. io: hooks** (AC 31 to 34). `hub/service.rs`: `step_um` kept per announced job id (64 at most, as
  `submitted`); a `JobMeter` made at `Start`/`StartAt` of a job, fed from `Event::Progress` (the line the
  controller reported: acknowledged lines for GRBL, written commands for HPGL and GP-GL), dropped when the job
  ends; every `RunClock` exit, the 60 s checkpoint and the flush take a `RunMeasure`. **(Proposal, deviation
  from MM14 "Where in -io")**: one hook on `Progress` in the hub instead of one in each controller; the
  controllers already report exactly the lines MM14 names, and the fake controller exercises the same path in
  CI. `Connection::send_measured` and `send_tracked_measured` carry `step_um`; `send_shaped` keeps its
  signature. Tests (`service_meter_zxzg.rs`): a CNC job on the fake controller with a known spindle-on time
  and a pause (31), a CutcutGo square (33), Frame and Jog change nothing (32), the HPGL square through the
  scripted HPGL device of `plotter_send_0159.rs` and a stopped one (33, 34).
- [x] **S3-7. App and wasm** (AC 28 to 30, 34). `SendArgs.step_um`; `SentJobFile.step_um` from the plotter page
  (HPGL 25, GP-GL the profile's step, others none); `maintenance` true for laser, plotter, CNC; embroidery:
  see open point 1; units and picks per family (`service_tasks.rs`). Tests: units and picks per family,
  the metres chip, the send job's step.
- [x] **S3-8. Frontend** (AC 28 to 30, 35 to 37). Units in `serviceState.ts` (counter lines "12.4 of 100 m", the
  Interval prefix "Spindle", field names), the strip rows per family, the pick names ("..., 100 spindle hours"),
  the unmeasured line, the embroidery line; `stepUm` through `useSendJob` and `sendPage`. Node tests.
- [x] **S3-9. Docs.** Service guide sentences (the spindle clock and the cut meter run ahead by the controller's
  buffer; a stopped job can over-count by it), ADR 0071 amendment line, design-system row if needed.

## Verified (MM13 "to verify")

- No probe command exists in the connector (`ControllerCommand` has none); a probe inside a job's G-code is a
  job line in `Running` and counts as job time like any line; its spindle is normally off, so Spindle hours
  do not take it.
- A frame runs in `Framing`, a jog in `Jogging`, a homing in `Homing`, a go to point in `Focusing`: no meter
  is made for them (only `Start`/`StartAt` of the held job make one).

## Open points (with defaults)

1. **Embroidery (MUX9):** rows have no connector address (`connection: None`) and no record field for one;
   adding it is a record format change outside this slice. Default (lead's ruling): no address; the embroidery
   row shows the Maintenance heading with the one line "Counts days only: embroidery jobs do not pass the
   connector." and no Add task; the full section waits for the address.
2. `step_um` of a job that came back from `list.json` after a restart is not known (not stored, no format
   change): an HPGL job then reads at 25 µm, a GP-GL job is not measured.

## As built (slice 3)

- The hub test of the HPGL square runs through the HPGL controller with a device that never holds;
  the stopped job and a GP-GL job are covered at the meter (`golden_meter_zxzg.rs`), as the hook
  is the same `Progress` for every controller. Jog counts nothing because no meter is made for it
  (only `Start`/`StartAt`); the hub test covers the frame.
- `message.rs` grows by the one `step_um` field (MM14 names it); `hub.rs` by two hook lines.
- The embroidery line comes from wasm (`service_note`), so the shell names no family.
