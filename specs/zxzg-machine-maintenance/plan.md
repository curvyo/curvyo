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
