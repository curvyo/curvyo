# 0177 Connector with several machines: architecture notes

Architect, 2026-12-30, on `story/connector-multi-machine` at `63a8a68d5`. The spec is
[specification.md](specification.md), the screens are in [ux-notes.md](ux-notes.md). The decision itself is ADR
[r7rs](../../docs/adr/r7rs-several-machines-on-one-connector.md); these notes (MM1 to MM19) are what the implementer needs
beside it. Everything here is **(Proposal)**. Read from the code, nothing was built or run.

**2026-12-31:** the customer accepted ADR r7rs (Frage n82s A) and answered f4j7 B, k684 A, 61rc A (as built), fy9f A (MM17)
and x3wg C (MM18). MM19 judges the deviations of `plan.md`; where it accepts one, MM19 wins over the text above it.

**Numbers:** `CONFIG_FORMAT` 12, `PROTOCOL_VERSION` 2, profile record formats laser 19, CNC 22, cutter 15 (from 18, 21,
14; laser 18 is the frame power of `specs/0140`, merged first). `format_version` is untouched. No new crate, dependency or trait.

## MM1. Names

`MachineId` (core, `machine_id.rs`), `ConnectorMachine` (one `[[machines]]` entry), `MachineSummary` (one entry of
`Machines`), `MachineHub` (io). `Machine` stays core's job state machine, `MachineConfig` stays x7wr's record.

Guards: §5 one responsibility per module.

## MM2. Config: one type, one writer

- `ConnectorConfig { format, name, owner, listen, log_level, advertise, machines: Vec<ConnectorMachine> }`.
- `ConnectorMachine { id: Option<MachineId>, name, require_home, fixed, controller, addons, locks, inputs }`.
- **Reading.** `config/legacy.rs` holds the flat struct of formats 1 to 11 and turns it into one machine named after the
  connector, with no id. That is the only place that knows the old shape.
- **Writing.** Always format 12. `needed_format` and `with_needed_format` go away, and so does the rule "the lowest format
  that holds the keys". The Copy form and `apply-config` write the same shape, without an id.
- **No change, no write.** Compare without `format`. `hub/setup.rs` already returns early; `local_setup::update_config`
  writes every time today and must skip the write too (criteria 2, 49).
- `ConfigError.field` gets the machine in front: `machines[Router].controller.baud`. The app shows the part after it.
- Add-on ids are unique per machine. Input ids are unique in the whole file, because the hook's client is `hook-<id>`.

Guards: §5 no speculative options (one writer, no second format); §6 core has no I/O.

## MM3. Where an id comes from

Each `machines/<id>/` holds a `machine.json` with the machine's name and kind, so the folder itself remembers the id.

| File or message | What happens |
|---|---|
| Formats 1 to 11 at the start | the machine is the only folder in `machines/`, else the one of its name, else a new id |
| Format 12 at the start, entry without an id | the folder of its name that no other entry claims, else a new id; the file is written back |
| First setup (maintenance mode) | ids in the file are ignored and new ones assigned, so `get-config`, Reset, `apply-config` works |
| Later `ApplyConfig`, entry with an id | must be in the current list, else `UnknownMachine` |
| Later `ApplyConfig`, entry without an id | the machine of the same name, else an Add. A file with one machine sent to a connector with one machine means that machine |
| Add, running or stopped | io makes a new id: the connector, or the app under the state lock (MM6) |
| Hand-written id that exists in `removed/` | the start is refused and names it |

Folders kept by a Reset (MM10) do not count in this table. Foreground mode has one machine and follows row 1.

Guards: §6 core has no randomness and no filesystem: io finds the folders and makes the ids, core gets both passed in.

## MM4. Envelope and scope

- `Envelope { machine: Option<MachineId>, message: Message }` in `codec.rs`. `encode` and `decode` take and give the
  envelope, and **nothing else decodes a `Message` in public**. Otherwise a leftover call would drop the id silently.
