# ADRs for zxzg machine maintenance

Architect, 2026-12-09, for `specification.md` as it stood on 2026-12-09 (Frage v1yq answered A;
dn40, 12nj, 78a8 and ckqt designed on their defaults A, B, A and B; Frage ph9z answered by the
customer on 2026-12-10: every machine has a connector, so there is no connector-less case). Everything is a
**(Proposal)** unless it quotes a criterion, an ADR or a customer answer.

**No new numbered ADR.** The feature adds no crate, no dependency, no trait, no `unsafe` and no
project-file or record change. Like the job list (`specs/0132-connector-job-queue/adrs.md`), it
extends ADR 0071 with:
- new messages on the same socket (decision 4);
- new rows in the access table (decision 3);
- one more state-directory file (decision 9).

For the lead in the final commit: one dated amendment section in ADR 0071 and its index row.

**Spec correction.** The spec asks for an "ADR 0128 addendum". `0128` is a spec without an
`adrs.md`; the connector API's ADR is **0071**, and its amendments are dated sections in that
file. Read "ADR 0128 addendum" as "ADR 0071 amendment".

## ADRs this feature depends on

- **ADR 0071** decision 3 (owners and members, foreground mode), decision 4 (core messages on the
  socket), decision 9 (state directory, Reset wipes it), and the job-list amendment of 2026-11-23.
