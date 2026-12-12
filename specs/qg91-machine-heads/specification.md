# Machine heads and add-ons: a laser with exchangeable modules, one active, with its own limits

Status: Slice 1 Done (PR #666); Slices 2, 3 and 4 Done (PR #675) (2026-12-12; criteria 13 to 57; Fragen 1d73 B, z75e A, 908s and f7gq A answered by the customer; ADR gy9m Accepted; `adrs.md` and `ux-notes.md` exist for slices 1 and 2 and get slices 3 and 4 from the architect and the ux-engineer before the build; every open Frage has a default; all three slices are built in one PR)
Priority: Should
Origin: Customer, 2026-12-09 (translated): "Machines can differ not only in work area (like the embroidery machine). I now have a beefier laser module for the Ortur LM3: LU3-40A. It does 40 W but can be switched to 20 W. Via the Raspberry Pi one could also set the air flow of the air pump / compressor (those are add-ons...). I could also refit the 10 W laser, which engraves a bit finer and is lighter. With the big head I would reduce the speed to e.g. 18,000. This must be representable." Everything marked **(Proposal)** is the product owner's and vetoable at the demo.

## User value

As a maker whose laser takes different modules I want to describe each head once, say which one is on the machine, and have speed limits, power and (later) line fineness follow it, so that a 40 W head is not run at the speed of the 10 W head and my numbers stay right when I swap.

**One-line meaning (Proposal, to confirm):** a *head* is one exchangeable laser module of a machine with its own optical power and limits (and an optional spot size). A power mode that is switched on the module (40 W / 20 W) is its own head entry. An *add-on* is equipment around the head (air pump, later camera, rotary, enclosure fan), not a head.

## What exists today (verified 2026-12-09)

- A laser machine profile (`curvyo-laser-core/src/machine_profile.rs`, `0026`) holds one set of values: `max_feed`, `max_power` (the controller's S range), `laser_mode`, `motorised_z`, `air_assist` (a plain bool; it writes `M8`/`M9` per block, ADR 0065, and the job gate reads it), `defaults`, `focus_pulse`, rapid and acceleration per axis, connection, work area, fixture sets. Optical watts and spot size exist nowhere.
- The profile's numbers can be read from the controller (`0174`: GRBL `$` settings fill laser mode, max power and work area; never written back).
- Embroidery profiles hold a list of work areas, the first is the default, the page picks one (`0160`); a page keeps a stored copy of its machine (`0171`).
- Materials and operations hold power in percent of the controller's S range and speed in mm/min (`0028`, `0150`: defaults from the material or from the profile). Nothing ties a number to the watts it was found with.
- Air assist is a bool; no connector output (relay, PWM) exists: `curvyo-connector-io` drives the controller over serial or TCP only.
- CNC profiles hold spindle range and tools (`0161`); no spindle swap concept.

## What other tools do

LightBurn: Device Settings holds one max speed and power; heads are separate device entries; Materials are not tied to watts. xTool Creative Space and Glowforge pick the module and then offer matching material settings. Our edge: heads inside the machine, limits that follow, nothing guessed.

## Design

- **Head (Proposal):** name (max 60 characters), optical power in W (optional, never guessed), max feed (optional). A field left empty means "the machine's value". Acceleration overrides and spot size (mm) come with the slice that reads them (spot size: slice 3, Frage 41dv; acceleration overrides: only if the customer asks, they have no criterion yet). Several heads per laser profile; the first is the default (as in embroidery work areas).
- **Active head:** chosen on the page's machine (the page's stored copy, like the embroidery work area), default is the profile's first head. A change of the active head is a change of the page's machine, undoable like any machine change (Frage 889b).
- **Modes:** a switchable power mode is its own entry, "LU3-40A 40 W" and "LU3-40A 20 W", so one concept suffices (Frage xrkb).
- **What the active head changes (Proposal):** (1) the maximum feed the job gate, the written feed clamp and the time estimate use; the effective limit is the lower of the head's feed and the machine's max feed, a head never makes the machine faster (Slice 1: the customer's 18,000 mm/min on the big head); (2) the optical watts shown in the operation's power line ("40 % of 40 W = 16 W", only when watts are known); (3) later: line interval and kerf defaults from the spot size, the test grid's default range (slice 3).
- **Materials (customer, Frage 1d73 B):** percentages stay as they are. A saved material setting remembers the watts it was set for; with another active head the job check shows a warn check (the design system has no amber) "<operation>: set for 10 W, head is 40 W." and **Scale power**, which converts the percentages (power x old W / new W, capped at 100 %); never blocks, never changes numbers silently. A setting without remembered watts, or a head without watts, shows no line. Slice 2.
- **Job prepared for another head (Frage n9jc):** the job summary names the head; a page whose active head changed after the numbers were set shows a warn check and offers to keep or scale; Send is never blocked (permit over refuse).
- **Add-ons (slice 4; Frage 908s, answered by the customer 2026-12-10: "A+B; it can also be a USB device. I would propose an installable hook for the connector."):** a list per machine; first kind **Air pump** with a settable flow (percent of its output), set per operation or per machine. An add-on is driven both ways: through the controller (`M8`/`M9` on/off, `M67`/`M68` analog flow where the firmware has an analog output) and directly from the connector's host (Linux PWM, or a USB device), by way of an **installable hook of the connector**. The hook mechanism is an extension interface and is decided in ADR gy9m (`docs/adr/gy9m-connector-hooks.md`, Accepted); this spec does not design it. ADR gy9m was accepted on 2026-12-11 (Frage f7gq A); slice 4's criteria are 34 to 57. The existing `air_assist` bool, which already writes `M8`/`M9`, stays and keeps its meaning (criterion 34); the add-on adds a flow level only. Where the flow lives **(Proposal)**: a default on the machine's add-on and an optional value per operation.
- **CNC and embroidery (later, not built here):** the same idea fits a spindle (name, rpm range, power) as a CNC head and nothing for embroidery (hoops were dropped, `0160`); no shared abstraction before the second family needs it (`CLAUDE.md` §6).
- **File format:** the profile record gains `heads` (empty by default) and the page's stored machine copy gains `heads` and `active_head`; the laser profile record moves to the next record format and the project gets one `format_version` bump at the final PR (architect: `adrs.md` H1, H2). Older readers do **not** ignore it: the record rejects unknown keys, so a device on an older build skips every laser record the new build writes, heads or not, until it is updated; the record is never overwritten. Existing files open unchanged: no heads means today's behaviour. Numbers are never invented: an empty field stays empty.

## Slices

- **Slice 1: heads with limits on a laser profile** (criteria 1 to 12): add, edit, delete heads; pick the active head on the page; max feed follows (acceleration overrides and spot size are not in this slice). Try: Ortur LM3 with "LU3-40A 40 W" (max feed 18,000), "LU3-40A 20 W" and "10 W" and watch the job time estimate and the speed check change.
- **Slice 2: head in the job** (Ready; criteria 13 to 25): watts shown, materials and operations remember their watts, job summary names the head, warn check on a mismatch with Scale power (Frage 1d73 B, n9jc A). Try: LM3 with "LU3-40A 40 W" and "Laser 10 W"; set an operation on the 10 W head, switch to the 40 W head and press Scale power.
- **Slice 3: spot size and test grid** (Ready; criteria 26 to 33): a head's spot size, the line interval default and the test grid's interval range follow it (built on Frage 41dv's recommendation B because the customer asked for slice 3, vetoable at the demo; kerf is dropped, see criterion 33). Try: spot 0.08 mm on the 10 W head, a new Engrave takes 0.08 mm.
- **Slice 4: add-ons, air pump flow** (Ready; criteria 34 to 57): one air pump per machine, flow in percent per operation, driven through the controller (`M8`/`M9`, analog `M67`/`M68`) and through an installable connector hook (ADR gy9m Accepted, Frage f7gq A: executable hooks in root-owned folders, enabled by name in `connector.toml`, integers only, `GetAddons`/`Addons`, a failed call pauses the job). Try: the fake connector with a fixture hook that writes the flow into a file; set 40 % on one operation and 80 % on the next and watch the file change between them.

## Acceptance criteria (slice 1)

Prefix `MH`.

1. Given a laser machine in the Machines tab, then it has a **Heads** section with **Add head**; a new machine has no heads and behaves exactly as today.
2. Given Add head, then a row with name (focused), optical power in W (optional), max feed in mm/min (optional) is added; name 1 to 60 characters, power 0.1 to 1000 W, feed 1 to 24,000 mm/min (the feed type's range; the effective limit is capped at the machine's max feed, so a higher number is kept but has no effect); invalid fields are marked, no dialog.
3. Given the Ortur LM3 profile and three heads "LU3-40A 40 W" (feed 18000), "LU3-40A 20 W" (feed 18000), "Laser 10 W" (feed empty), then the first head is the default and every head shows on the page's Machine group as a pick.
4. Given a page with head "LU3-40A 40 W" active, then the job gate's feed limit is 18000 mm/min (or the machine's max feed if that is lower); given the active head "Laser 10 W" with empty feed, then it is the machine's max feed.
5. Given an operation at 24000 mm/min and the active head limit 18000, then the same speed check as today fires against 18000 (never blocking Send).
6. Given the active head changes, then the job time estimate recalculates from the new limit; the change is one undo step.
7. Given a head with empty optical power, then no watts are shown or computed anywhere; given a power it is stored as entered.
8. Given Delete on a head, then the inline delete confirm (trash, row turns soft red, press again) applies and the Machines tab offers Keep pages / Update pages; given Update pages, then a page whose active head was deleted takes the first remaining head, and a page whose machine lost its last head returns to today's behaviour; given Keep pages, then the page keeps its copy and shows "Differs from profile".
9. Given a page whose machine copy has an active head that no longer exists in the list, then the page keeps showing its stored copy by name ("Not in your machines" pattern of `0171`) and nothing is lost.
10. Given a project saved with heads and opened by the same build, then heads and the active head are intact; given a project from before this slice, then it opens unchanged with no heads.
11. Given the machine profile is synced through the library, then heads sync with it (no new sync rule); a device on an older build does not show the machine until it is updated and never overwrites the record.
12. Given the export of the job file, then it is byte-identical to today's for a machine with no heads; given a machine with an active head whose limit is lower, then feeds above the limit are written at the limit (as with the machine's max feed today, including the frame feed); in no case does the G-code carry a head name or watts (the `; Machine:` header stays the profile name).

## Acceptance criteria (slices 2 to 4)

Prefix `MH`, continuing slice 1. Everything marked **(Proposal)** is vetoable at the demo.

### Slice 2: head in the job (Frage 1d73 B, n9jc A)

13. Given the active head has optical power (40 W) and an operation has power 40 %, then the operation's unfolded row shows a read-only line under the Power field, "16 W of 40 W" (percent x optical watts, rounded to 0.1 W, shown as typed without trailing zeros); it follows the power and the head live; it is not a field and not a Tab stop.
14. Given no active head, or an active head without optical power, then no watts line, no mismatch check and no remembered watts exist anywhere for that page (criterion 7 holds).
15. Given an operation whose power is set while a head with watts is active (typed, picked from a material setting, or reset to the default), then the operation remembers the watts the number was set for: the setting's own watts when the number comes from a material setting that has watts, else the active head's watts; with neither, it remembers nothing. Given an operation made before this slice, then it remembers nothing.
16. Given a material setting is saved while a head with watts is active (a Test grid cell picked as the material's set, `0112` criterion 24), then the setting keeps that head's watts; with no head or a head without watts it keeps none; settings saved earlier keep none and are never changed.
17. Given the Materials tab, then a setting with remembered watts shows them as a muted detail ("for 40 W") and one without shows nothing; nothing in the tab converts a number.
18. Given an operation that remembers 10 W and an active head of 40 W, then the Output group shows a warn check (ink with the warning glyph, the design system has no amber) "<operation>: set for 10 W, head is 40 W." with a trailing text button **Scale power**; each mismatching operation has its own line; an operation that remembers nothing, or whose watts equal the head's (tenths of a W compare exactly), shows none.
19. Given Scale power on a line, then that operation's power becomes power x old W / new W (10 % set for 10 W on a 40 W head becomes 2.5 %; 40 % set for 40 W on a 10 W head becomes 160 %, capped at 100 %), rounded to the power field's step, it then remembers the head's watts and its line goes; speed, passes and every other number stay; it is one undo step "Scale power" and no notice appears.
20. Given 10 or more mismatching operations, then their checks fold into one line with **Scale all** (one undo step, every mismatching operation scaled as in criterion 19) **(Proposal; the fold is measured at the demo)**.
21. Given a mismatch, then Send, Export and the job gate behave exactly as without it (the line never blocks, never changes a number by itself), and the G-code is byte-identical to the same job on a page whose operations remember nothing (criterion 12 holds: no watts in the file).
22. Given the active head is changed (or the change undone), then the mismatch lines appear, change or go in the same frame; given the maker presses nothing, then no number changes.
23. Given a page with an active head, then the Output group's machine line names it: "Ortur LM3 · LU3-40A 40 W · 400 x 400 mm" (profile name, head name, work area); without an active head the line is as today.
24. Given a project saved with remembered watts and opened by the same build, then they are intact; given a project from before this slice, then it opens unchanged with no lines. Given the laser material record gains the watts field, then material records written before this slice read unchanged, and a device on an older build skips the material records the new build writes until it is updated (never overwrites them, as criterion 11).
25. Given the library syncs, then remembered watts of a material setting sync with it (no new sync rule).

### Slice 3: spot size and test grid (Frage 41dv, recommendation B)

26. Given a head block, then it has an optional **Spot size** field (mm, 0.01 to 2, two decimals, empty allowed) after Max feed; invalid values are marked with the chip "Spot size is 0.01 to 2 mm."; an empty spot shows nothing and is never guessed; it is stored as entered; the Head pick's row detail adds it ("40 W · 18,000 mm/min · 0.08 mm").
27. Given a page whose active head has spot size s, when a new Engrave, Engrave + Outline or Image operation is created, then its line interval starts at s (rounded to the interval field's step), unless the picked material setting has an interval, which wins; without a spot size the default of `0111` criterion 20 / `0123` applies as today **(Proposal: interval = spot size; the maker can type any other)**.
28. Given an existing operation, then a change of the active head or of the head's spot size never changes its interval (only new operations read the spot).
29. Given a new Test grid with Interval on an axis on a page whose active head has spot size s, then Min is s / 2 and Max is 2 s (rounded to 0.01 mm and inside the interval field's range) **(Proposal)**; a grid already on the page keeps its values; without a spot size the grid's defaults are as today.
30. Given the head list is edited, then spot size is part of the page copy's `heads` (Keep pages / Update pages and "Differs from profile" work as for the other head fields, criterion 8 and 9).
31. Given a project or a laser record with spot sizes, then they round-trip; given a record or project from before, then it opens unchanged with no spot; the laser record and the project take the PR's format bumps (architect) and a device on an older build skips the records as in criterion 11; goldens in `tests/fixtures/`.
32. Given the export of the job file, then it carries no spot size and no head name (criterion 12); the only effect on the file is the line interval numbers of operations the maker created after setting a spot size.
33. Given the spec's wish for **kerf** defaults, then slice 3 builds none: no operation has a kerf field (kerf compensation is out of scope of `0029` and `0139`), so a default would have nothing to default. A kerf field with compensation is a feature of its own that needs the customer's meaning line first **(Proposal; see Out of scope)**.

### Slice 4: add-ons, air pump flow (Frage 908s A+B, f7gq A; ADR gy9m)

34. Given a maker's laser machine in the Machines tab, then it has an **Add-ons** section with **Add-on** offering one kind, **Air pump** (at most one per machine); a machine without one behaves exactly as today and its job file is byte-identical. The existing **Air assist** switch stays as built (ADR 0065) and keeps writing `M8`/`M9`; the add-on only adds a flow level.
35. Given an Air pump add-on, then it has a **Drive** strip with **Controller (analog)** and **Connector hook**, a **Default flow** (whole percent 0 to 100, default 100, invalid values marked, no dialog) and, per drive, an **Output** number for the analog drive (whole number 0 to 15 **(Proposal)**) or a **Hook** pick for the connector drive (lists the add-ons the paired connector announced, criterion 43; with none announced the pick reads "Connect to choose" and the stored id stays); every edit is one undo step; delete is the inline delete confirm.
36. Given a machine with an Air pump add-on, then each laser operation's unfolded row has an **Air flow** Value field (whole percent 0 to 100; empty means the add-on's Default flow and shows it in the derived placeholder look (`--field-derived-fg`, `ux-notes.md` 14.3); 0 stops the pump for that operation); a machine without the add-on shows no such field.
37. Given the add-on and the operation flows are part of the page's machine copy and the operation, then Keep pages / Update pages and "Differs from profile" cover the add-on as they cover heads (criterion 8 and 9); a project and a laser record without add-ons open unchanged; goldens; the format bumps are the PR's (architect); a device on an older build skips the laser records the new build writes (criterion 11).
38. Given drive Controller (analog), Output n and a grblHAL dialect machine, when the job is written, then before the first block of each operation whose flow differs from the previous operation's (the first operation always), with the laser off, the file has `M67 E<n> Q<flow>` (the flow as a whole number; **the board's scaling is unverified** and the architect confirms the Q range against grblHAL before the build), and `M67 E<n> Q0` after the last operation; an operation with flow 0 writes Q0.
39. Given drive Controller (analog) on a machine whose dialect has no analog output (GRBL), then no `M67` is written, a warn check says "Analog air flow needs grblHAL: no flow written." and Send is not blocked.
40. Given drive Connector hook with id "air", when the job is written, then before the first block of each operation whose flow differs from the previous one (the first operation always), with the laser off, the file has `G4 P0` and then the line `(curvyo addon air <flow>)`, flow a whole number 0 to 100, in the strict grammar of the connector core; the file has no other add-on text.
41. Given an add-on announced with flow off (on/off only), then the written value is 0 or 100 (any flow above 0 is 100).
42. Given Send to a connector that did not announce the add-on id (or announced it unusable), then the sent job carries none of its marker lines and a warn check names the cause ("Air pump hook is not available on the connector: no air flow set."); Send is not blocked; given Export of the job file, then the markers are written whenever the drive is Connector hook (the file is made from the profile alone; a controller that is not a Curvyo connector treats them as comments).
43. Given a paired connector, then the app sends `GetAddons` after the first `Status` and the Machines tab's Connection group lists what `Addons` answered: id, kind, "flow" or "on/off", and usable or its cause ("Hook missing", "Not owned by root", "Timed out"); the list is read-only and the app has no way to enable, configure, install or rename a hook (that is `curvyoctl apply-config` on the owner's side, ADR gy9m decision 1).
44. Given a connector that predates add-ons (it answers `Error { UnknownType }`), then the app shows "Update the connector for add-ons", writes no markers and keeps the connection open; given an older app, then it never receives an `Addons` push (the answer goes only to a connection that asked, to members and owners).
45. Given `curvyoctl apply-config` with `[[addons]]` entries (id `[a-z0-9-]{1,32}`, kind "air-pump", flow boolean, hook `[a-z0-9-]{1,32}`, at most 4 integer args 0 to 1,000,000, at most 2 entries), then valid entries are applied; any other value, a hook name with `/` or `..`, a hook that is not installed, or a third entry is refused with `InvalidConfig` naming the field; `CONFIG_FORMAT` goes to the next number and a connector of the number before refuses the file naming the key.
46. Given the hook folders, then the connector reads hooks only from `/usr/lib/curvyo-connector/hooks/` and `/etc/curvyo-connector/hooks/` (or `--hooks-dir`, a command-line flag only, refused inside the state directory); a hook or a directory on its path that is not owned by root, or is group- or world-writable, is refused and its add-on is unusable with that cause while the connector keeps running; symlinks are followed and the target checked; only under `--hooks-dir` may the connector's own user own them (tests); Reset does not touch hooks.
47. Given any message, configuration key, `curvyoctl` command, relay path, project or job, then none installs, uploads, changes or renames a hook or names a path or command (a test feeds each with a path-like value and expects a refusal).
48. Given a hook call, then it runs without a shell (`Command::new(path)`), with a cleared environment holding only `PATH=/usr/bin:/bin`, `CURVYO_HOOK_PROTOCOL=1`, `CURVYO_EVENT` (`start`, `set`, `end`), `CURVYO_ADDON` (the id), `CURVYO_VALUE` (`set`: integer 0 to 100; `end`: `done`, `stopped` or `failed`) and `CURVYO_ARGS` (the integers, space-separated), working directory `/`, stdin `/dev/null`, stdout and stderr to the journal cut to 4 KiB; no string from a project, job, file name or client name reaches it (a fixture hook writes its environment to a file and the test compares it exactly).
49. Given a job on the fake controller with markers, then `start` runs before the first line, each `set` runs only after the `ok` of the preceding `G4 P0` and the marker line is never sent to the controller, and `end` runs after the job ends with its result; hooks run one at a time on their own thread and never under the hub lock (a slow hook does not stop `Status` answers).
50. Given a marker with an unknown id or a bad number, then it is sent on as an ordinary comment, `jobs.log` gets a line, nothing runs and nothing is refused; given a Restart from line, then each add-on's last value before the restart line is applied first; given a Pause, then no event runs.
51. Given a hook that exits non-zero or is still running after 5 seconds, then it counts as failed (a running one is killed); the timeout is one constant, no option.
52. Given a failed `start` or `set` while a job runs, then the connector pauses before the next line (a feed hold as an owner's Pause; before the first line nothing has moved) and `Status` names the add-on and the cause (exit code or timeout); the app's state line reads "Paused: Air pump hook failed (exit 1)" or "... timed out"; an older app shows a plain "Paused".
53. Given the pause of criterion 52, then **Resume** retries the call first; an owner also has **Resume without the add-on** (`skip_addons`), which skips the add-on for the rest of the job and writes `admin.log`; a member has Resume only; Stop keeps the job listed for Restart from line (`0132`); a job that was started completes (m3wr).
54. Given a failed `end`, then the job result is unchanged, the Connector row shows "Air pump hook failed at job end: check the pump" and a log line is written; given the connector starts, then every configured add-on gets `end stopped` once (a pump left on by a crash is turned off).
55. Given the connector starts, then `admin.log` records each configured hook's name, path and SHA-256 and every failed call is a line; `curvyoctl audit` shows them; maintenance mode and foreground mode run no hook.
56. Given the shipped hook `pwm-sysfs` (args: chip, channel, period in ns), then `set` v writes the PWM's period and a duty cycle of period x v / 100 (whole nanoseconds) and enables it for v above 0, and `end` writes duty 0 and disables it; the test runs it against a stand-in directory for `/sys/class/pwm` (how the stand-in is given is the architect's design, not an environment variable, because the environment is cleared); **it is not tested on a real Raspberry Pi in CI** and the customer's one-time setup (`dtoverlay=pwm`, write access to `/sys/class/pwm` for the service user) is in the guide.
57. Given `docs/guides/connector-hooks.md`, then it states the contract (events, variables, exit codes, the 5 s limit, protocol 1 and its stability), the trust rule (a hook runs as the connector's user and can read its keys and tokens), where hooks live and who may install them, and the PWM setup; given the messages `GetAddons`, `Addons`, the `Status` pause cause, `Resume` with `skip_addons`, the marker and both configuration spellings, then each has a golden file.

## Tests

Slice 1:

- Core: head record validation, default head, effective limit (head value else machine value), stored round-trip with the old fixture and a new one in `tests/fixtures/` (golden file for criterion 10).
- Job gate and estimate tests with the 18000 case and the empty-feed case (4 to 6); golden G-code equality (12).
- Frontend: Heads section rows, page pick, inline delete (1 to 3, 8); wasm session test for undo (6).

Slices 2 to 4:

- Core (`curvyo-laser-core`): Scale power as a pure function with the 10 W / 40 W / cap cases (19); remembered watts and the mismatch rule with exact tenths (15, 18); default interval from the spot (27, 28); the `M67` and marker writers with goldens and the byte-identical case for a machine without add-ons (34, 38 to 41). Goldens in `tests/fixtures/` for the new record and project formats, old files unchanged (24, 31, 37).
- Connector (`curvyo-connector-core` module `addon`, `-io` module `hooks`): configuration validation table (45), marker grammar, failure decision, message goldens (57); integration tests with tiny fixture hooks in `tests/fixtures/hooks/` against the fake controller: environment compared exactly (48), order of `start`/`set`/`end` and the sync on `G4 P0` (49), non-zero exit and the 5 s timeout with a slow hook that must not block `Status` (49, 51), pause, Resume, Resume without the add-on, owner and member rights (52, 53), `end stopped` at start (54), refusal of unsafe owners and modes with `--hooks-dir` (46), `admin.log` lines (55). Timing tests use thread CPU time or a passed-in clock, never wall time; the 5 s limit is tested with an injectable limit.
- Frontend: watts line, check with Scale power and Scale all, Materials tab detail, head line in the Output group (13, 17 to 20, 23); Add-ons section, Air flow field, Connection group list and the pause line (34 to 36, 43, 52). Acceptance tests are written by the tester from this file before the code is read.
- Not automated: the real Raspberry Pi PWM (56) and the `M67` scale on a real grblHAL board (38): the customer tries them at the demo; the PR says so.

## Out of scope

- Add-ons, air flow and any connector output (slice 4); writing head values to the controller (never, `0174` Frage 546).
- Auto-detecting a head; manufacturer head catalogues; cost or lifetime of a head.
- A shared head concept for CNC spindles or embroidery before a second family needs it.
- Re-scaling existing materials in bulk (Scale power converts one setting or job at a time on the maker's press).
- Slices 2 to 4: scaling speed or passes with the head; kerf and kerf compensation (a feature of its own, needs a meaning line); the app enabling, configuring or installing a hook; hooks uploaded through the network; option B and C of ADR gy9m (built-in drivers); a second kind of add-on (camera, rotary, enclosure fan) and more than one air pump per machine; a flow sensor or any check that air actually flows (the connector knows only that the call succeeded, ADR gy9m); automatic line interval for every image (Frage 41dv C); writing add-on values to the controller's settings.

## What changes accepted behaviour

Nothing for machines without heads. For a machine with heads, the feed limit, the written feed clamp (so the G-code changes where a feed exceeds the head's limit) and the estimate follow the active head instead of the profile's single value; a device on an older build skips the laser records the new build writes until it is updated (never overwritten); `0026`'s profile gets the `heads` field; `0150` stays (numbers still always exist), slice 2 adds the watts reading only. Slices 2 to 4 add: the watts a number was set for (project and material record), a head's spot size (record and project), the add-on and the operation's air flow (record and project), and on the connector `[[addons]]` (`CONFIG_FORMAT` up), the messages `GetAddons`/`Addons`, an optional pause cause in `Status` and `skip_addons` in `Resume`, all additive on protocol 1. A machine without heads or add-ons is unchanged and its job file is byte-identical. Hooks run foreign code as the connector's user; they are installed by root only (ADR gy9m).

## Fragen

**Frage 889b (HEAD-WHERE): where do heads live?**
A: in the machine profile as a list, active head on the page's machine copy. B: one machine profile per head (copy the profile; works today, no new concept, limits not shared). C: a separate heads library. Recommendation: A. Default: A. (UX observation, see Frage z75e: with A a physical swap means changing the pick on every open page; the customer confirmed that on 2026-12-10.)

**Frage z75e (HEAD-MOUNTED): which head is mounted?** Answered by the customer 2026-12-10: A.
A: each page picks its head (as 889b A); one press per page. B: a "Mounted" choice per machine in the Machines tab that pages take on Update pages. Recommendation: A. Default: A (customer chose A; no "Mounted" choice per machine).

**Frage xrkb (HEAD-MODES): how is the 40 W / 20 W switch modelled?**
A: a head has power modes (nested list). B: every mode is its own head entry. C: a single "power limit" field on the head. Recommendation: B (one concept). Default: B.

**Frage 1d73 (HEAD-MATERIAL): material numbers and heads?** Answered by the customer 2026-12-09: B.
A: nothing changes, percentages stay. B: settings remember the watts; a mismatch shows a warn check with Scale power. C: material entries are tagged per head. Recommendation: B in slice 2. Default: A until slice 2 (customer chose B, built in slice 2).

**Frage n9jc (HEAD-JOB): a job prepared for another head?**
A: warn check, keep or Scale power, never blocks. B: silent. C: blocks until confirmed. Recommendation: A. Default: A.

**Frage 41dv (HEAD-SPOT): is the spot size used?**
A: not at all. B: optional field; when set it is the default line interval and kerf suggestion and the test grid range. C: B plus automatic line interval for every image. Recommendation: B in slice 3. Default: A until slice 3.

**Frage 908s (HEAD-ADDONS): how is an add-on such as the air pump driven (slice 4, own ADR, after the heads)?** Answered by the customer 2026-12-10: "A+B; it can also be a USB device. I would propose an installable hook for the connector." Meaning: both the controller route (B) and a connector-host route (A, widened to PWM or a USB device), the host route by an installable hook; mechanism in ADR gy9m, Proposed.
A: Linux PWM through sysfs, written by the connector on the Raspberry Pi (`[addons]` in `connector.toml`, flow in the job or a message; no new dependency, Linux only). B: through the controller only: `M8`/`M9` on/off as today, analog flow by `M67`/`M68` where the firmware has an analog output (grblHAL); no connector hardware. C: a separate network device (e.g. an ESP relay) with its own protocol and pairing. Recommendation: B for on/off (already built), then A for flow. Default: B (nothing new is built). Customer: A and B, host route by an installable hook (ADR gy9m).

## Links

Requirements: R-MFG-014 (new), R-MFG-001
Depends on: `0026`, `0171`, `0174` (reads controller settings), `0150`
UX notes: `ux-notes.md`; architect: `adrs.md`
Related: `0028` and `0112` (materials, test grid), `0160` (work areas as a list), `0161`, `0064`
PR: -
