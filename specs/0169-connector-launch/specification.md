# Connector launch: start the machine connector from the Machine tab and set it up there

Status: Done (PR #561; "Other port…": PR #795); plan item 12 (ship the connector binary with the app) waits for a release workflow
Priority: Should
Origin: Customer request of 2026-12-01. Translated: "Next I want to be able to start the machine connector from Curvyo (in the Machine tab) and, if needed, make settings there."

## User value

As a maker with a laser or CNC on my own computer I want to start the machine connector from the Machine tab and choose its serial port and options there, so that I need no terminal, no command line and no unit file to get from "machine plugged in" to "paired and running" (`R-MFG-011`, `specs/0064-machine-connector`).

What other tools do: LightBurn talks to the controller from inside the app, with no separate program. OctoPrint and Mainsail run as a service the maker installs and starts first. **We do better:** the connector stays a separate, small program (so a second computer or phone can use the same machine, `0128`), and the desktop app starts and stops it with two buttons and shows the ports it finds.

## What changes in the demo

The demo is the web build; the connector runs on a computer, so the two builds differ and the tab says so.

- **Browser build:** the Machine tab's Connector block gets a **Start the connector** note instead of a button: the start command to copy (the browser build cannot write a file on the connector's computer, so the note shows the `connector.toml` text to copy and the one start command `curvyo-connector-server`, filled from the settings fields below), a Copy button, and one line "The desktop app can start this for you." Nothing is started, nothing is checked, nothing is sent anywhere. The settings fields edit that text only.
- **Desktop app only:** the same block shows a **Status** line (Not running, Running on port 7447, Starting), **Start** and **Stop**, the settings fields (below) and the pairing state as today ("Paired with", key fingerprint, `0064` and `0128`). The customer can try the desktop part only on a computer with the connector binary installed; with the fake controller option from the start command it needs no machine.
- Settings are written to the connector's `connector.toml` and the connector is started from it, never with run flags (customer, 2026-12-01). Settings fields (Frage 488 B): **Serial port** (a pick from the detected ports, plus "Fake controller (no machine)"), **Baud rate**, **Listen port**, **Require Home before a job**, and under **Advanced** the rows **Log level** and **Homing timeout**.
- Nothing else in the Machine tab, the Operations tab or the connector's wire protocol changes.

## New operations (one-line meanings, for the customer to veto)

- **Start the connector:** the desktop app launches the connector program on this computer as a background program with the chosen settings, and shows when it answers.
- **Stop the connector:** the desktop app asks the connector it started to finish and exit; a running job is stopped safely first, as on SIGINT (`curvyo-connector-server --help`: feed hold, reset, M5, M9).
- **Detect ports:** the desktop app lists the serial ports of this computer (`/dev/serial/by-id/*`, `/dev/ttyUSB*`, `/dev/ttyACM*` on Linux; the COM ports on Windows; `/dev/cu.*` on macOS) for the Serial port pick.
- **Require Home before a job:** a new `connector.toml` key; when on, the connector refuses `Start` until the machine has been homed since the connector started. Today the connector has no such option (checked in `args.rs` and `config.rs`); it is added here as a `connector.toml` key. (Proposal, one line: a refused Start says "Home the machine first".)

## Decisions (customer, answered 2026-12-01)

**Frage 486 (CONNECTOR-WHERE): Where does the connector run? Answered A.**
- A: On the same computer as the desktop app, started by the app as a background program; the browser build shows the start command to copy instead.
- B: On another computer, started over the network by an always-on helper (needs its own ADR; not this story).
- C: A now, B later.
- Recommendation: A. **Decided: A** (B is recorded as a later story).

**Frage 487 (CONNECTOR-LIFE): What happens to the connector when the app closes? Answered A.**
- A: It keeps running (a phone or a second computer can still use the machine); **Stop** in the tab ends it; closing the app while a job runs asks first ("A job is running on the connector. Leave it running or stop it?").
- B: It stops with the app.
- Recommendation: A. **Decided: A.**