- **ADR 0035** §6 (JSON messages; `handshake.rs` says protocol **1**, so this is "protocol 1,
  additive", not the "protocol 0" of older amendments).
- **ADR 0070** (connector reached through the relay over a Noise channel; core frames unchanged
  inside).
- **ADR 0107** (the desktop app's local connector shares the build, so app and connector match
  there).
- **ADR 0098** (Machines tab on every page kind).

## Decisions

**MM1. Where the data lives** (Frage dn40, default A; criteria 10, 14).

| Data | Place | Crate |
|---|---|---|
| Tasks, counters, last done | `<state dir>/service.json` on the connector | file I/O in `curvyo-connector-io::service_store`; stored form and rules in `curvyo-connector-core::service` |
| Last known due state ("Last seen <date>") | webview `localStorage`, key `curvyo.service-seen`, keyed by connector fingerprint | frontend, guarded as `panelCollapsed.ts` |
| Prepared tasks per family (criterion 15) | const table in code | `curvyo-editor-wasm` machines view (`session/machines/service.rs`); a view offer, not stored |

- Nothing goes into the `.curvyo` file, a machine record or the library. So:
  - **no `format_version` bump**;
  - **no record format bump**;
  - no sync rule.
- `service.json` starts at `format: 1` and is the connector's own file, with a golden.
- **dn40 stays the customer's question** (persistence) with default A. A extends the persistence
  that ADR 0071 already accepted, so it needs no ADR.
  - **B** (tasks in the profile record) would need a record bump and a sync ADR.
  - **C** would need both.

**MM2. Pure core: `curvyo-connector-core/src/service/`** (no clock, no I/O, wasm32, no new
dependency; criteria 2 to 9).
- **Units.** Newtypes:
  - `ServiceInterval`: whole tenths of an hour, 1 to 1,000,000 (0.1 to 100,000 h);
  - `RunSeconds(u64)`: the counter, stored in seconds (criterion 4).
- **Comparisons.** Due is `counted_s >= interval x 360`: integers, so no tolerance is needed (§5).
- **`ServiceTask`.** Fields:
  - `task_id: Uuid`;
  - `name`: 1 to 60 characters, after trimming;
  - `interval`;
  - `counted`;
  - `since`: an RFC 3339 date, "Counted by the connector from";
  - `last_done: Option<Done { at, counted }>`.
- **Limit.** At most 32 tasks per connector.
- **History.** Slice 1 keeps only `last_done`. Slice 2 adds the last-10 history as format 2, read
  additively (Frage ckqt). No list is stored before it has a reader (§5).
- **`RunClock`.** The hub feeds it the state transitions with the monotonic `at: Duration` it
  already passes to `sync_store`.
  - It adds `at - entered` to every task on each exit from `State::Running` of a
    `JobKind::Job`.
  - Exits that count: Paused, Done (completed, stopped, failed), Alarm, controller lost.
  - It counts nothing for a rejected or discarded job (criterion 5).
  - It counts nothing for `JobKind::Frame`, Jog, Home or Go to point: they are not jobs
    (finding 3).
  - It counts nothing while Paused (criterion 6).
- **Tool-change hold.** A hold at a tool change's `M0` counts as a pause. **To verify**: which
  `State` the connector reports while `tool_change` is set. If that state is `Running`,
  `RunClock` also excludes `tool_change.is_some()`.
- **`rights.rs`.** Add, edit and remove are owner-only. Mark done is for any paired client, members
  included (criterion 11).

**MM3. Persistence and crash safety** (criterion 10).
- **When it writes.** `service.json` is written:
  - on every exit from Running, not only at job end;
  - on every task change;
  - every 60 s while a job runs.
- A power cut then loses at most one minute of counting.
- **How it writes.** The job store's ordered writer thread does the writing (temp, fsync, rename),
  never under the hub lock (`0132` L6). The file is `0600`.
- **A damaged or unreadable file:**
  - it is kept as `service.json.damaged`;
  - the connector starts with no tasks;
  - `admin.log` gets `service-dropped`, as `job-list-dropped`.
- **`admin.log`** also gets `service-added`, `service-edited`, `service-removed` and
  `service-done` (client, task name, counter at reset). `jobs.log` is unchanged.
- **Consequence: Reset wipes the tasks.** Reset (A19, `state_dir::empty`) deletes the state
  directory, and the tasks and counters with it. A reset connector is a new machine.

**MM4. Protocol: request, then pushes to that connection** (protocol 1, additive; criteria 1, 10,
11).
- **Why not push to every connection** (as `JobList` does)? Today's app watcher
  (`curvyo-connector-io/src/watch.rs`, `frames::decode`) treats an unknown `type` as
  `ClientError::Protocol`. That ends the connection, so an older app would loop on "lost" behind a
  newer connector on a Pi.
- **The rule.** A connection that sends `GetServiceTasks` gets the answer `ServiceTasks { tasks }`,
  and from then on gets `ServiceTasks` pushes on every change:
  - at a job's end;
  - on an edit or a Mark done by any client.
- **Older connector.** It answers `Error { UnknownType }`, which keeps the connection open (codec
  rule). The row then shows "Update the connector to keep maintenance tasks" (finding 4).
- **Owner messages:**
  - `AddServiceTask { name, interval }`;
  - `EditServiceTask { task_id, name, interval }`;
  - `RemoveServiceTask { task_id }`.
- **Any paired client:** `MarkServiceDone { task_id }`.
  - It resets the counter to 0 and sets `last_done`.
  - A second Mark done on a counter that is already 0 changes nothing and logs nothing.
- **Errors.** An unknown id is the new `ErrorCode::UnknownTask`. Only a client that sent a
  service message can get it, so older apps never see it. A member's edit is `OwnerRequired`. In maintenance mode every service message is `Maintenance`. In foreground mode
  every paired client acts as an owner.
- **Validation.** It is in core and used by both the connector and the editor's field marking
  (criterion 2). `curvyo-editor-wasm` already depends on `curvyo-connector-core`.
- **`due` is computed by the connector.** Each entry carries `due: bool`, so every client shows the
  same state. The TypeScript never recomputes it.
- **The 500-line rule.** `message.rs` is at 669 lines, over §5's ~500. The new payload types go into
  `service/wire.rs`, and only the enum arms go into `message.rs`. The PR states the count; a
  `technical-debt.md` entry for the existing size is added if none exists.
- **Goldens.** One per new message, plus `service_tasks_due`.
- **The host side.** The app's watcher (`watch.rs`) sends `GetServiceTasks` after the first
  `Status` and forwards the answers as a new `WatchEvent`. Owner edits go out as host commands,
  next to the job-list ones.

**MM5. What reaches whom** (spec Design "Nothing leaves the local network").
- The task list goes only to paired clients, as the job list does.
- Through the relay (ADR 0070) it rides the same end-to-end Noise channel as jobs. That is no new
  path and no new party: no account, no telemetry. So no ADR and no customer question.
- **The spec's sentence is wrong under ADR 0070.** Corrected wording: "never leaves the connector
  except to its paired clients".

**MM6. The badge** (criteria 7, 8, 14).
- **Today.** `connectorLink.ts` starts a watcher only when a reader appears (the Machine block of
  the open page).
- **Rule: live where watched, cached elsewhere.**
  - The badge counts due tasks from live `ServiceTasks` for every connector that is watched.
  - For the other paired machines it counts from the `curvyo.service-seen` cache, with
    "Last seen <date>".
  - Opening the Machines tab (or a machine row) starts a watcher for each paired machine in view
    and refreshes the cache.
- **Rejected: a standing watcher on every paired connector.** It holds a socket, or a relay
  channel, per machine for the whole app run, just for a badge.
- **Count per connector.** Tasks belong to the connector, which is the physical machine. Two
  profiles with the same connector fingerprint share one task list and count once in the badge
  (finding 1).

**MM7. Sync and collaboration.** There is no library or document sync.
- Every paired client sees the connector's single state.
- Concurrent edits are serialised by the hub, and the last write per task wins.
- Co-editors of a project see nothing of it unless they are paired to the connector.

## As built 2026-12-11

- There is no `rights.rs`: Add, Edit and Remove are `Kind::OwnerList` in `access.rs`.
- The tool-change hold is `State::Paused` (`zero.rs` `on_change_held`); nothing extra counts it
  out.
- Each call is answered with `ServiceTasks` to its sender and pushed to the subscribers.
- A bad name or interval is `Malformed`; names refuse control characters.
- Shown tenths round half up; due compares exact seconds.

## Slices 2 and 3 (architect, 2026-12-12)

For criteria 18 to 38 as the PO wrote them on 2026-12-12; built in one PR with `qg91` slices 2 to
4 and `bjx3` slices 2 to 4 (build order: `specs/qg91-machine-heads/adrs.md`, "Build order of the
PR", steps 3 and 4). No new crate, dependency, trait or numbered ADR; one dated amendment of ADR
0071 (2026-12-12). Still no project or record change. Numbers: `service.json` 1 to 2 (written
only when needed, MM10), `PROTOCOL_VERSION` stays 1 (MM11), `CONFIG_FORMAT` untouched here.

**The rule behind MM8 to MM11.** Neither the messages nor `service.json` refuse unknown keys (only
`ConnectorConfig` is `deny_unknown_fields`). A new field that changes the meaning of an old one
(a 30-day interval in a field an older build reads as tenths of an hour) is misread silently, not
refused. So every unit other than Job hours lives behind a **format number** (the file) or a
**request flag** (the wire), never behind an optional field alone.

**MM8. Units in core** (`curvyo-connector-core/src/service/unit.rs`; criteria 18 to 20, 29, 35).
- `ServiceUnit`: `job-hours`, `spindle-hours`, `days`, `cut-metres`, plus `#[serde(other)]
  Unknown` so a newer connector's unit never fails a decode (criterion 37: the app shows the task
  with "Update the app" and offers Mark done and delete only).
- **Interval per unit**, each a newtype with its range: `ServiceInterval` (tenths of an hour, 1 to
  1,000,000; both hour units), `DayCount(u16)` 1 to 3,650, `MetreCount(u32)` 1 to 1,000,000.
- **Counter per unit:** `RunSeconds` (both hour units), `CutMm(u64)` whole millimetres, and for
  Days nothing stored: the count is derived.
- **Days.** core has no time crate. -io passes `Now { unix_s: i64, text: String }` made from one
  `OffsetDateTime` (`text` is `log_time`'s RFC 3339). A Days task stores `since_s: i64` beside the
  existing `since` text, both set from the same `Now`. Count = `max(0, now.unix_s - since_s) /
  86,400` in whole days, so a clock that steps back shows 0, never below (criterion 20).
- **Due**, integers only: hours `counted_s >= tenths x 360`; metres `counted_mm >= m x 1,000`;
  days `days >= interval`.
- **Unit is fixed** at Add (criterion 18): `edit` changes name and interval; the interval must be
  of the task's unit.
- **One measure per run:** `RunMeasure { job_s, spindle_s, cut: Option<CutMm> }`; `add_run`
  gives each task its unit's part; Days tasks take nothing; `cut: None` marks the task
  `unmeasured` (MM14).

**MM9. History** (criteria 21 to 25, 36; Frage ckqt B).
- `history: Vec<Done>`, newest first, at most 10; `Done { at, counted, interval }`, both numbers
  in the task's unit step (seconds, days, millimetres; tenths, days, metres), so "9 Dec · 12.4 of
  10 h" needs the interval of that time. The entry's unit is the task's, which never changes, so
  it is not stored twice.
- Mark done on a counter of 0 (a Days task in its first 24 hours too) changes nothing and logs
  nothing. An eleventh entry drops the oldest. Delete takes the history with the task.
- Slice 1's `last_done` becomes the one entry, with the task's current interval (the only one
  known).

**MM10. `service.json` format 2, written only when needed** (criterion 24, the architect's
choice the PO left open).
- Format 2 = format 1 plus `unit` and `history` per task, `since_s` on Days tasks, and
  `interval`/`counted` in the unit's step; `last_done` is not written in 2.
- `StoredService::needed_format()`, as `ConnectorConfig::needed_format` (`specs/0173` NT4): **1**
  while every task is Job hours with at most one history entry whose interval equals the task's
  interval (written exactly as slice 1 writes it, `last_done` = that entry); else **2**.
- **Why (the downgrade answer).** A slice-1 connector already refuses any format but 1 (it keeps
  `service.json.damaged` and starts empty); that build is shipped and cannot change. The new
  build's only lever is which number it writes. Written-when-needed keeps a connector that uses
  only what slice 1 knew readable by the build before (a desktop app switched back to an older
  build reads its local connector's tasks); a file with Days, other units or a longer history is
  refused, never misread. Rejected: always 2 (every downgrade loses the tasks); format 1 with
  extra keys (a Days task would read as hours).
- Reads 1 and 2; 3 and above is `ServiceError::Format`, kept as damaged.
- Guide sentence (criterion 24): "Update the apps and the connector together. An older connector
  starts without tasks when Days, other units or a longer history were used; they stay in
  `service.json.damaged`."
- **Goldens** (`curvyo-connector-core/tests/fixtures/service/`): `service_v1.json` reads and is
  written back byte-identically (it fits 1); `service_v2.json` (a Days task, a Cut metres task, a
  Spindle hours task, a three-entry history) round-trips; `service_v1_then_days.json` is the v1
  file plus one Days task, written as 2.

**MM11. The wire: a request flag, protocol stays 1** (criteria 27, 37).
- **Why not 2:** the handshake needs equal versions; a 2 cuts every older app from every newer
  connector.
- Every service call gains `units: bool` (left out when false). `GetServiceTasks` becomes a
  struct variant `GetServiceTasks { units }`; the slice-1 golden `{"type":"GetServiceTasks"}`
  still decodes (pinned). An older connector ignores the extra key on its unit variant (serde's
  internally tagged unit visitor skips map entries); a test pins that with a copy of the slice-1
  enum shape. If that test fails, the flag becomes its own message `GetServiceTaskUnits` instead.
- A connection is **units-aware** once it sent a service call with `units: true`. To it, every
  answer and push is the units form:
  `ServiceTasks { units: true, tasks: [], unit_tasks: [UnitEntry] }` with
  `UnitEntry { task_id, name, unit, interval, counted, since, history, due, unmeasured }`
  (`counted` of a Days task is the derived day count; `unmeasured` left out when false).
- **To every other connection: the slice-1 form with Job hours tasks only** (`last_done` = newest
  entry); Days, Spindle hours and Cut metres tasks are left out, and the badge of an older app
  does not count them. That is the safe rule of criterion 27: an older app never shows a Days task
  as hours, it shows nothing of it. The PR states it.
- `AddServiceTask` units form: `{ name, unit, interval, units: true }`, **without**
  `interval_tenths`; an older connector requires `interval_tenths` and answers `Malformed`
  instead of creating a 30 h task. `interval_tenths` becomes optional (left out when absent), so
  slice-1 goldens stay byte-identical. `EditServiceTask` likewise: exactly one of
  `interval_tenths` (Job hours tasks only) and `interval`.
- **The new app sends `units: true` on every service call**, including the one-press calls on a
  fresh connection (Add, Edit, Remove, Mark done), so each answer is the units form. It reads
  `units` in the answer: absent means an older connector, and the Unit strip offers Job hours
  only (no new text; the PR names it). An older connector answers a units-form Add with
  `Error { Malformed }` and keeps the connection open (`codec.rs`).
- No new `ErrorCode`: a wrong interval or unit is `Malformed`.
- **Goldens** (`fixtures/messages/`): `get_service_tasks_units`, `add_service_task_days`,
  `service_tasks_units` (one task per unit, a history), `service_tasks_legacy_filtered` (the same
  tasks as an older app gets them).

**MM12. Days becoming due without an event** (criterion 20). The hub's existing 60 s tick (MM3)
also runs while idle: it computes the day counts with `Now` and pushes `ServiceTasks` to
subscribers when a count or `due` changed. The tick takes `Now` as an argument; the server's
timer passes the wall clock, tests pass their own (criterion 26).

**MM13. Spindle hours** (criteria 31, 32), `curvyo-connector-core/src/service/spindle.rs`.
- `SpindleClock`, beside `RunClock`: `line(text, at)` for each line the controller acknowledged
  (the spindle word `M3`/`M4`/`M5` and `S` through `gcode_words.rs`, as `modal.rs` reads them) and
  `observe(before, after, at)` for state changes. It counts while the state is `Running` and the
  spindle is on with S above 0; `Paused` (a feed hold or the tool-change hold, `State::Paused`
  as built) stops it.
- **Known offset:** an `ok` means "queued", so the clock runs ahead by the controller's buffer
  (seconds at most); the service guide says so.
- A laser job's `M4 S` also counts, but only Spindle hours tasks take the value and the app offers
  that unit on CNC machines only. Frame, Jog, Home, Go to point are not `Running` of a job.
  **To verify in the plan:** a probe runs outside `Running` of a `JobKind::Job`; if not, the
  clock excludes it.

**MM14. Cut metres** (criteria 33 to 35), `curvyo-connector-core/src/service/cut_length.rs`.
- `CutMeter` per dialect, fed with what the connector streams:
  - **HPGL** (`hpgl-serial`): `PU`/`PD`/`PA`/`PR` with coordinates; pen-down segment lengths.
  - **GP-GL** (`gpgl-usb`): `M` moves, `D` draws.
  - **G-code** (CutcutGo on GRBL): XY length of `G1` moves (and `G2`/`G3` by their I/J arc,
    R-form as the chord) while Z is below the Z of the job's first Z move (CutcutGo writes the
    tool-up line first, `write_cutcutgo.rs`). A job with no Z move is not measured.
- **Units.** Plotter units vary (GP-GL step 50 or 100 µm per cutter profile), and the connector
  cannot know them. `SubmitJob` gains `step_um: Option<u32>` (left out when none; an older
  connector ignores it): the editor sends 25 for HPGL (`write_hpgl::UNITS_PER_MM` 40) and the
  profile's GP-GL step. Without `step_um`, HPGL assumes 25 µm (the HPGL standard) and GP-GL is not
  measured: `unmeasured: true`, the row says "This job type is not measured" until the next
  measured job (criterion 34, Proposal).
- **What counts as done.** GRBL: acknowledged lines. HPGL and GP-GL have no per-command
  acknowledgement (64-byte chunks under XON/XOFF), so the meter counts commands written to the
  port; a stopped job over-counts by at most the device's buffer (criterion 33's guide sentence).
- **Arithmetic.** Segment lengths in µm as `f64`, summed into whole µm (`u64`); the counter adds
  whole millimetres at each checkpoint and keeps the sub-millimetre rest for the run. Tests
  compare with "0.1 % or 1 mm, whichever is larger" as the explicit tolerance (§5).
- **Goldens** (`fixtures/service/cut/`): a 100 x 100 mm square written by `curvyo-cutter-core`'s
  HPGL, GP-GL (both steps) and CutcutGo writers, each with its expected 400 mm; generated once and
  checked in.
- **Where in -io:** the GRBL streamer's acknowledgement handler and the HPGL and GP-GL controllers'
  chunk writers hand each line or command to the job's meters (held with the job state, pure
  counting); `RunClock`'s exits and the 60 s checkpoint read them.

