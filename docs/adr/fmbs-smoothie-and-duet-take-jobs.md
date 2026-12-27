# ADR fmbs: Smoothieware and Duet take jobs: streamed lines and a file run

**Status:** Proposed (architect, 2026-12-27). The order is the customer's (Frage 8dpk, 2026-12-13: GRBL family, then
LinuxCNC, then Smoothie, then Duet). Every other part is **(Proposal)**. Not `needs-customer`: no platform, format,
persistence or account question; the project's `format_version`, the machine config format (2), the canonical versions
(`[1, 2]`) and `connector.toml`'s `CONFIG_FORMAT` (11) stay. Spec
[`bkdk`](../../specs/bkdk-canonical-machine-interface/specification.md) slice 3 (S3j-C1 to S3j-C16), feature note C29 in
its `adrs.md`. This ADR amends:
- [xc9v](xc9v-smoothie-and-duet-settings-sources.md) decision 6 ("no motion in 10b or 10c") and its HTTP note;
- [3vpj](3vpj-canonical-jobs-in-the-connector.md) decision 8 (two more readers) and decision 9's pattern (a second file run);
- [g155](g155-machine-formats-core-in-its-own-repository.md): two `Family` arms and two `Dialect` functions of the public API;
- [e7py](e7py-open-connector-protocol.md): no message and no field; two new values in existing lists: `ControllerInfo.dialect_keys` gains
  `mill-smoothie` and `mill-duet`, and `Status.wait` gains `"draining"` (`Wait::Draining`, decision 5 and 6; additive, an older reader decodes it as
  `Wait::Other` through `#[serde(other)]`; golden `status_running_draining.json`).

## Context

Facts read in the code on 2026-12-27 (branch `story/bkdk-slices-2-to-5`):
- `SmoothieController` (`curvyo-connector-io/src/smoothie/`) and `DuetController` (`duet/`) answer `stop_only()` and not
  `takes_jobs()`. Their Stop is `M112` (`console::STOP`; `duet/http.rs` `stop_request`, `Connection: close`).
- `hub/stop_only.rs` lets a `takes_jobs()` controller's job messages through. `abort_for_held_job` sends
  `ControllerCommand::Stop` to it, and that call cannot be told from a Stop with no job.
- `Family` (`machine-formats-core/src/gcode/canonical/translate.rs`) is `Grbl | GrblHal | LinuxCnc`. Nine
  `== Family::LinuxCnc` checks in `curvyo-connector-core` decide the words, the reader, the entry, home and travel.
- The modal reader (`modal.rs`, `Reader::{Grbl, LinuxCnc}`) refuses `M600`, `M226` and `M453`. It reads `G4 S3`'s `S` as
  power and `G4 P` as seconds. `restart::mill_entry` writes `M9` and `G4 P<seconds>`.
- `hub.rs` gives only the `Linuxcnc` choice `.speaking(...).of_family(...)`.
- `tcp_link.rs` already turns a read of 0 bytes on a TCP stream into `ConnectionAborted` for every TCP endpoint. What the
  Duet needs on top is that `controller_link` does not make a close a lost link (`Controller::board_closed`).
- The dialect `Rules` (dwell unit, coolant words, preamble) are `pub(crate)` in the formats crate.
- `curvyo-connector-core` already depends on `serde_json`.

**Sources, each fetched on 2026-12-27; every word below stays unverified against real firmware.**
- smoothieware.org, *Supported G-codes*: `M600` suspends "after queued moves finish", `M601` resumes. `M112` halts and
  aborts file playback. `M999` clears the halt ("Position lost - must re-home"). `G4` takes "S or P, in grbl mode P is
  float seconds".
- smoothieware.org, *Console commands*: `?` returns `<Idle|MPos:...|WPos:...|F:...>`. "SmoothieV2 also recognizes the
  real-time `!` feed-hold and `~` cycle-start". Ctrl-X "stops Smoothie instantly, even while streaming". `M112` "has to
  wait for the receive buffer to have room". `abort` stops "an execution of play". `$X` and `M999` leave the halt.
- smoothieware.org, *Stopping Smoothie*: feed hold is V2 only. For a streamed suspend, "your host has to pause sending
  commands". Ctrl-X, `M112` and the kill button lose the position. `abort` keeps it. A halted board answers `!!` to most
  commands.
