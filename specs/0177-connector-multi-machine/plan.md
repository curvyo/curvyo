# 0177 Connector with several machines: plan

Implementer, 2026-12-30. Updated 2026-12-31 with the customer's answers (criteria 58 to 62, MM17 to MM19). Follows `adrs.md` (MM1 to MM19, ADR r7rs) and `ux-notes.md`. One branch, one PR, the five commits
of MM16. No test needs hardware: the `fake` controller, the virtual doubles of `curvyo-connector-core` and
`target/machine-simulations` only. Tests of core logic are written first. No timing test reads wall time; back-off waits are
passed in.

## Affected crates/modules

`curvyo-connector-core`, `curvyo-connector-io`, `curvyo-connector-server` (start-up only), `curvyo-connector-ctl`,
`curvyo-app`, `curvyo-library-core` and the record files of `curvyo-laser-core`, `curvyo-cnc-core`, `curvyo-cutter-core`,
`curvyo-editor-wasm`, `frontend`. Not touched: `curvyo-sync-core`, `curvyo-sync-server`, `curvyo-document-core`
(`format_version` stays). No new crate, dependency or trait.

## Where `adrs.md` cannot be built as written

| # | `adrs.md` says | Problem | Built instead |
|---|---|---|---|
| D1 | MM15: `scope` and kind out of `message/mod.rs` in commit 1 | neither exists yet; the file is the one enum | commit 1 leaves it; `scope.rs` is new in commit 2 |
| D2 | MM15: `hub.rs` into `connector.rs` and `hub.rs` in commit 1 | `Hub` is public and `Inner` holds both scopes under one lock: that split changes types and locking, so it is no move | commit 1 moves `apply`/`route` and the refusal type into child modules; the `Connector`/`MachineHub` split is task 3.1 |
| D3 | MM15: per-machine state away from the connection in `connectorLink.ts`, `connectorText.ts`; new components from `MachinesTab.tsx`, `MachineBody.tsx` | `LinkEntry` mixes both, so the cut is a type change; tester tests read both `.ts` files by path (`H2`, `canonical`, the dialect guard) and a move would narrow them | cut with the type change in task 3.7; the components come with 3.8 and 4.3 |
| D4 | MM16: slice 1 is commit 3, the edits are commit 4 | criteria 14, 42, 45, 47 need Add, Rename, Remove and Reset at the connector; 19, 21, 41 need the read-only list and the pick | commit 3 builds the connector side (with its tests of 29, 30, 55) and the read-only UI; commit 4 the controls and the stopped-connector path |
| D5 | MM16 commit 2: the connector still runs one machine, `EditConfig` exists | Add would make a second one | in commit 2 `Add`, `Remove`, and a format 12 file with zero or two or more machines, are refused `InvalidConfig` (at the start: the connector does not start and says so); task 3.4 lifted that |
| D6 | MM4: nothing but the envelope decodes a `Message` in public | `Message` derives `Deserialize`; the type system cannot forbid `serde_json::from_str` elsewhere | the codec is the only decode function; a source test asserts no other crate deserializes `Message` from wire text |
| D7 | MM4: the envelope replaces the bare `encode`/`decode` | every message of the connector itself has no machine, and many callers send one | both stay: `encode` names no machine, `decode` refuses a frame that names one |
| D8 | MM14: the app reads its protocol number from a wasm export | the desktop list of connectors loads without wasm | one TypeScript constant (`connectorText.ts`), a test compares it with `handshake.rs` |
| D9 | MM5: a session follows a machine's events from its first `GetStatus` | the first owner has no machine to ask about before `ApplyConfig` | a session also follows after its own `ApplyConfig` |
| D10 | MM14: `logHeads` by machine id | one machine only in this commit | the app keeps one `jobs` head per link, taken from the machine's entry; keyed by id with the entry split (task 3.7) |

## Tasks

### Commit 1: `refactor(connector)`: splits, moves only

- [x] 1.1 core `config.rs` to `config/{mod,controller,tests}.rs` (MM15)
- [x] 1.2 io `hub.rs`: `hub/apply.rs`, `hub/refused.rs`, `machine_for` to `hub/link.rs` (MM15, D2)
- [x] 1.3 io `session.rs`: the waiters to `session/waits.rs` (MM15)
- [x] 1.4 app `connector.rs`: `connector_pairing.rs`, `connector_watch.rs`, tests files (MM15, `docs/technical-debt.md`)
- [x] 1.5 ctl `args.rs` to `args/{mod,line,machine,admin,values}.rs` (MM15)
- [x] 1.6 `docs/technical-debt.md`: the `connector.rs` entry goes, the counts are updated

Check: the tests that existed pass unchanged; fmt, clippy, nextest and doc of the four touched crates.

### Commit 2: `feat(curvyo-connector-core)!`: protocol 2, format 12, state folder (one machine)