- Decode reads `type` and `machine` first and then the message from the same text. Encode writes `type`, then `machine`.
- `MessageKind` is a field-less enum that serde reads by the same names. `Message::kind()` is exhaustive, and
  `scope(&Message) -> Scope { Machine, Connector, Answer }` in `scope.rs` too. `Answer` is `Error` alone.
- `MessageKind` replaces `KNOWN_TYPES`. That list has 75 names and lacks about 25 kinds (`WriteSettings`, `Rotate`,
  `Enrol` and others), so a malformed one of these is answered `UnknownType` today.
- A per-connector message with `machine` is `Malformed`. The client refuses a machine event without one.
- `IoFrame` (pairing) is per connector, by its own exhaustive match.

Criterion 6 is then one table test over `scope`; a new kind does not compile without a row.

Guards: §5 one responsibility per module; the Definition of Done (a forgotten kind is a compile error, not a review find).

## MM5. New and changed messages

| Message | Content | Who |
|---|---|---|
| `GetMachines` | - | any paired client |
| `Machines` | `machines: Vec<MachineSummary>` | answer; after each login; when the list, a state or a whole percent changes, at most once a second |
| `EditConfig` | `edits: Vec<ConfigEdit>` | owner; refused in maintenance mode (there is no file to edit) and, like `ApplyConfig`, on a cloud channel |
| `ConfigApplied` | gains `added: Vec<{ id, name }>` | so Add can bind the profile |
| `EnrolFailed` | gains `busy`: the names of the machines with a job, only from a connector with several (MM19) | - |
| `Welcome` | loses `controller` and `formats`; `log_heads` keeps `admin` only | - |
| `LogLines` | gains `log: LogName`, because `scope` cannot tell the two logs apart without it | - |

- `MachineSummary`: `id`, `name`, `kind` (the key of `KINDS`), `spindle`, `fixed`, `controller`, `formats`, `jobs_head`,
  `state`, `alarm`, `detail`, `job` (`Progress`), `job_name`, `waiting` (jobs in the queue). This covers UX section 14.
  No port is in it; the owner's app reads devices from `GetConfig`.
- The first message after a login is now `Authenticated`, then `Machines`. A session follows a machine's events from its
  first `GetStatus` for it. So a watch gets one machine, and the cloud channel those it asks for.
- The kind word (Laser, Mill, Plotter), "Used by", and the other tables of UX section 11 are core functions.

Guards: §6 domain logic in core; ADR r7rs decision 3 (nothing about machines before the login).

## MM6. One edit function

`config/edit.rs`, pure: `apply(&ConnectorConfig, &[ConfigEdit]) -> Result<ConnectorConfig, EditRefused>`.

- `ConfigEdit`: `Connector { from, to }`, `Add { machine }`, `Set { id, from, to }`, `Rename { id, from, to }`,
  `Remove { id }`.
- `from` and `to` hold **only the form's fields**: name, log level, listen, advertise for the connector; controller and
  Require Home for a machine. Locks, add-ons, inputs and `fixed` cannot be touched by an edit, and so not lost.
- `from` differs from the current values: `ConfigChanged`, and nothing is written. The form reads again.
- The running connector uses it for `EditConfig`, and `local_setup::edit_config` for the stopped one. `ApplyConfig`
  becomes a list of edits by comparing the two files, plus the keys only `curvyoctl` may change (`xw54`, `crx6` C9).
- **Refusals are per machine.** Set and Remove are refused while that machine is busy; `refuse_while_busy` takes its
  state. Remove is also refused while jobs wait. Connector, Add and Rename are never refused for a running job.
- **No start slips in between.** Two machine locks are never held together, so Set, Remove and every machine that an
  `ApplyConfig` changes first get the closing flag of MM7. After the write or a refusal it is cleared.
- `fixed` freezes the machine's name and controller as `identity_change` does today, with `ConnectorMachine` in place of
  the config. The connector's name becomes free.