- smoothieware.org, *Configuration options*: `planner_queue_size`, "32 - Default optimal size".
- No page found states the streaming protocol or what `ok` means. ADR xc9v's console points 1 to 7 stay assumptions.
- Duet3D RepRapFirmware wiki, *HTTP requests*:
  - `rr_connect` answers `{"err":0|1|2}`, with `sessionTimeout` and, on 3.5-b4 or later, `sessionKey`. The key goes in
    `X-Session-Key`. The password defaults to `reprap`.
  - Without a session every other request is `401`.
  - `POST rr_upload?name=` carries the raw body and answers `{"err":n}`. `rr_download?name=` gives the file or `404`.
  - `rr_gcode?gcode=` answers `{"buff":n}`. `rr_reply` is text, discarded if not fetched within about 1 s.
  - `rr_model?key=&flags=` answers `{"key","flags","result"}`.
  - Keep-alive is not described.
- Duet3D wiki, *Object model*:
  - `state.status` is one of `disconnected`, `starting`, `updating`, `off`, `halted`, `held`, `pausing`, `paused`,
    `resuming`, `cancelling`, `processing`, `simulating`, `busy`, `changingTool` or `idle`.
  - `job.filePosition` is the "current position in the file being processed (in bytes or null)".
  - The `job` object also has `lastFileName`, `lastFileAborted` and `lastFileCancelled`.
  - `move.axes[]` gives `letter`, `homed`, `min` and `max`.
- The RRF G-code dictionary (`docs.duet3d.com`) renders by script and could not be fetched. `M32 "<file>"`, `M24`,
  `M25`, `M0`, `M226`, `M453` and the length of the movement queue (`M595`) are **as remembered**.

Options for the Smoothie job:
- **A. A ping-pong stream of its own in `smoothie/`, with no firmware word for Pause (chosen).**
- B. Reuse `grbl::stream::Stream`. Rejected: it is GRBL's character counting with a 120-byte budget, `$` system lines,
  `M6` serialisation and add-on markers. Smoothie documents no receive-buffer size, and a parameter for one caller would
  sit in GRBL's hot path.

Options for the Duet job:
- **A. Upload the file and run it with `M32`, over one keep-alive HTTP/1.1 stream on today's link (chosen).** `duet-http`
  already names that link, and the board runs files.
- B. Stream lines through `rr_gcode`, with the buffer from `buff`. Rejected: one request per line, and a lost link stops
  the job mid-cut with nothing on the board.
- C. A request/response client outside `controller_link`. Rejected: it would be a second link driver for one kind.

## Decision

1. **Family.** `machine_formats_core::gcode::canonical::Family` gains `Smoothie` and `Duet`.
   - `default_key(Spindle, Smoothie)` is `mill-smoothie`, `default_key(Spindle, Duet)` is `mill-duet`, and both are
     `None` for a laser job.
   - `dialect_keys` lists each key alone. `ControllerInfo.dialect_keys` is `Some` for both kinds from now on.
   - Every `== Family::LinuxCnc` check in `curvyo-connector-core` becomes a column of one descriptor row
     `canonical/family.rs::row(Family) -> FamilyRow` (the g7d3 pattern, a `match`, no trait). The columns are `name`,
     `outputs`, `laser`, `homed_at_controller`, `names_travel`, `tool_from_controller`, `reports_homed`,
     `refuses_measuring_change` and `entry`; C29 in the
     spec's `adrs.md` gives the table. `intake.rs::family_name` moves there.
2. **Dialect facts stay in the formats crate.** `gcode::Dialect` gains two public functions:
   - `dwell_line(self, dwell: Dwell) -> String` (`Dwell` is whole milliseconds, never a bare number of seconds): `G4 S<whole seconds, rounded up>` for Smoothie, `G4 P<ms>` for Duet, and
     each other dialect's own dwell;
   - `mode_line(self) -> Option<&'static str>`: `M453` for Duet, `None` otherwise.

   These are additive public API. `VERSION` stays `0.1.0` while the crate is a workspace member (g155).
3. **Readers.** `modal::Reader` gains `Smoothie` and `Duet` (3vpj decision 8: a `match`, no trait). They live in a new
   `modal/plain.rs`.
   - Each takes the dialect's own lines first: Smoothie's `G4 S<s>` and `M600`; Duet's `M453`, `G4 P<ms>` (divided by
     1000) and `M226`.
   - Each then hands the line to GRBL's `Modal::line`.
   - A Smoothie `G4 P` is refused by its word, because its unit depends on `grbl_mode`.
4. **Entry.** `restart/plain.rs::plain_entry(modal, retract, dialect)` writes `mill_entry`'s order with three changes: the
   dwell is `dialect.dwell_line`, there is no `M7`, `M8` or `M9` (neither dialect writes coolant words), and
   `dialect.mode_line()` comes first. The GRBL and LinuxCNC entries keep their bytes.