- [x] 2.1 `machine_id.rs`, `config/{mod,legacy}.rs`: `ConnectorMachine`, format 12, read 1 to 11, no write without a change;
  `needed_format` goes; `ConfigError` names the machine (MM1 to MM3; criteria 1, 2, 3). Tests first in `tests/config_0177.rs`
- [x] 2.2 `codec.rs`, `scope.rs`, `message/machines.rs`, `handshake.rs`: envelope, `MessageKind` for `KNOWN_TYPES`, scope,
  protocol 2, `Machines`, `GetMachines`, `LogLines.log`, `Welcome` without controller (MM4, MM5; criteria 4, 5, 6, 17, 22,
  23). Tests first in `tests/scope_0177.rs`, `tests/envelope_0177.rs`
- [x] 2.3 `config/edit.rs`: `apply`, `ConfigEdit`, `ConfigApplied.added`, file matching by id then name (MM3, MM6; criteria
  29, 42, 54, 56 as pure rules). Tests first in `tests/edit_0177.rs`
- [x] 2.4 io `state_dir.rs`, `config_file.rs`: `machines/<id>/machine.json`, the one-time move, ids at the start (MM3, MM10;
  criteria 2, 14). Test `tests/state_dir_0177.rs` with a state folder of today. `curvyoctl log verify` reads `jobs.log` at
  the state root (`log_verify.rs`), so it reads `machines/<id>/jobs.log` from this commit on
- [x] 2.5 io session and hub, `client.rs`, `watch.rs`; app, `curvyoctl`, wasm `machine_room`, `machine_job.rs`,
  `cloudChannel.ts`, `connectorTransport.ts`, `connectorDiscover.ts`, `connectorText.ts`: speak protocol 2 (MM14; 17, 24)

Built as two commits: first 2.1, 2.3 and 2.4 (configuration and state folder, protocol unchanged), then 2.2 and 2.5
(protocol 2). Differences from `adrs.md` in the first: a `ConfigError` names the machine only when the file has several;
`backups/` is flat in the machine's folder as MM10 says, so the old `backups/<name>/` folders move as they are; a
Reset marks folders `kept` without telling `sole` from `named` and drops no `removed/` (task 3.4); `curvyoctl
get-config` prints the machine's `id`.

Check: full gate with frontend (wasm build, `tsc`, `npm test`, oxlint); `curvyo-connector-core` builds for
`wasm32-unknown-unknown`.

### Commit 3: `feat(curvyo-connector-io)`: several machines (slice 1)

- [x] 3.1 `connector.rs` and `hub.rs` (`Hub`, one machine): state split, lock order, supervisor per machine (MM7; criteria 1, 7,
  8, 9, 10, 12, 16, 38, 39). Test `tests/machines_0177.rs` with two `fake` and virtual controllers
- [x] 3.2 closing flag for connector-wide actions and per-machine edits; exit limit for all at once (MM6, MM7; 42, 43)
- [x] 3.3 `catch_unwind` around the three thread loops and at the two controller calls of the hub, stop bytes, back-off; the `Cargo.toml` comment (MM8; 11)
- [x] 3.4 `ports.rs`: `device_key` (core), claim table, stable names with a made-up device tree; `EditConfig` Add, Rename,
  Remove at the connector, `removed/<id>/`, unclaimed folders, Reset keeps records (MM9, MM10; 14, 15, 29, 30, 45, 47, 55)
- [x] 3.5 `MAX_CONNECTIONS` 32, the second-successor rule of `connector/credentials.rs` `login`, hook variable `CURVYO_MACHINE` (MM11, MM12; 39, 46)
- [x] 3.5b core `MachineKind` from the controller kind, `spindle` only for GRBL; `summary_of` and the words of the form use it;
  golden `enrol_failed_busy` (MM18, MM19 "change"; 22, 43)
- [x] 3.6 app and client: one opener for every command, dial gate per connector key, one pairing per connector, the machine
  named on every send, "Machine removed" and "No machine picked" as errors (MM12, MM13; 17, 21, 40, 41)
- [x] 3.7a `curvyo-library-core` `machine_id`, record formats laser 19, CNC 22, cutter 15 with goldens; the library steps that
  bind, take the only machine and clear the id; cloud channel, link store and log heads by id (MM13, MM14; 18, 20, 41, 44)
- [x] 3.7b frontend: `connectorLink.ts` split into connection and per-machine entry (D3)
- [x] 3.8 rows decided in core (`machine_list_view.rs`), `ConnectorsSection` list read-only, `StatePill`,
  `ConnectorMachinePick`, footer line and "Machine removed", `ConnectorPick` rows (UX 2, 5, 7; 19, 20, 21, 44)
- [x] 3.9 `docs/guides/connector.md` (folders, ports, cloud image), `connector-hooks.md`, `technical-debt.md`

Built in 3.7b to 3.9 (frontend of slice 1); `connectorEntry.ts` holds the entry types. Differences from the UX notes:

- A profile with no machine picked keeps the connector program's status and Start/Stop (they act on the connector); only
  the machine's rows are absent.
- The Machines group's M6 Name row and M7 Log level are only reordered here (Log level joins the connector's rows when
  the pick shows); the two-part form is 4.3.
- "Forget pairing" is hidden in the trust block of a connector with several profiles; the row's own Forget is slice 2.
- `EnrolFailed.busy` names reach `curvyoctl` only: the app has no enrol client that receives it.
- `docs/guides/connector-service-linux.md` and `connector-hooks.md` already described folders, ports and
  `CURVYO_MACHINE` (commit 3 Rust); `technical-debt.md` has no new entry.

Built before 3.1, 3.2 and 3.4 (independent of the split): 3.3, and of 3.5 the limit of 32 and the second
successor. Beyond MM8, a panic of
`Controller::advance` and `Controller::command` is caught inside the hub, so one on a session thread counts too; the link
thread gets the stop bytes through `exchange`.

Built in 3.1 and 3.2, with the differences from `adrs.md` MM7:

- `Connector` (`connector.rs`) holds the machines, the TLS identity, the cloud link and the exit; what the machines and
  the connector share (mode, codes, clients, sessions, admin log, terminal) is `Common` (`connector/common.rs`). The
  per-machine type keeps its name `Hub`: many tests drive it directly.
- Lock order: `Common::change` (one configuration change at a time), then the lock of at most one machine, then
  `Common::access` (codes, sessions, `clients.json`) and the locks of single values. MM7 says connector, then machine,
  and that a machine tells the connector after it released its lock; as built a machine writes `admin.log` and reads the
  mode under its own lock, because those are leaves that never take a machine's lock. No code holds two machines.
- Run next on a closed machine waits instead of being refused (`Inner::held_next`): it goes on when the machine is opened
  again, so a refused `Shutdown` or a change does not break the chain; when the connector ends it never starts.
- `closing` counts, so two connector-wide actions at once do not open what the other closed; `Shutdown`, `Reset` and a
  signal keep it, an enrolment ends it once the old room is left, a change of the configuration closes only the machines it changes.