**MM15. Families in the app** (criteria 28 to 30, 36, 37). `session/machines/service.rs` holds
the units per family as a const table (laser: Job hours, Days; CNC: Job hours, Spindle hours,
Days; plotter: Job hours, Cut metres, Days; embroidery: Days, with the line of Frage 1dyh B) and
the prepared tasks per family. The Maintenance section shows on every family's row that has a
paired connector, with slice 1's states. Embroidery stitches: nothing is built (Frage 1dyh).

**MM16. Tests.**
- core: units and ranges, due per unit, Days with a passed-in `Now` incl. a clock step back,
  history trim and the no-entry-at-zero case, `needed_format` table, the four file goldens, the
  message goldens and the legacy filter, `SpindleClock` with pause and tool-change hold, `CutMeter`
  per dialect against the goldens.
- -io: the idle tick with a given `Now`; fake-controller integration for a CNC job with a known
  spindle time and a pause; one plotter job per dialect, a stopped one; Frame and Jog measure
  nothing (criteria 31 to 34).
- No wall time anywhere (`CLAUDE.md` §5).

**MM17. Risks.** A Pi without a real-time clock counts Days wrong until NTP (guide). An older app
sees fewer tasks than a newer one on the same connector. Going back to an older connector after
using a slice-2 feature loses the tasks to `.damaged`.