5. **The Smoothie link takes jobs** (`smoothie/stream.rs` and `smoothie/job.rs`, both pure).
   - **Window.** One line in flight. The next line goes after the previous line's `ok`. A blank or comment-only line is
     not sent, because no page says whether the board answers `ok` to one. The stored translation equals the golden; the
     lines streamed are the golden less its blank and comment-only lines and the held `M600`.
   - **Planner.** At link-up the controller reports `Planner { blocks: 32 }` (`planner_queue_size`), so a restart goes
     back at most 32 motion lines. It also reports `ControllerFacts { family: Smoothie }`, `HomingEnabled(Some(false))`
     (no homed flag, so the retract is the highest work Z a `G0` reached) and `Travel(None)`.
   - **Status.** `?` (real-time, no line end) goes out only when no job line is in flight: every 250 ms once a run's
     lines are all answered or the stream holds, and every 1 s with no run. It is never sent while a settings step is in
     flight, and no `cat` starts while a report is owed (answered, or 1 s passed), so a report never lands in a backup.
     The report is read with `grbl::reply::parse`. An `ok` with no line in flight is ignored. Whether `?` is followed by
     an `ok` is unverified; the double sends none.
   - **Done.** The job is Done when every line is answered and a later report says `Idle`. The last `ok` alone is never
     Done.
   - **Errors.** An `error` line, a `!!` or an `ALARM` line stops the stream. After an `error` line the job ends
     *interrupted* with the line and the text once the board reports `Idle`; the queued moves run out and the position
     is kept. A `!!` or `ALARM` line ends it at once, followed by `ControllerReset`, because a halt loses the position.
   - **Pause.** The stream holds and the board drains its queue. The job is Paused once every sent line is answered and
     the board reports `Idle`. Resume streams on, and the line count never goes back. No firmware word is used: `!` is
     V2 only, and `M600` waits for the queue anyway. While the Pause is pending the status stays Running with
     `pause_pending` and `wait: "draining"` (`Event::PauseDraining`), so the app does not read it as "Pause after homing".
   - **Tool change.** The file's `M600` is not sent (GRBL's `M0` way). The stream holds there, the job shows Paused at
     that line with the words "Tool change", and Resume goes on after it.
   - **Stop of a Paused job** (the stream holds and the board reported `Idle`, nothing queued): the controller sends
     `M5` and no halt. The job ends Stopped and the position is kept, because nothing halted the board.
   - **Stop while the board moves** (running, or draining towards a Pause): the controller sends Ctrl-X (`0x18`), then
     `M999` once `!!` or a halted report comes (or after 2 s), so the next job is not refused by a halt Curvyo caused.
     The job ends Stopped and `ControllerReset` follows (Ctrl-X and `M999` lose the position, vendor pages), so Continue
     is refused with today's position words, as after GRBL's reset while moving.
   - **Unchanged.** Stop with no job is `M112` (S10b, unchanged). A board halted by it answers the next job with `!!`,
     which ends that job "Not started: Smoothieware is halted (!!)". Curvyo never clears a halt it did not cause.
   - **Settings and jobs share the one console.** Start answers `Busy` while a settings step is in flight, and a settings
     command answers `Busy` while a run is active.