**Frage 488 (CONNECTOR-SETTINGS): Which settings does the tab offer? Answered B.**
- A: Serial port (pick from the detected ports), baud rate, listen port, Require Home before a job, plus status (running, port, pairing).
- B: A, and log level and timeouts (homing timeout, `0142`).
- Recommendation: A. **Decided: B** (the customer wants the advanced rows too; they sit under an Advanced fold, collapsed by default (Proposal)).

## Acceptance criteria

Numbers 1 to 22 are for tests; "desktop app" means the Tauri build, "browser build" the web build.

1. Given the desktop app and the connector binary next to it, when the customer presses Start, then the connector runs as a background program on this computer and the Status line reads "Running on port <n>" within 10 s.
2. Given a started connector, when the customer closes the app and opens it again (Frage 487 A), then the connector still runs, the Status line shows it (found by asking the listen port), and Stop still works.
3. **(Changed 2026-12-01.)** Given a started connector, when the owner app presses Stop, then it sends `Shutdown { stop_running: false }`, the connector exits (exit code 0, lock released) and the Status reads "Not running". Given a running job, the tab asks first (the Stop button is armed, `ux-notes.md` section 5); only after the maker confirms does it send `stop_running: true`, and the connector stops the job safely (feed hold, reset, M5, M9) before it exits; without the confirmation a `Shutdown { false }` during a job is answered `WrongState` and nothing stops. Given a member app or one that is not paired as owner, Stop is greyed with the cause ("Started outside Curvyo" or the owner hint) and a `Shutdown` is answered `OwnerNeeded`.
4. **(Changed 2026-12-01.)** Given a running job and the customer closes the app (window close, Ctrl+Q or Alt+F4; Frage 487 A), then the File tab's inline check asks "A job is running on the connector. Stop it before Curvyo closes?" with the buttons Cancel (focused), Stop job and Keep running (`ux-notes.md` section 10); the connector program keeps running in every answer, Cancel keeps the app open, and with unsaved changes the unsaved check comes first. Stop job closes only after the connector reports the job stopped (else "Could not confirm the machine stopped" and the app stays open).
5. **(Changed 2026-12-01.)** Given the Machines tab, when the list opens, then the Serial port pick detects the ports of this computer afresh and lists them (path names per ADR 0107 decision 10: `/dev/serial/by-id/*`, `/dev/ttyUSB*`, `/dev/ttyACM*` on Linux, `/dev/cu.*` without Bluetooth on macOS, the COM ports on Windows), shows "No ports found" when there are none, has a Detect ports button beside it, and always offers "Fake controller (no machine)" last; a chosen port that is not detected stays chosen and reads "Not found".
6. Given settings chosen and the connector not running, when Start is pressed, then the app writes them into `<state dir>/connector.toml` under the connector's lock (a temporary file, sync and rename, as `0128` A6) and then starts the connector with exactly `--state-dir <dir>` and no run flags; the connector reads the file. A test with a recording launcher asserts that argument list (nothing from the environment) and goldens in `tests/fixtures/` assert the `connector.toml` per setting combination. The app changes only `listen`, `controller` and the new keys, and keeps `name` and `owner` (comments are not kept).
7. **(Changed 2026-12-01.)** Given settings changed while the connector runs, then the form shows "Applies at the next start" and the file is written at the next Start only (ADR 0107 decision 4), so a running connector, its job and its file are never touched; a change survives closing the app as the form's values, not as a half-written file. **(Changed 2026-12-31 by `0177` criteria 58 and 59, Frage fy9f A: Apply on this computer's running connector takes effect at once; only Listen port, Reachable and Announce wait for the next start.)**
8. Given a baud rate outside 1 to 4000000 or a listen port outside 1 to 65535, then the field is refused in place with the allowed range and Start stays disabled; the connector's own range check (`args.rs`) is not duplicated beyond that.
9. Given the port is held by another program, when Start is pressed, then the Status reads "Not started: port <n> is already in use" and the settings stay as entered.
10. Given a connector already running on the listen port (started by hand or by another app session), when Start is pressed, then nothing is started a second time; the Status reads "Already running on port <n>" and the app offers to use it (Pair/Connect as today) instead.
11. **(Changed 2026-12-01.)** Given the connector program is not found, when Start is pressed, then the Status reads "Not started: connector program not found in <folder>" where the folder is the one of the app's executable (the only place searched, no `PATH`); no other text appears and nothing is downloaded. A file without permission reads "Not started: no permission to run <path>".
12. **(Changed 2026-12-01.)** Given a serial port that cannot be opened (not allowed, busy, unplugged), then this is not a start failure: the connector runs and retries (`0127` G3), the Status reads "Running on port <n>" and the Controller block below shows the connector's existing words ("No permission for <port>", "Port <port> not found", "Port <port> is in use", "Cannot open <port>"); no guide hint is added and the app guesses no cause. A start that really fails shows "Not started: no answer on port <n> in 10 s" with the last output line.
13. Given an existing `connector.toml` (written by `curvyoctl` or an earlier Start), when the customer presses Start, then the app updates the keys it owns in that file and keeps the rest, then starts the connector; the form shows the file's current values when it opens. Given a file the app cannot read or that fails the connector's own validation (`ConfigError`, a dotted field path), then nothing is started and the Status reads "Not started: <field>: <reason>" with the connector's words; the file is never overwritten as a whole. A file write that fails reads "Could not write connector.toml: <cause>".
14. **(Changed 2026-12-01.)** Given the settings, then they live only in `connector.toml`; the app starts the connector in configured mode (`0128` A17 `Configured`), never in foreground mode, and passes no run flag. The new keys are additive and left out at their default: `require_home` (top level, boolean, default false), `log_level` (top level, `error`, `warn`, `info`, `debug`; default `info`) and `controller.homing_timeout_s` (serial controller only, 10 to 3600, default 120). `format` stays 1; an older connector refuses a file with a new key and names it. The PR notes the `connector.toml` change under `format_version`.
15. Given no `connector.toml` and Start not pressed, then maintenance mode of `0128` is unchanged (30-minute window, `curvyoctl apply-config --insecure`, zero serial writes, `0128` A3 green). A connector the app configured has no maintenance window.
16. **(Changed 2026-12-01.)** Given a fresh state directory (no `connector.toml`, no `clients.json`), when the app presses Start for the first time, then under the connector's lock it creates or loads the key, writes the file, adds its own owner entry (fresh token, hash in `clients.json`, an `admin.log` line `configured`) and stores the pairing record, so the app is the owner without typing a code; a phone still pairs with an owner's code (`0128`). Given a directory set up before (by `curvyoctl` or another app), then the app never adds an owner: Start edits its keys and starts, and Stop works only if the app was paired as owner. No `ApplyConfig` is sent and pairing, pinned key and roles are otherwise unchanged.
17. **(Changed 2026-12-01.)** Given the Start button, then it starts only the connector program next to the app's executable (a bundled sidecar; no `PATH` lookup, no typed path); no URL, download, update or telemetry call is made, and the connector listens on `listen` of `connector.toml`: `127.0.0.1:<port>` by default (7447), `0.0.0.0:<port>` only when "Reachable from other computers" (a switch, off by default) is on (Proposal, vetoable).
18. Given the browser build, then the Machine tab starts no process and opens no connection by Start; the copyable command contains only the chosen values, and the Copy button copies it as shown (Frage 486 A).
19. **(Changed 2026-12-01.)** Given `require_home = true`, when a job's Start (an owner's confirmation included) or a run-from-line is pressed and the machine is not homed, then the connector refuses with `HomeRequired`, the app shows "Home the machine first" in the Machine controls state line, and no byte reaches the controller; Home, Jog, Frame and Go to point stay allowed; after Home, Start works. Given the key off or absent, then Start works as today.
20. Given a connector that dies while running (crash, unplugged), then the Status turns to "Stopped unexpectedly" with the last line of its output, and the app does not restart it by itself.
    - 2026-12-22 (crx6 criterion 18): the Status also names how it ended, "Stopped unexpectedly (exit code 101): <line>" or "(signal 9)"; without a known status the text is as before.