- Each Add, Rename and Remove writes `machine-added`, `machine-renamed` or `machine-removed` with id and name to
  `admin.log`. The removed line also carries the last head of that job log, so its absence is explained (criterion 45).
- **Who writes it.** The running connector, by the owner who asked, also on this computer (MM17). While the local connector
  is stopped, the app: a new
  `local_setup::edit_config(dir, edits, client_name)` does everything under the state lock and appends the line with the
  app's client name and the address `local file`, as `provision_owner` does for `configured`.
- **The stopped connector's edit does what the running one would.** Under the same lock it first finds the ids and moves
  old root state (MM3, MM10), makes the id of an added machine, so that the profile can be bound, and refuses a fixed
  machine and one with jobs waiting in its `jobs/list.json` (criterion 29).

Guards: §5 no second copy of a rule: hub, stopped file and `curvyoctl` share one function; §6 pure in core.

## MM7. Runtime

- `Connector` (today's `Hub` without the machine): mode, sessions, codes, clients, credentials, cloud, admin log,
  `machines: Vec<Arc<MachineHub>>`. `MachineHub`: everything per machine in today's `Inner`.
- Lock order is connector, then machine. Never two machine locks. A machine that must tell the connector something
  (admin line, end of the last job) does it after it released its own lock.
- One supervisor thread per machine. Stopping and joining a link takes seconds and must not hold up another machine.
  `check_window` and `announcer.sync` move to a connector thread.
- `ArmClock`, jog holder, waiters and `points` are per machine. A session keeps its waiters by machine id.
- `cloud/channels.rs` `priority()` calls the hub directly for Stop and Pause. It must use the envelope's machine.
- **Closing.** Each `MachineHub` has a `closing` flag. Shutdown, Reset, "cloud only", enrolment changes and exit set it on
  all machines first, then ask each one under its lock. `Start`, `ContinueJob`, `RestartFromLine` and run next check it
  under the machine's lock. A refusal clears it. Without the flag a job could start between the question and the act (R-MFG-013).
- Exit waits for all machines at once: one 6 s limit, not 6 s for each.

Guards: §5 no trait (`MachineHub` is one type); R-MFG-013, a started job completes.

## MM8. "Controller failed"

- `catch_unwind` around the loop in `controller_link`, `usb_link` and the fake's streamer. No profile sets
  `panic = "abort"`, and none may be added: a comment in the workspace `Cargo.toml` says why.
- **The stream lives outside the closure.** After a panic the wrapper sends the kind's stop once where it needs no answer
  (GRBL `0x18`, Smoothie Ctrl-X), then closes the port. Otherwise a constant-power laser would keep burning on the spot.
- The state is `NoController` with the detail "Controller failed". The job is recorded as after a lost link.
- The supervisor tries again after 1, 2, 4 up to 60 s, as for input hooks (2sak). Continue job is then offered as usual.

Guards: criterion 11; §5 `unsafe` stays out (no signal or abort handler).

## MM9. Ports and devices

- `device_key(&ControllerConfig) -> Option<DeviceKey>` in core: `Serial(name)`, `Net(host, port)`, `Usb(device)`; `None`
  for `fake`. Host names are compared without case. `gpgl-usb` without a `device` clashes with every other `gpgl-usb`.
- io resolves a serial name through its symlinks (`ports.rs`), when the port exists, and hands the result in.
- Just before opening, the link claims the resolved device in a table of the connector. A claimed device gives "Used by
  <machine>" for this machine only. The kernel helps: `serialport` opens a port exclusively.
- **Stable names (r7rs decision 6).** `ports::stable_name(dev, name)`: `by-id` when the USB device has a `serial`
  file in sysfs and no other connected adapter has the same vendor, product and serial; else
  `by-path`, else the name. It applies to a port that an edit changes. A port sent back unchanged is left alone, so an
  unchanged Apply writes nothing.
- **Once for an upgraded file:** the write that turns an older file into format 12 also gives its port a stable name when
  the adapter is plugged in. Otherwise the first machine keeps `/dev/ttyUSB0`, and adding a second one creates the swap.
- **A new name for the same device is no change of the machine.** It neither restarts the link nor counts as busy or
  `fixed`. The running link keeps the port name it was opened with as its key (`serial_port` in `hub/link.rs`), so no guard
  takes it for stale. Otherwise adding B would cut A's job (criterion 42).
- `ListPorts` adds the `by-path` names that have no usable `by-id` name.
- A GRBL board has no identity of its own to compare on connect, so that check was not chosen.

Guards: §6 no I/O in core: core compares names, io reads `/dev` and sysfs.

## MM10. State directory

```
connector.toml  lock  running.json  <identity>  clients.json  admin.log  cloud/
machines/<id>/  machine.json  jobs/  jobs.log  service.json  machine-config.json  tool-table.json  backups/  linuxcnc/
removed/<id>/   machine.json  machine-config.json  tool-table.json
```

- **Move, once.** Under the state lock, before anything is opened: write `machines/<id>/machine.json`, then rename each
  known file (with its `.damaged` copy) that is still at the root and not yet in the folder, sync. It can stop anywhere
  and run again. A rename keeps the hash chain of `jobs.log`.
- `controller_of` gets the machine's folder. New backups go into `backups/` directly, not into a folder by machine name;
  a rename would otherwise split them.
- **Remove (criterion 55):** set `closing`, stop the link, write `connector.toml`, append the `admin.log` line, move
  `machine.json`, the two records and `backups/` to `removed/<id>/`, delete the rest of the folder: queue, job log, tasks.
- **An unclaimed folder at the start** (no entry names it, no Reset kept it) is a Remove that did not finish, or a machine
  dropped by hand from the file, which means the same (criterion 56). The connector finishes it with the same steps. It
  writes the `admin.log` line, address `local file`, only when the log has none for that id. A file that does not parse
  refuses the start before this step, so nothing is deleted because of a typing error in the TOML.
- **Reset:** mark each `machine.json` as kept, then delete `connector.toml`, then all but `machine.json` and the two records
  of each machine, and `removed/`. The mark is `sole` when the connector had one machine and no kept folder, else `named`.
  Folders still kept from an earlier Reset stay `named`. Records at the root without a `connector.toml` count as `sole`.
- **Taking kept records (criterion 47).** The first setup after the Reset takes a `sole` folder whatever the name; with
  several machines in that setup, the one of its name, else the first. A `named` folder is taken only by a machine of
  that name, then or later. So a new "Cutter" never gets the router's heights. The records move to the new id's folder.
  Of two kept folders with one name the newer is taken, and the records of the older go to `removed/`. `removed/` is never read.

`running.json` is new on 2026-12-31 (MM17).

Guards: §6 paths and files only in io; Frage 2xpa B and f4j7 B.

## MM11. Hooks

- Input hooks and add-on hooks get `CURVYO_MACHINE` with the id. The contract allows new variables (gy9m decision 7).
- A hook's client sees only the machine it jogs, so its messages need no machine name (as built, MM19). An armed dial at
  the mill never moves the laser.

Guards: ADR 2sak (a hook has no more rights than a client); criterion 39.

## MM12. Connections and tokens in the app

- `MAX_CONNECTIONS` becomes 32; the last stays an owner's. Four watches from two apps already use up the 8.
- `UNAUTHENTICATED_PER_ADDRESS` stays 2 (`yccg` criterion 78). Four profiles that dial at once would hit it.
- **One dial at a time per connector.** `connector_token::open_record` takes a gate by connector key: read the record,
  connect, log in, store the renewed token, let go.
- **Stop and Pause do not wait at the gate.** They dial at once in the second free place. Otherwise a Stop for A would wait
  for B's connect timeout.
- **The token race is closed at the connector.** `Clients::set_next` keeps one successor, so a second login with the old
  token replaces the first one's, and the app may store the dead one. `hub/credentials.rs` `login` therefore gives no
  second successor while an unused one is younger than 60 s.
- A dial refused for the limit per address is tried again after 200 ms, up to the connect timeout: a second app or a hook
  may share the address.
- **Pairing records.** `connector-key/<spki>` holds the record, `connector/<profile_id>` only the key. An old full record
  is turned into both when it is read. The last profile that points at a key takes the record with it.
- `connector-this-computer` (PR 792) is unchanged and keeps its own path.

Guards: §5 no speculative option (no multiplexing in the app); `yccg` criteria 78 and 80.

## MM13. The profile's machine id

- `curvyo-library-core::Connection` gains `machine_id: Option<String>`, at most 36 characters of `[0-9a-f-]`. The crate
  does not know the connector's type, and `-core` crates of the families read it as opaque text.
- It is written by the three record files, each by its own version rule; an id in an older format is damage, as for the
  fields before it.
- **It never reaches the project file.** The copy type of ADR 0039 has no connection field (Frage 123 A). The acceptance
  test of `0026` that pins this gets the new field.
- **Taking the only machine by itself (criterion 41).** When a `Machines` list with one machine arrives and no profile of
  this app holds an id for that connector (same address or room), the id is written at once into **every** profile on it.
  So two profiles that shared the connector before both go on, whichever connects first.
- In every other case a profile without an id gets the pick (criterion 49): the only machine is held by another profile, or
  the connector has several machines or none. An id of a removed machine counts as held.
- A changed address or another cloud room clears the id; the two rules above then decide. Duplicating a profile copies it.
- **The app always names the machine.** A profile without an id sends no request about a machine, although the connector
  would take one (criterion 4). That default is for `curvyoctl`.
- Pairing again keeps the id (UX section 9). Only when the connector's key is new and its list lacks the id is it cleared:
  that connector was reset.
- "Machine removed" is shown only for an id that a received `Machines` list lacks.
- `useWorkbenches` and `connector_send` read the id from the library record, never from the page.

Guards: ADR 0039 decision 2; §6 `format_version` is not bumped by a story.

## MM14. Cloud path

No file of `curvyo-sync-core` or `curvyo-sync-server` changes. To do on the two ends:
- `curvyo-editor-wasm/src/machine_room/mod.rs`: `Hello` with protocol 2 and the envelope for every message it builds.
- `machine_job.rs`, `cloudChannel.ts`, `connectorTransport.ts` (`createCloudTransport`): the machine id on each message,
  and events handed on by id. One channel still serves all profiles of the room.
- `connectorLogHeads.ts`: the heads of job logs by machine id. An id that the list lacks is dropped, not reported.
  A head stored before this change goes to the only machine; with several it is dropped.
- The devices list keeps `bind_profile(profile, room)`; its format does not change.
- The protocol number is written twice in TypeScript (`connectorText.ts`, `connectorDiscover.ts`). Both read the wasm
  export afterwards.

`yccg-cloud` criterion 85 then holds. What changes for the operator: the cloud's web app has to be deployed again.

Guards: the order not to touch the server; ADR m3wr (the relay reads nothing).

## MM15. Modules to split first

Over the ~500 lines of §5 and growing here. Commit 1 only moves code.

| File (lines) | Cut |
|---|---|
| `connector-core/src/config.rs` (1,040) | `config/{mod,controller,legacy,edit}.rs` (the last two are new in commit 2) |
| `connector-core/src/message/mod.rs` (915) | the scope and kind go to `scope.rs`; the enum stays whole |
| `connector-io/src/hub.rs` (736) | `connector.rs` and `hub.rs` (the machine), without a second instance yet |
| `connector-io/src/session.rs` (798) | the waiters into `session/waits.rs` |
| `curvyo-app/src/connector.rs` (1,205) | pairing, watch and tests, as `docs/technical-debt.md` names them |
| `connector-ctl/src/args.rs` (637) | one file per command group |
| `frontend/src/lib/connectorLink.ts` (682), `connectorText.ts` (757) | per-machine state away from the connection |
| `MachinesTab.tsx` (677), `MachineBody.tsx` (669) | UX section 11's new components |

Guards: §5 modules over ~500 lines are split.

## MM16. Commits and fixtures

Each leaves the gate green. The rule of criterion 4 (one machine is the default) makes that possible: callers that do not
name a machine yet still work.

1. `refactor(connector)`: the splits of MM15. No behaviour changes.
2. `feat(curvyo-connector-core)!`: protocol 2 and format 12 with the envelope, `scope`, `Machines`, the edit function and
   the state move. The connector still runs exactly one machine, and app, `curvyoctl`, wasm and frontend speak protocol 2.
3. `feat(curvyo-connector-io)`: several machines at once, isolation, ports, closing, connections; profile binding in app
   and cloud (slice 1, criteria 1 to 24, 38 to 47).
4. `feat(curvyo-app)`: list, add, rename, remove, the two-part form, Apply on this computer and Add to my machines (slice 2,
   criteria 25 to 31, 48 to 55, 58 to 62), with `running.json` in `-io`.
5. `feat(curvyo-connector-ctl)`: `--machine`, discovery (slice 3, criteria 32 to 37, 56, 57). `log verify` takes no
   `--machine`: it checks `admin.log` and the job log of every machine.

Docs go with the commit that makes them true: `docs/guides/connector.md` (file format, folders, ports, the cloud image)
with 2 and 3, `docs/guides/connector-hooks.md` with 3, `docs/design-system.md` (UX section 15) with 4, the `curvyoctl` part
of the guides with 5. The debt entries on `connector.rs` and on `settings --machine` are removed with 1 and 5.

**New golden files**
- core `tests/fixtures/messages/`: `get_machines`, `machines_two`, `machines_none`, `edit_config` (one per edit),
  `start_machine` and `status_machine` (with `machine`), `error_no_machine`, `error_machine_not_named`,
  `error_unknown_machine`. The app side and the TypeScript tests read `machines_two` and `status_machine` (criterion 23).
- io `tests/fixtures/config/`: `connector_v12_two_machines.toml`, `connector_v12_empty.toml`,
  `connector_v12_every_key.toml`.
- io: a state folder of today, with queue, chained `jobs.log`, both records and tasks (criterion 2).
- One profile record per family with a machine id.

**Changed**
- Existing `connector_*.toml` stay byte for byte as **read** fixtures; tests that wrote them back now expect format 12.
  `controller_kind_guard.rs` asks for each kind in format 12.
- `hello.json`, `welcome*.json`, `config.json`, `apply_config.json`, `config_applied.json`, and core's
  `fixtures/config/*.json` and `config_switch`: protocol 2 and the new shape. `launch_0169/*.toml`: format 12.
- Other message fixtures stay as they are: without `machine` they are still valid. `log_lines.json` gains the log.

Guards: §5 golden files; §8 one to five self-contained commits.

## MM17. A change on this computer (Frage fy9f A, 2026-12-31; criteria 58 to 60)

**The state lock decides the way, never the probe.** `local_setup::edit_config` tries the lock itself:

| Lock | Way |
|---|---|
| free: stopped | the app changes `connector.toml` under the lock. The list's Add, Rename and Remove write at once; the form is a draft that Start writes |
| held: running | `EditConfig` to `127.0.0.1` with the owner record `connector-this-computer`: the same read, Apply and refusals as for another computer. If nothing answers, the Apply fails and nothing is written |

- **The app never writes the file beside a running connector.** The connector holds its configuration in memory and would
  overwrite the change with its next own write.
- An app that is not owner of the running connector gets the read-only form (criterion 52), although it could write the file.
- One Apply is one `EditConfig`: `Connector` when one of its rows changed, `Set` when one of the bound machine's did. Only
  `Set` waits for a job (`ConfigEdit::disturbs`), and that is also the rule for greying Apply.
- **`from` is what the connector sent when the form was read.** The page hands it back with Apply. Today `apply()` in
  `connector_setup.rs` reads `GetConfig` at the press; with that as `from`, another person's change would never be noticed
  (criterion 50). This holds for another computer too.
- **`to` changes only the rows the maker touched.** `LocalSettings::apply` writes `listen` every time. A file without `listen`,
  or with the address of one network card, would change without a press.

**When a key counts** (as `connector/edit.rs` and `announce.rs` do it today):

| Key | While the connector runs |
|---|---|
| connector name, log level | at once, never refused for a job. The name in the network announcement follows at the next start |
| `listen` (Listen port, Reachable), `advertise` (Announce) | written at once, counts from the next start |
| controller: kind, port or host, baud, Laser or Mill, homing timeout | at once; only this machine's link starts again; refused while this machine is busy |
| Require Home | at once, no new link; refused while this machine is busy |

**The port in use is not the port in the file.** The app reads the port from `connector.toml` (`status` in
`connector_local_run.rs`, `is_ours` in `connector_own.rs`). After a live change of Listen port it would show "Not running",
could not send Stop and would not find its own pairing. So:

- The connector writes `running.json`, `{ "listen": "<bound address>", "advertise": <bool> }`, once it listens, and again when
  the first setup changes the announcement. It deletes an old one right after it took the lock, so none is left from a crash,
  and its own at an orderly exit. A failed write is a terminal line.
- It is valid **only while the lock is held**. Without it, or when it cannot be read, the app takes the values of
  `connector.toml`.
- Status, Stop, Apply and `is_ours` use this port. The three rows show "Applies at the next start" while the file differs from
  `running.json`, also after the app was restarted or `curvyoctl` made the change. Compared are the address and port that
  result: a file without `listen` means the default address.
- After that next start the app moves the address of **every** profile on this connector to the new port: a loopback address
  with a machine id of its list, or with the old port when this app made the change. The machine id stays (exception to MM13,
  "a changed address clears the id"). Until then the addresses keep the port in use.
- Rejected: reading `output.log` (the line is missing at log level `warn`), remembering the port in the app (the connector
  outlives it), writing it into `lock` (not readable on Windows while held).

Guards: §5 one edit function and one Apply path; ADR 0107 decision 5 (the app makes nobody an owner). No wire change.

## MM18. "Add to my machines" (Frage x3wg C, 2026-12-31; criteria 61, 62)

App side only: no message is new, and the connector is sent and writes nothing. One library step ("Add machine", undoable)
stores one new profile record of the family:

| Field | Value |
|---|---|
| id, modified | new |
| everything of the family | its Blank machine (`blank-laser`, `blank-cnc`, `blank-plotter`) |
| name | the machine's, cut and numbered as criterion 62 says; a later rename at the connector does not change it |
| `connection.connector_address` | as the app reaches the connector: `127.0.0.1:<port in use>` for this computer, else copied from a profile on it; empty for one bound by its room, as the Connector pick leaves it (`MachineBody.tsx` asks for the room first) |
| `connection.machine_id` | the machine's id, **in the same step**: a profile without it for a moment would fall under criterion 41 |
| `connection.controller_port`, `baud_rate` | defaults: `Machines` names no port, and they are not read for this binding |

- **Outside the record:** the pointer `connector/<profile_id>` to the pairing (MM12), or `bind_profile(profile, room)` for the
  cloud. Neither for this computer's connector.
- **Family from the controller kind first.** `hpgl-serial` and `gpgl-usb` are a cutter; `linuxcnc-rsh`, `smoothie-serial`,
  `smoothie-tcp` and `duet-http` a CNC mill; `grbl-serial` and `grbl-tcp` a CNC mill with `spindle`, else a laser; `fake` with
  `spindle` a CNC mill, else a laser (UX review 2026-12-31: it stands for either, and the kind the owner chose is kept). It is the core function of the kind word (MM5). `spindle` alone would make a LinuxCNC mill a laser.
- **Where:** beside `add_machine` in the editor-wasm session, so desktop and browser share it: `new_own_machine`, then the
  connection, then `store_machine`.
- **"Already bound"** compares the connector by its key, this computer or the room, and the machine id, never the address text.
- Work area, tools and heights are not taken over. They come with the connection as for every profile.

Guards: §6 domain logic in core; ADR 0039 decision 2 (nothing of it enters the project file).

## MM19. Build notes accepted 2026-12-31

From `plan.md`, by reading the code; nothing was run. **Accepted** unless the line says **change**.

| Note | Verdict |
|---|---|
| D1, D2, D3 | Accepted: a split that changes types is no move |
| D4 | Accepted: the connector side with commit 3, the controls with commit 4 |
| D5 | Accepted, over since task 3.4 |
| D6 | Accepted: the source test does what the type system cannot |
| D7 | Accepted: `decode` refuses a frame that names a machine, so no id is lost silently |
| D8 | Accepted: one constant in TypeScript, compared by a test |
| D9 | Accepted |
| D10 | Accepted until task 3.7 |
| 2: `ConfigError` names the machine only among several | Accepted. Task 4.2: `field_of` in `connector_setup.rs` drops a field with a space, so `machines[Pi mill].controller.port` would mark no row |
| 2: old `backups/<name>/` folders move as they are; `get-config` prints the id | Accepted |
| 2: Reset without `sole` and `named` | Accepted, over since task 3.4 |
| 3.3: a panic in `advance` and `command` is caught inside the hub | Accepted: it also covers session threads |
| 3.1: `Common` for the shared part, the machine type stays `Hub` | Accepted; read `MachineHub` as `Hub` in MM1 and MM7 |
| 3.1: lock order `change`, one machine, `access`, single values; `admin.log` written under the machine's lock | Accepted, replaces MM7: the inner locks never take a machine's. One coupling stays: `chained_log::HEADS` is one lock for all logs, so a disk that hangs on A's line can hold B. The lines are not synced, and B's own log is on the same disk |
| 3.2: Run next waits on a closed machine | Accepted: after a controller change the held start finds a new machine that is not `Done` and does nothing; after a change of Require Home it starts under the new rule (`Machine::start` asks) |
| 3.2: `closing` counts; Shutdown, Reset and a signal keep it | Accepted |
| 3.1: `Machines` waits 100 ms for a machine, then tells it as it was last | Accepted: the first summary is made with the hub, so there always is one |
| 3.1: a hook's client sees only its machine | Accepted, replaces MM11's second point |
| 3.1: `local_start` with one machine only | Accepted: foreground mode has one |
| 3.1, 3.4: `local_setup.rs` and the client take one machine only | Accepted until 4.1, and 3.6, 3.7 and 5.1. Not at the merge |
| 3.4: order of an edit (ids, close, ask, stop, write, retire) | Accepted: the write stands before anything is deleted |
| 3.4: a machine keeps the claim of its device between two attempts | Accepted. So two machines trade ports only in one edit list, or over a third port |
| 3.4: names of one device compared at an edit and at the start, "Used by" for a port that appears later | Accepted |
| 3.4: a Reset that stopped is finished at the next start | Accepted: under the lock, only with `connector.toml` gone |
| 3.4: the first setup takes the unnamed folder of foreground mode | Accepted |
| 3.4: `EnrolFailed.busy` | Accepted, now in MM5. **Change:** a golden file with `busy`; `enrol_failed.json` has none (MM16) |
| 3.4: Remove ends the add-ons, controller outputs stay as at the exit | Accepted |
| 3.4: no `config-changed` beside the machine lines; terminal lines begin with the name | Accepted |
| 3.5: 32 connections, no second successor within 60 s | Accepted, as MM12 |
| Not in the plan: `MachineSummary.spindle` | **Change:** `summary_of` in `hub/machines.rs` reads the key `spindle` of the controller. LinuxCNC, Smoothieware and Duet have none and report `false`, although their jobs run as spindle jobs. Take it from the core function of MM18 |