6. **The Duet link takes jobs** (`duet/http.rs`, `duet/response.rs` and `duet/run.rs` with `duet/run/end.rs`, all pure; `std` only;
   about 1150 lines together, with `client.rs` (376) holding the session, none of them tests).
   - **Transport.** One HTTP/1.1 keep-alive stream on today's link, with one request in flight.
     - A response needs `Content-Length`. Chunked transfer or a status other than 200, 401 or 404 ends the step:
       "The Duet answered in a form Curvyo does not read".
     - `rr_connect?password=reprap` (the documented default) runs at link-up. A `sessionKey` in the answer goes into
       `X-Session-Key` on every later request.
     - `err 1` gives "The Duet asks for a password, which Curvyo does not send yet". `err 2` gives "The Duet has no
       free session". `connector.toml` gains no key.
     - A `401` connects again once.
   - **End of stream.** `tcp_link.rs` already ends a TCP stream on a read of 0 bytes for every endpoint; the Duet adds
     `Controller::board_closed` and `Advance.reopen`. Keep-alive is
     unverified, so a close with no request in flight reopens at once and silently (no notice, no retry wait). Only a
     close while a request is in flight, or a failed open, is a lost link (`Link::fail`, its notice and its retry). The
     other endpoints are unchanged. The Duet double serves both: keep-alive, and a close after each response.
   - **The run survives a reopen.** `DuetController::link(false)` keeps the run, because the board runs the file on its
     own. The run ends *interrupted* only when no `rr_model` answer came for 10 s.
   - **Files.** Curvyo uses two fixed names, `0:/gcodes/curvyo-job.g` and `0:/gcodes/curvyo-continue.g`. Each is replaced
     by the next upload and never deleted. Curvyo never writes another name, so an operator's file is never touched and
     the card holds two of Curvyo's files at most. The job's own name stays in Curvyo's job list.
   - **Start.**
     1. The board must be `idle`. Any other status answers `WrongState` "The Duet is busy: <status>".
     2. `rr_upload` the bytes.
     3. `rr_download` them and compare with the bytes sent. A difference is "Not started: The file read back differs
        from the job".
     4. Send `rr_gcode` `M32 "0:/gcodes/curvyo-job.g"`.
     5. Wait up to 5 s for `processing`. Otherwise the cause is "Not started: The Duet did not start the file", followed
        by `rr_reply`'s `Error:` text.
   - **Poll.** Every 100 ms (`POLL`), in turn: `rr_model?key=state.status&flags=d99v`, `rr_model?key=job&flags=d99v` and
     `rr_reply`. Each comes round within 1 s, which `rr_reply` needs. When idle, `move.axes` takes `rr_reply`'s turn every 2 s (`AXES_EVERY`). `move.axes` also gives each
     axis's `machinePosition` and `userPosition`, reported as the controller's `Position` events.
     A Stop waits at most 20 s (`STOP_WAIT`) for the board to stop.
   - **Progress.** The line is the one that holds byte `filePosition - 1` of the uploaded bytes. A table of line starts is
     kept per run, and an entry file maps back by its offset (S1-C34's `LineMap`). `filePosition` is the reader's place,
     ahead of the motion, so the Duet reports `Planner { blocks: 20 }` (the DDA ring of 32-bit boards; unverified). A queue length set too
     long only makes a restart go back further, never forward, but 60 put the proposed line before the first move of
     a job stopped at line 60 (fix round 1).
   - **States.**
     - `processing` and `resuming` are Running. `pausing`, `paused` and `held` are Paused.
     - A pause Curvyo did not send, with an `M226` line within the 60 lines before the reported line, shows "Paused at line
       n: Tool change" at that `M226`.
     - `idle` after `processing` is Done only when `job.lastFileName` ends in the uploaded name, `lastFileAborted` and
       `lastFileCancelled` are false, and no `Error:` reply came since `M32`.
     - Any other status during a run (`halted`, `cancelling` not caused by our Stop, `off`, `busy`, an unknown word) ends
       the job *interrupted*, never Done.
     - An `Error:` reply while processing runs the Stop sequence and ends the job *interrupted* with the reply and the
       line.
   - **Pause, Resume, Stop.**
     - Pause is `M25` and Resume is `M24`.
     - Stop is `M25`, then `M0` once the board reads `paused`; a job already Paused gets `M0` straight away. `M0` is sent
       only to a paused board, which is the web control's way as remembered; no fetched page confirms it. The job ends
       Stopped at `idle` with `lastFileCancelled`.
     - A Stop pressed before `M32` went out (during the gate, upload or read-back) ends the job `Done { Stopped }` at once with
       no interrupted row: nothing ran, so there is nothing to continue (`Event::StoppedBeforeStart`; the status keeps line 0, which
       the app words as "Stopped"). A Pause pending in those steps reads `wait: "draining"` as well.
     - Stop with no job is still `M112`, but it now goes on the session stream: `rr_gcode?gcode=M112` with the session's
       `X-Session-Key` and without `Connection: close`, because a close would end the shared stream and a request
       without the key gets `401` on 3.5 or later. The bytes of S10c-C8's request change (accepted behaviour).
   - **Facts.**
     - At link-up the controller reports `ControllerFacts { family: Duet }` and `Planner { blocks: 20 }`.
     - From the first `move.axes` answer it reports `Travel` from `min` and `max`, which is live and needs no `config.g`
       path, and `Homed` or `NotHomed` (all of X, Y and Z).
     - Curvyo does not home the Duet. A Continue on an unhomed board answers `WrongState` "Duet is not homed". The
       retract is `G53` to the Z top less today's clearance, else the change plan's safe Z, else "Retract height
       unknown".
   - **Continue job.** The entry and the job from the chosen line go out as `curvyo-continue.g`, through the same upload,
     read-back and `M32` steps.
7. **Held-job Stop.** `Controller` gains a default method `abort_held(&mut self, at)` that does today's
   `command(Stop, None, at)`. `hub/stop_only.rs::abort_for_held_job` calls it.
   - `LinuxcncController` keeps the default.
   - `SmoothieController` sends `abort\r\n` (it stops a `play` that somebody else started, keeps the position, and does
     not halt an idle board).
   - `DuetController` sends nothing (S3j-C12).
8. **The hub.** The Smoothie and Duet choices get `.speaking(Gcode, Some(Spindle)).of_family(..)`, as LinuxCNC does.
   The hub passes `require_home` through; `FamilyRow.reports_homed` (false for Smoothie, which never
   reports homed) makes `Machine::refuses_unhomed` ignore it there, and the hub says so
   each time it builds the machine (config load and each applied config) as a Warn notice ("require_home: Smoothieware reports no homed state, so the rule is not applied"; no rule is
   dropped without a word). Both controllers answer `takes_jobs() == true` and
   keep `stop_only()` with their names, so the gate's other refusals ("Not for Smoothieware yet", "Not for Duet yet") stay.
9. **Outputs.** `intake.rs::check_linuxcnc_outputs` becomes `check_no_outputs`, driven by `FamilyRow.outputs`: the first
   `Output` or `Addon` instruction is refused with its line and "<name> takes no outputs yet". A CNC page writes no output
   and the app cannot export a hand-written canonical file, so the export path has nothing to refuse.
10. **Virtual controllers (test doubles, not firmware).**
    - `curvyo-connector-core/src/virtual_smoothie/` and `virtual_duet/` are pure, with no I/O, and build for wasm32.
      They reuse the virtual GRBL's public parse, arc and planner functions for motion.
    - **Smoothie double.** Line in, `ok` once queued (32 blocks), `?`, Ctrl-X and halt with `!!`, `M999`, `M600` (it
      waits), a `config` text for `cat`, `config-get` and `config-set`, `abort`, and an error at a chosen line.
    - **Duet double.** An HTTP/1.1 server on bytes: `rr_connect` (with a session key), `rr_upload`, `rr_download`,
      `rr_gcode` (`M32`, `M24`, `M25`, `M0`, `M112`), `rr_reply`, `rr_model` (the keys above), `M226` pausing, an unhomed
      switch, and an error at a chosen line.
    - Both doubles log the moves they ran, with their times.
    - **Examples.** `curvyo-connector-io/examples/smoothie_virtual.rs` serves the double on a pseudo-terminal and on a TCP
      port. `duet_virtual.rs` serves it on a TCP port. Each takes `--real-time` and `--error-at-line <n>`; the Duet double
      also takes `--unhomed`.
    - Every criterion that rests on a double says so in the PR.

## Older peers

- **An older app with a newer connector.** Its `can_send` is false for both keys, so Send stays greyed as today. Settings
  and Stop behave as before. The new `dialect_keys` values are only listed. A Smoothie or Duet job whose Pause is pending shows
  "Pause after homing" in the older app while the board drains: it decodes `wait: "draining"` as an unknown wait.
- **A newer app with an older connector.** The connector reports `dialect_keys` absent for these names. The app greys
  Send with "This machine needs a newer connector" when `ControllerInfo.name` is `Smoothieware` or `Duet` and
  `dialect_keys` is absent. A Send job... with a plain file reaches the gate there and answers "Not for Smoothieware yet".
- **Wire.** No message, no field, no `ErrorCode`, no canonical version. Two additive values: `dialect_keys` `mill-smoothie` and
  `mill-duet`, and `Status.wait: "draining"` (`Wait::Draining`; `Wait::Other` catches it in an older reader).

## Consequences

- Two more controller families take jobs, each with its own transport and no shared abstraction (CLAUDE.md §6: one family
  at a time, no universal machine abstraction).
- Every firmware word is unverified. The doubles show only that Curvyo speaks the words it chose. A real board, or a
  simulator in `curvyo/machine-simulations` (issues 64 and 65), is the next proof.
- Smoothie V1 has no feed hold, so Pause takes effect only after the board's queue (up to 32 moves) runs out. A Stop
  while moving loses the position, so Continue after it is refused; Pause first (wait for Paused), then Stop, keeps it.
- Stop with no job on a Duet changes its request bytes (S10c-C8); Stop with no job on Smoothie is unchanged (S10b).
- Duet keeps two files on its card, and `0:/gcodes/` must exist.