21. Given any of the above, then nothing leaves the machine except the app's existing connector connection to the chosen address, and no new telemetry, account or logging of settings is added.
22. Given the gate, then the new code has unit tests for the written `connector.toml` and the argument list, the failure texts (criteria 9 to 13), the port detection with an injected port list and the state decision; the Machines tab test covers both builds' text; goldens in `tests/fixtures/` cover the new keys (present, absent, invalid), `Shutdown`, `ShuttingDown` and the Home refusal; every test uses the fake controller and temp directories, and any test of 10 s or more runs at night.

23. Given the Advanced fold (folded by default, with a changed-value dot), then **Homing timeout** is a whole number of seconds from 10 to 3600 with default 120 (the connector's `HOMING_TIMEOUT_S` and `HOMING_CAP`, now `controller.homing_timeout_s`); a value outside the range is refused in place with "10 to 3600 seconds" and Start stays disabled; 0 is refused (`0142` HC2); the row is absent with the fake controller; an unchanged default writes no key.
24. Given the Advanced fold, then **Log level** offers Error, Warn, Info (default) and Debug and is written as `log_level`. It filters only the stdout journal (`info` is today's output byte for byte, `debug` adds connections and the controller exchange outside streaming), never prints tokens, codes or key material, never changes `jobs.log`, `admin.log`, protocol, job or safety behaviour, and reads no environment variable; an unknown value is refused by the config check with the allowed values.
25. Given the Advanced rows, then they follow criteria 6 and 7 like the main settings, and the connector's last output line stays readable in "Stopped unexpectedly: <line>" (criterion 20) at every log level; there is no log view and no log leaves the machine (criterion 21).
26. Given a laser machine's body in the Machines tab, then the group "Connector program" sits in its Connection group between the Connector address and the Connector group, and a CNC machine body, a built-in machine and the Document and Operations tabs show no new rows.
27. Given the Connector address is empty or names this computer, then the desktop app shows the start form; given it names another computer, or in the browser build, then the copy form shows the setting rows, the `connector.toml` text and the start command with Copy buttons, and starts, writes and opens nothing. Listen port and a local Connector address's port never disagree (committing one rewrites the other), and Start fills an empty address with `127.0.0.1:<port>`. **(Changed 2026-12-31 by `0177` criterion 60, Frage fy9f A: the desktop app has no Copy form any more.)**
28. (Frage 489, default A.) Given a laser machine, then the profile's Controller port and Baud rate rows are no longer shown and the Serial port and Baud rate rows stand in their place; a first open with no `connector.toml` starts the form from that machine's stored values when the port is detected. With answer B both stay.
29. (Frage k7pw, answer A.) Given the Controller list of the desktop app, then it offers **Other port…** after the detected ports and before "Network machine". Picking it shows a focused "Serial port" field under the Controller button. Committing a non-empty text sets that path (trimmed, not checked) as the serial port, which then reads "Not found" when it is not detected and does not block Start; an empty commit or Escape hides the field and changes nothing.

## Out of scope

- Starting a connector on another computer or over the network (Frage 486 B).
- Installing the connector (download, unit file, service setup) or updating it; the app starts a binary that is already there (`docs/guides/connector-service-linux.md`).
- Owner and member management, `curvyoctl` features (`0128`).
- Further timeouts (the connector has only the homing timeout today), the spindle flag, the fake controller's pace and alarm line.
- A connector for a CNC machine (needs a spindle key), the profile's synced `connection` (not written: `127.0.0.1` is wrong on other devices).
- Autostart at login, tray icon, several connectors per computer, a universal machine abstraction (CLAUDE.md §6).
- New machine families; this story drives the GRBL connector only.

## Open questions

Frage 489 (CONNECTOR-FOLD) above, default A. Fragen 486 to 488 are answered. Proposals for the demo to veto: laser machines only; "Reachable from other computers" off by default; the texts "Home the machine first", "Stopping", "Did not stop in 10 s" and the other new status texts of `ux-notes.md` section 6; the Advanced fold folded by default.

## UX notes

`ux-notes.md` (UX engineer, 2026-12-01). Architecture: `adrs.md` and ADR 0107.

## Links

Requirements: R-MFG-011. Related: `adrs.md`, `ux-notes.md`, `docs/adr/0107-desktop-app-starts-a-local-connector.md`, `specs/0064-machine-connector/`, `specs/0118-machine-control/`, `specs/0128-connector-api-and-ctl/`, ADR 0035, ADR 0070, ADR 0071.  PR: none yet.