- `Machines` waits at most 100 ms for a machine whose lock is held and then tells it as it was last.
- An input hook's client sees only the machine it jogs, so hook programs need no machine name.
- `RunningServer::local_start` (the terminal's Enter, foreground mode) works on a connector with one machine only.
- This repo's own client (`client::Connection`: app and `curvyoctl`) learns its machine only from a list of exactly one, so
  its login fails at a connector with several until 3.6, 3.7 and 5.1. The tests speak through a raw socket
  (`tests/common/raw_client.rs`).

Built in 3.4 and the rest of 3.5, with the differences from `adrs.md` MM6, MM9, MM10:

- `Connector::hubs` is a list that changes while it runs. An edit resolves every id first, closes the machines it stops
  or changes, asks them, stops their threads outside every lock, writes the file, then retires the removed hub: a late
  write of a connection that still follows it does not make its folder again. Each machine has its own set of threads.
- A machine holds the claim of its device between two attempts to connect, so a board that is off does not lose its port.
- Two names of one device are compared at every edit and at the start; a link in the way of a port that only appears later
  says "Used by <machine>".
- A Reset that stops after `connector.toml` is gone is finished at the next start (`machine_dir/kept.rs`), under the state lock.
- An unnamed folder of the foreground mode is taken by the first setup, as records at the root are.
- `EnrolFailed` has the optional field `busy`, the names of the machines with a job, sent only by a connector with several;
  an app that does not know it shows the text without names.
- Remove sends `end stopped` (then a safe value) to the machine's add-ons, as the connector's start does: one switched on by
  hand is no job, and no later start would end it. Outputs of the controller stay as they are, as at the connector's exit.
- An edit that only adds, renames or removes writes those lines and no `config-changed`.
- With several machines a terminal line about one begins with its name; with one they are as before.
- `local_setup.rs` (the stopped connector) took one machine only until task 4.1; a first setup still makes exactly one.

Built in 3.6 and 3.7a, with the differences from `adrs.md` MM12 to MM14:

- `curvyo-app` `connector_dial.rs`: every command, the watcher, rotate and setup open through one route; the gate is held
  from reading the record to storing the renewed one and released before the machine is picked. Stop and Pause pass it. A
  login that was overtaken reads the record again once.
- **Pairing records stay whole, one per profile** (the lead's decision, instead of `connector-key/<spki>` with pointers):
  `connector_shared.rs` copies the record of a profile on the same address, and a renewed, rotated or renamed one goes into
  every copy with the same token. A key that does not match gives no token away, as for any pairing. Forget removes the
  copies of that key, deleting a profile its own copy only. `connector-this-computer` is not touched.
- The machine id comes with each command from the page's library rows (`frontend/src/lib/connectorMachine.ts`, put on in
  `platform/host.ts` once for all commands), not from the record on disk, which lags behind a pick. A command without one is
  refused before anything is dialled.
- `connector_test` answers with the connector's machines even when the profile has none there; `status` is then empty and
  `machineError` says `noMachinePicked` or `machineRemoved`.
- The cloud channel is ready once every machine of the first list answered `GetStatus` (an `Error` counts as an answer).
  The row of an enrolled connector with several machines shows no job until task 3.8.
- The enrolment has no client in the app (only `curvyoctl` sends `Enrol`), so the names in `EnrolFailed.busy` are shown there.

Check: full gate; wasm32 builds of every touched `-core` crate; `connector-pi` cross-build if available; each new io test run
on the virtual doubles, then the matrix of `target/machine-simulations` for two machines at once.

### Commit 4: `feat(curvyo-app)`: list, add, rename, remove, two-part form (slice 2)

- [x] 4.1 `local_setup::edit_config` and `update_config` without a needless write (MM2, MM6; criteria 2, 29, 49, 53)
- [x] 4.2 app commands: edits over the network and on the stopped file, drafts per machine id (25 to 31, 49, 50, 52, 53)
- [x] 4.3 `ConnectorMachineList`, `MachineAddForm`, the form's two parts, `ControllerPick` "Used by", Forget pairing on the
  row, close check and Stop texts (UX 3, 4, 6, 7, 9; 26 to 28, 43, 48, 51, 54, 55)
- [x] 4.4 `docs/design-system.md` (UX 15)
- [x] 4.5 io `running.json`: written once the connector listens, deleted right after the lock and at an orderly exit; the app
  reads it only while the lock is held (MM17; 59)
- [x] 4.6 app: Apply on this computer: the lock decides between the file and `EditConfig`; `from` is what the form read, `to`
  changes only touched rows; `field_of` keeps a machine name with a space; the address of every profile moves to a changed
  Listen port at the next start (MM17, MM19; 50, 58, 59)
- [x] 4.7 wasm session "Add to my machines": the family's Blank machine, named and bound in one step (MM18; 61, 62)
- [x] 4.8 frontend for 4.5 to 4.7: Apply slot on both computers, "Applies at the next start" under three rows only, the
  button in the machine row, the Copy form leaves the desktop app (58 to 62)

Built in 4.1 and 4.5 to 4.7 (Rust and the library bindings of the page), with the differences from `adrs.md` MM6, MM17, MM18:

- Start writes an existing file by the same edits as an Apply (`SetupRead::edits` in core, `local_setup::edit_config` in io):
  the connector's rows and the profile's own machine. So Start works on a file with several machines and tells `admin.log`.
  `update_config` is left for a directory that has clients and no file.
- `edit_config` takes the edits as a function of the configuration with its ids, which only exist under the lock.
- A line for a change in the files ends with ` local file` in its detail, as the removal at a start does.
- The file takes an Apply only when the connector stopped after its form was read; the form of a stopped connector is a
  draft, as MM17 says.
- The only machine of a file of format 1 to 11, which names no id, is the profile's whatever id it holds (as `name_sole`).
- `edited_file` does not check locks and the fixed mark of an **added** machine as the running connector does; nothing adds
  one to a stopped file yet, so task 4.2 adds the check with its Add.
- `running.json` is not written in foreground mode; the app never starts one.
- `UnknownMachine` on an Apply is the answer `changed`, like `ConfigChanged`: the machine was removed since the form was read.
- "Add to my machines" needs no command for the pairing: the first command of the new profile takes the copy another
  profile on the same address has (`connector_shared::adopt`); a cloud room is bound with `bind_profile`. Whether a machine
  is bound already (criterion 61) is the row's question: task 4.8.
- After a start the page calls `follow_local_port` with the port and the machine ids of `LocalView` (task 4.8).

Check: full gate; ux review in the browser pane is the ux-engineer's (`ux-notes.md` section 16, one driver).

Built in 4.2 to 4.4 and 4.8, with the differences from `ux-notes.md`:

- A fixed machine's form shows no Name row once the pick stands (6.1 row 2): the built tests keep its text rows as they are.
- `EnrolFailed.busy` has no place in the app: only `curvyoctl` sends `Enrol`, and it prints the names.
- An enrolled connector's list is drawn from and edited over its address when this app has it that way (`enrolledList`), also
  while this computer's connector is stopped; otherwise the acts are greyed with "Use the local network for this".
- `connector_local_ports` is gone: `connector_local_devices` gives the ports with what is taken.
- Homing greys Apply with "The machine is moving" (ux-notes 6.2); `crx6` criterion 8 had "A job is running" for it.
- `MachinesTab.tsx` stays over 500 lines (699, 677 before): it holds the tab's one armed trash and open rows, which the
  Connectors section now shares.
- `connectorLaunch.ts` stays over 500 lines (601, 583 before): the values, texts and TOML of one form; the drafts and the
  "Used by" rule are modules of their own.
- Tester tests changed because the criteria changed: `acceptance_0169_launch` and `acceptance_0173_network` (`appliesAtNextStart` is
  gone, 59; the Copy form, 60), `acceptance_crx6_setup`, `acceptance_crx6_slice1_tester` and `crx6_slice4_find` (Apply's
  cause comes from the core as words, 58).

### Commit 5: `feat(curvyo-connector-ctl)`: `--machine`, discovery (slice 3)

- [x] 5.1 `--machine <name|id>`, `status` for all, refusals, `log verify` over every machine (the loop) (criteria 32, 33, 45, 56, 57)
- [x] 5.2 one mDNS record per connector, TXT unchanged (34 to 37)
- [x] 5.3 guides for `curvyoctl`; remove the `settings --machine` debt entry

Built in 5.1 to 5.3, with the differences from the dispatch and `adrs.md`:

- The commands about the connector, `log verify` and `get-config` among them, refuse `--machine` (criterion 32, MM16), so
  "on every command" is: each either takes it or says "takes no --machine". It stands before or after the command.
- `settings --machine` names the machine now; it named the connector before.
- Discovery needed no production change: one `Announcer` per connector, `proto` from `PROTOCOL_VERSION`. Tests only.
- `status` of all machines says "Waiting for a start" for a held start: the list does not name who asked.
- `ConnectorConfig::sole_machine_mut` is gone: `hook` and `fixed` change the entry of the picked machine's id.
- No tester test was edited.

Check: full gate.

### Merge of `origin/main` with `specs/0140` (frame loop, frame power; PR 797)

- `Welcome.frame` is `MachineSummary.frame`: the controller decides it, and nothing about a machine is told before the login
  (MM5). `welcome_frame.json` became `machines_frame.json`. A changed controller changes the entry, so the page reads the
  capability from the pushed list and no longer dials a test for it.
- `FrameKeep` and `FrameLoopEnd` are per machine in `scope.rs`. Slot, lease and holder are in the machine's `Hub`; the holder is
  read before the machine's lock, so a connection that holds no frame there closes without waiting for that machine.
- The app opens a loop as every command, through `connector_dial` with the machine id; a new pick ends the loop of the old machine.
- Laser record: 18 was taken by the frame power, so the machine id is **19**. Test `machine_id_0177::c18_*` with both.
- Test: io `machines_0177::a_frame_loop_on_a_leaves_b_untouched`.

### Commit: `fix(frontend)`: UX review in the running app

- **Close check:** `lib/localJobFollower.ts` holds a reader of its own on every running job of this computer from when the page
  first sees it until the connector says it is over, so the File tab in front loses none; the capture is therefore earlier than
  the close request. A lost connection is not "stopped"; an ended connector is. A job no tab ever saw is still not asked about.
- **Status of this computer's connector:** one store (`lib/localStatus.ts`), one question at a time. In the app a connection
  closed for the limit per address is dialled again; while the lock and `running.json` prove the port ours it counts as running.
- **Kind of the fake controller (deviates from MM18 and `specs/crx6` criterion 4):** `ControllerConfig::Fake` has the key
  `spindle`, left out when false. Format 12 is new with this story, so no number moves. Fixture `connector_v12_fake_mill.toml`.
  Such a machine takes spindle jobs and refuses laser jobs (io `machines_0177::a_fake_mill_takes_spindle_jobs`).
- **Open rows (M2):** a connector with one machine always starts closed.
- Tests: `frontend/tests/ux_review_0177.test.ts`; app `connector_local_tests::a_refused_place_is_no_other_program`; core
  `local_settings::tests::a_fake_controller_keeps_the_kind_the_owner_chose`. Focus (findings 4, 5) and layout are checked in the
  source or static markup only.

## Fixtures (criterion 23, MM16)

- New, core `tests/fixtures/messages/`: `get_machines`, `machines_two`, `machines_none`, `edit_config_{connector,add,set,
  rename,remove}`, `start_machine`, `status_machine`, `error_no_machine`, `error_machine_not_named`,
  `error_unknown_machine`, `config_applied_added`, `machines_{grbl,hpgl,formats,formats_config,controller}` (they
  replace `welcome_{grbl,hpgl,formats,formats_config}`); `start_machine` and `status_machine` are in
  `tests/fixtures/envelopes/` (a named frame is no bare message). `machines_two` and `status_machine` are read by an
  app test and a TypeScript test.
- New, io `tests/fixtures/config/`: `connector_v12_two_machines.toml`, `connector_v12_empty.toml`,
  `connector_v12_every_key.toml`; `tests/fixtures/state_v11/` (queue, chained `jobs.log`, both records, tasks).
- New: one profile record per family with a machine id.
- Changed: `hello`, `welcome*`, `config`, `apply_config`, `config_applied`, `log_lines`, core `fixtures/config/*.json`,
  `config_switch`, io `launch_0169/*.toml` (protocol 2, format 12). The other `connector_*.toml` stay byte for byte as read
  fixtures.

## Criterion to test

Planned names; the "Test" column is replaced by the real name when the test lands. 13 is removed from the spec.

| Crit. | Commit | Test (planned) |
|---|---|---|
| 1 | 2, 3 | core `config_0177::two_machines_parse_and_round_trip`; io `machines_0177::two_machines_listed_with_distinct_ids` |
| 2 | 2 | core `config_0177::old_formats_read_as_one_machine`; io `state_dir_0177::old_state_moves_and_id_is_stable` |
| 3 | 2 | core `config_0177::duplicate_name_or_id_is_refused` |
| 4 | 2, 4 | core `scope_0177::the_only_machine_is_the_default`; io `protocol_two_0177::a_stop_for_another_machine_is_unknown_and_the_job_goes_on`; frontend `machines_manage_0177.test.ts` "no machine offers Add machine" (commit 4) |
| 5 | 2 | core `scope_0177::unknown_machine_is_refused`; io `protocol_two_0177::a_stop_for_another_machine_is_unknown_and_the_job_goes_on` |
| 6 | 2 | core `scope_0177::every_kind_has_a_scope`, `the_log_messages_follow_their_log`, `one_decoder_0177::no_other_crate_deserializes_a_message` |
| 7 | 3 | io `machines_0177::two_jobs_run_at_once` |
| 8 | 3 | io `machines_0177::stop_of_a_leaves_b_running` |
| 9 | 3 | io `machines_0177::alarm_of_a_leaves_b` |
| 10 | 3 | io `machines_0177::lost_controller_of_a_leaves_b` |
| 11 | 3 | io `hub::failed::tests::c11_*`, `controller_link::tests::c11_*`, `hub::side_by_side_tests::c11_b_goes_on_when_the_controller_of_a_panics` and `a_machine_that_hangs_holds_up_nothing_of_the_other` |
| 12 | 3 | io `machines_0177::queue_log_and_continue_are_per_machine` |
| 14 | 2, 3 | io `machines_0177::queue_log_and_continue_are_per_machine`, `state_dir_0177::old_state_moves_and_id_is_stable`, `machine_set_0177::a_removed_machine_leaves_its_records_and_backups_and_the_head_of_its_log` |
| 15 | 3 | core `config_0177::two_machines_on_one_device_are_refused_by_name`; io `ports_0177::same_device_is_refused_and_names_are_stable`, `the_name_that_stays_follows_the_adapter` |
| 16 | 3 | io `machines_0177::one_pairing_drives_all_and_member_cannot_edit` |
| 17 | 2, 3 | core `envelope_0177::protocol_one_is_told_to_update`; io `protocol_two_0177::a_client_of_protocol_one_is_told_to_update_curvyo`; frontend `machines_wire_0177.test.ts` "an older connector is told apart at its Hello"; app `connector_machines_tests::old_connector_row`; io `client_machine_0177::c17_one_code_pairs_with_every_machine_of_the_connector`; frontend `machine_views_0177.test.ts` "c17 an enrolled connector that predates several machines says it needs an update" |
| 18 | 3 | per family `machine_id_0177::c18_*` with goldens; library-core `connection::tests`; io `client_machine_0177::c18_*`; wasm session `machines::connector_machine_tests`; `curvyo-document-core` `acceptance_0026_tester` (never in the project file) |
| 19 | 3 | core `machine_list_view::tests::c19_one_connector_with_its_machines`; `c41_the_pick_shows_only_when_there_is_something_to_choose`, `c43_the_sentences_name_the_machines`, `c11_the_down_controller_is_named_in_the_pill` |
| 20 | 3 | app `connector_dial::tests::c20_a_stop_passes_the_gate_and_stops_its_own_machine_only`, `c20_a_frame_goes_to_the_profiles_machine`; frontend `machine_views_0177.test.ts` "c20 a rebound profile shows nothing", "c20 c43 closing the app stops every running machine"; `machines_0177.test.ts` "c20 a Stop through the cloud names its profile's machine", "c20 every connector command of the page names the machine" |
| 21 | 3 | app `connector_dial::tests::c21_c41_a_profile_without_its_machine_sends_nothing`; frontend `machines_0177.test.ts` "c21 a watched machine that leaves the list ends as removed", "c17 c21 c41 the link store shows why"; `machine_views_0177.test.ts` "c21 c41 a removed or unpicked machine is said in the footer and greys Send" |
| 22 | 2, 3 | core `envelope_0177::machines_lists_every_machine_without_ports`; io `machines_0177::two_machines_listed_with_distinct_ids`, `the_list_says_which_machines_are_mills`; core `machine_kind::tests::c22_every_controller_kind_has_its_word_and_grbl_and_the_fake_ask_for_the_spindle` |
| 23 | 2 | io `config_file::tests::c23_the_machine_list_goldens_are_read_and_written_byte_for_byte`; core `envelope_0177::a_started_job_names_its_machine`, `machines_lists_every_machine_without_ports`; app `connector_machines_tests::c23_two_machines_and_the_status_of_one_are_read`; frontend `machines_wire_0177.test.ts` |
| 24 | all | CI wasm32 build of `curvyo-connector-core` |
| 25 | 4 | core `machine_list_controls::tests::c25_owner_member_cloud_and_browser_controls`; frontend `machines_manage_0177.test.ts` "c25 c52 a member gets neither Add, Rename nor Remove" |
| 26 | 4 | app `connector_machines_tests::c26_c53_the_list_is_edited_over_the_wire_and_then_in_the_file`; frontend `machines_manage_0177.test.ts` "c26 the new machine's name is free, or the profile's" |
| 27 | 4 | core `machine_list_controls::tests::c27_*`; app `connector_machines_tests::c53_the_only_machine_of_an_old_file_is_renamed_without_an_id`; frontend `machines_manage_0177.test.ts` "c27 rename keeps the id and refuses a taken name" |
| 28 | 4 | app `connector_machines_tests::c26_c53_*`; frontend `machines_manage_0177.test.ts` "c28 a second press removes" |
| 29 | 2, 3, 4 | core `edit_0177::busy_refuses_only_that_machine`; io `machine_set_0177::remove_is_refused_while_busy`, `local_edit_0177::c29_54_*`; core `machine_list_controls::tests::c29_*`, `c15_29_*`; app `connector_machines_tests::c29_a_job_that_began_between_the_presses_keeps_the_machine`; frontend `machines_manage_0177.test.ts` "c29 c54 a machine with a job keeps its trash greyed" |
| 30 | 3 | io `machine_set_0177::last_machine_removed_stays_configured`; frontend `machines_manage_0177.test.ts` "c4 c30 no machine offers Add machine" |
| 31 | 4 | app `connector_local_run::tests::c31_the_first_start_makes_one_machine_and_names_it` |
| 32 | 5 | ctl `machine_0177::c32_every_machine_command_takes_machine_and_none_guesses`, `c32_connector_and_offline_commands_refuse_machine`, `c32_stop_jobs_and_reset_speak_of_the_named_machine`, `c32_fixed_marks_the_named_machine_only`; `machine::tests::c32_*`, `args::selector::tests::c32_*` |
| 33 | 5 | ctl `status_all::tests::c33_status_prints_every_machine_of_the_list` (golden `status_all_machines.txt`), `machine_0177::c33_status_prints_all_machines_or_the_named_one` |
| 34 | 5 | io `announce_0177::on_linux::c34_c35_one_record_whatever_the_machines_and_nothing_about_them` |
| 35 | 5 | the same test as 34 |
| 36 | 5 | io `announce_0177::on_linux::c36_the_record_is_one_entry_and_the_login_lists_the_machines` |
| 37 | 5 | io `announce_0177::on_linux::c37_the_announce_switch_is_the_connectors` |
| 38 | 3 | io `hub::side_by_side_tests::service_tasks_count_per_machine` |
| 39 | 3 | io `machines_0177::records_do_not_cross` (table test: config, tools, settings, locks, points, tasks), `outputs_and_the_jog_device_belong_to_one_machine`, `edit_of_b_keeps_a_running` (Require Home, homing timeout) |
| 40 | 3 | app `connector_shared::tests::second_profile_needs_no_code`, `two_profiles_renew_one_token`; frontend `machine_views_0177.test.ts` "c18 c40 profiles of one connector are told apart by their machines"; frontend `machines_manage_0177.test.ts` "c40 Forget pairing says how many machines need a new code" |
| 41 | 3 | core `connector_address::tests::c41_*`; wasm session `machines::connector_machine_tests`; app `connector_dial::tests::c21_c41_*`; frontend `machines_0177.test.ts` "c21 c41", "c41 c44"; `machine_views_0177.test.ts` "c41 a pick starts the form over", "c43 the close check reads the list" |
| 42 | 2, 3 | core `edit_0177::busy_refuses_only_that_machine`; io `machines_0177::edit_of_b_keeps_a_running`, `machine_set_0177::a_machine_comes_gets_a_name_and_goes_beside_a_running_job`, `ports_0177::another_name_of_its_device_is_no_change_of_a_machine` |
| 43 | 3, 4 | io `machines_0177::no_start_between_check_and_connector_action`, `hub::side_by_side_tests::c43_a_closed_machine_takes_no_start_until_it_is_opened`, `c43_run_next_starts_nothing_on_a_closed_machine_and_goes_on_when_opened` |
| 44 | 3 | io `machine_set_0177::several_machines_are_named_where_a_line_is_about_one` (enrolment); frontend `machine_views_0177.test.ts` "c44 an enrolled connector with several machines gives one row per machine" |
| 45 | 3, 5 | io `machine_set_0177::a_removed_machine_leaves_its_records_and_backups_and_the_head_of_its_log`; ctl `log_verify::tests::c45_every_machines_job_log_is_reported`, `machine_0177::c56_the_file_carries_the_list_and_removing_is_no_tampering` |
| 46 | 3 | io `slots::tests::c46_the_last_of_32_places_is_kept_for_an_owner_and_nothing_open_is_closed`, `hardening_yccg_d1::d1_the_33rd_login_is_busy_and_the_32nd_place_is_an_owners`; `machines_0177::four_machines_and_two_apps_are_all_answered` |
| 47 | 3 | io `state_dir_0177::a_reset_keeps_the_records_and_hands_them_on`, `machine_set_0177::records_after_a_reset_go_to_the_machine_of_their_name`, `of_two_kept_machines_of_one_name_the_newer_goes_on` |
| 48 | 4 | core `machine_list_controls::tests::c48_the_form_has_two_parts_once_the_pick_shows`; frontend `machines_manage_0177.test.ts` "c15 c48 a port another machine uses" |
| 49 | 4 | app `connector_local_run::tests::c49_start_writes_the_connector_and_its_own_machine_only`, `c2_49_a_start_for_a_machine_whose_old_file_has_no_id_keeps_its_controller`; io `local_edit_0177::c2_49_no_change_keeps_the_bytes_and_a_held_lock_refuses`; every complete draft at one Start: task 4.2; app `connector_local_run::tests::c49_one_start_writes_every_complete_draft`; frontend `machines_manage_0177.test.ts` "c49 a Start writes every complete draft" |
| 50 | 2, 4 | core `edit_0177::a_stale_or_broken_edit_changes_nothing`; core `setup_edits::tests::c50_*`; app `connector_setup::tests::c50_*`, `connector_local_setup::tests::c50_a_removed_machine_refuses_the_whole_apply`; frontend `machines_manage_0177.test.ts` "c50 another pick keeps the connector's typed rows" |
| 51 | 4 | app `connector_setup::tests::c51_a_first_setup_makes_one_machine_with_the_profiles_name` |
| 52 | 4 | io `machines_0177::one_pairing_drives_all_and_member_cannot_edit`; app `connector_local_setup::tests::c52_an_app_that_is_not_paired_reads_text`; frontend `machines_manage_0177.test.ts` "c53 c52 this computer's stopped connector takes an edit" |
| 53 | 3, 4 | io `machine_set_0177::a_machine_comes_gets_a_name_and_goes_beside_a_running_job`; io `local_edit_0177::c53_a_stopped_connectors_list_is_edited_in_its_file_with_one_line_each`; app `connector_machines_tests::c26_c53_*`, `c53_*` |
| 54 | 2, 3 | core `edit_0177::fixed_machine_refuses_rename_and_remove`; io `machine_set_0177::a_fixed_machine_stays_and_another_may_come`, `local_edit_0177::c29_54_*`; frontend `machines_manage_0177.test.ts` "c29 c54"; app `machine_pane` locks tests `c54_the_lock_line_names_the_machine_of_several` |
| 55 | 3 | io `machine_set_0177::a_removed_machine_leaves_its_records_and_backups_and_the_head_of_its_log`, `an_unclaimed_folder_is_removed_at_the_start_and_its_id_is_refused`, `an_add_on_switched_on_by_hand_ends_with_its_machine` |
| 56 | 2, 3, 5 | core `edit_0177::file_entries_match_by_id_then_name`; io `machine_set_0177::a_whole_file_adds_and_removes`; ctl `machine_0177::c56_the_file_carries_the_list_and_removing_is_no_tampering` |
| 57 | 5 | ctl `machine_0177::c57_tools_apply_touches_one_machine` |
| 58 | 4 | app `connector_local_setup::tests::c58_*` (two virtual controllers: B's link opens once, A's job goes on; the lock decides the way); core `machine_list_controls::tests::c58_*`; frontend `machines_manage_0177.test.ts` "c58 the machine's cause greys Apply" |
| 59 | 4 | io `running_file_0177`; core `next_start`, `setup_edits::tests::c59_*`, `connector_address::tests::c59_*`; app `connector_local_run::tests::c59_*`; wasm session `machines::add_mine_tests::c59_*`; frontend `machines_manage_0177.test.ts` "c59 the addresses that move at a Start" |
| 60 | 4 | frontend `machines_manage_0177.test.ts` "c60 the Copy form is the browser's only" |
| 61 | 4 | wasm session `machines::add_mine_tests`; core `machine_list_controls::tests::c61_*`; frontend `machines_manage_0177.test.ts` "c61 Add to my machines shows only for a machine that is not mine" |
| 62 | 4 | wasm session `machines::add_mine_tests`; frontend `machines_manage_0177.test.ts` "c62 the machine made opens in the list" (source assertion) |

## Validation

Per commit as above; before a push the whole gate of `CLAUDE.md` §7. After commit 3 the demo of slice 1 by hand: two
`fake` machines, two jobs from the desktop app.