## Slice order (slice 1, as written 2026-12-09)

1. **Slice 1, the first one the customer can try end to end** (criteria 1 to 15; one PR). The
   commits:
   - (a) core: `service/`, the messages, rights, goldens;
   - (b) `-io`: store, hub hooks, fake-controller integration test (criteria 4 to 6, 10, 11);
   - (c) frontend: Maintenance section, the pick of prepared tasks, badge, last-seen cache.

   To try it: the fake connector, a 1-minute task, a short job.
2. **Slice 2: Days and the last-10 history** (`service.json` format 2).
   - Days are judged by the connector's wall clock.
   - A Raspberry Pi without a real-time clock is wrong until NTP sets its time. The service guide
     says so.
3. **Slice 3: other units.**
   - Spindle hours: `modal.rs` already tracks the spindle word.
   - Stitches and cut metres: only for families the connector streams.

## Findings for the PO (each with its default)

1. **"A task belongs to one machine."** It belongs to the connector. Profiles that share one
   connector share its tasks. Default: as MM6.
2. **Frage ph9z is answered (customer, 2026-12-10).** Without a connector no machine is used, so
   there is no connector-less case and nothing is kept outside the connector.
3. **What counts.** Only `JobKind::Job` time in Running counts; Frame, Jog, Home and Go to point do
   not. Run from line counts. Default: as MM2.
4. **Criterion 1 lacks the older connector.** Proposed criterion: "given a connector that predates
   maintenance, the section says Update the connector to keep maintenance tasks". Default: add it.
5. **Reset wipes tasks and counters** (MM3). Default: accept and name it in the Reset confirm
   text.
