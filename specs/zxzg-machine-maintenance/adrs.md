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

## Slice order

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
