# Technical debt

Known problems and deliberately accepted trade-offs, each with the ADR that
caused it and the ADR or story that would resolve it. An entry here is a
tracked decision, not a complaint — adding one is how an accepted shortcut
stays visible.

Most entries are costs an accepted ADR chose to pay; some are shortcuts a feature slice took
(each names its slice). An entry is removed when its resolution lands, or stays with the note that
it is accepted for good.

## Two USB adapters without a serial number are told apart by their socket only (`specs/0177-connector-multi-machine`, ADR r7rs decision 6, 2026-12-30)

Many cheap adapters (CH340) have no serial number. The connector then stores the `/dev/serial/by-path/` name, which means
the USB socket. A restart no longer swaps two machines, but swapping their plugs does, and a job then goes to the wrong
machine. Moving one plug gives "Port not found" until the port is picked again. Adapters that all ship with the same serial
number are treated alike, but only when both are plugged in while the port is saved: a twin plugged in later can take over
the `by-id` name of the first. Two cutters of the same model on `gpgl-usb`
cannot be told apart at all, so only one may be on a connector (criterion 15). On macOS and Windows the port name is kept
as the system gives it. GRBL reports no identity of its own, so a check on connect would not catch two boards of one kind.
**Resolution:** none planned. A name the maker writes to the board could be compared on connect once somebody asks (GRBL's
`$I=` text is a candidate, not checked for the supported firmware).

## The Loro fork waits for an upstream release (`specs/s3ax-same-bytes-everywhere` task 6.7b, ADR vtqk decision 16, Frage 3mp4, 2026-12-31)

`loro` and the crates under it come from `https://github.com/curvyo/loro` (tag `curvyo-1.21.4-order.1`, `[patch.crates-io]` in
the workspace `Cargo.toml`): Loro 1.21.4 with its hash-order tables written in key order (8 files in `loro-common` and
`loro-internal`) and an `lz4_flex` 0.11.6 copy, used by `loro-kv-store` by path, whose match finder hashes four bytes on every
target. **Offered upstream as https://github.com/loro-dev/loro/pull/1491** (2026-12-31, not reviewed yet): the key-order change is a pure writer change on upstream `main`;
one test there, `test_travel_change_ancestors`, expected the hash order and is adjusted in that PR (the fork carries the same adjustment from tag `curvyo-1.21.4-order.1` on);
the `lz4_flex` hunk changes the compressed bytes of every 64-bit user and is not an upstream candidate as it stands.
Resolution: remove the `[patch.crates-io]` entries and the `deny.toml` git source when a Loro release writes these tables in a
fixed order (and no longer compresses with a pointer-width-dependent match finder); `curvyo-document-core/tests/loro_bytes_golden.rs`
then decides whether the bytes still agree.
Each tag bump checks the RustSec advisories of upstream `loro` and `lz4_flex` by hand: `cargo deny` matches advisories by
registry source, so a crate taken from git is not covered (not confirmed by a test).

## The kurbo fork waits for a "libm always" switch upstream (`specs/s3ax-same-bytes-everywhere` task 4.5, ADR vtqk amendment 3, Frage jd7y, 2026-12-31)

`kurbo` and `polycool` come from `https://github.com/curvyo/kurbo` (tag `curvyo-0.13.1-libm.2`, `[patch.crates-io]` in the
workspace `Cargo.toml`): kurbo 0.13.1 and polycool 0.4.0 with every inexact float call on `libm`. The tag is bumped by hand
(Renovate does not read it; `renovate.json` keeps the registry versions still). **The upstream issue to linebender for a
"libm always" feature is not filed yet.** Resolution: remove the `[patch.crates-io]` entries and the `deny.toml` git source
when a kurbo release computes on `libm` with `std` on; `curvyo-geometry-core/tests/kurbo_bits_golden.rs` then decides whether
the bits still agree. Each tag bump checks the RustSec advisories of upstream `kurbo` and `polycool` by hand, for the same
reason as the Loro fork.

## The tool table copies the library's step-down range and name limit (`specs/cac8-machine-follows-the-controller` slice 4, ADR nht4, 2026-12-27)

`curvyo-connector-core::tool_table` checks a row's step-down (0.1 to 25 mm) and name (1 to 40 characters) with its own
constants. The library's own `StepDown` and `MAX_TOOL_NAME_CHARS` are in `curvyo-cnc-core`, which depends on
`connector-core` and not the reverse. A test in `curvyo-cnc-core/tests/` fails when they part. Resolution: the step-down
unit moves into `machine-formats-core::units` beside `FeedMmMin` at a later release of that crate, and both crates use it.

## A changer pocket cannot be empty, so the tool table swaps pockets (`specs/cac8-machine-follows-the-controller` slice 4, ADR nht4 decision 6, 2026-12-27)

In `machine-formats-core` v0.1.0, `Pocket.tool` is a required T number. From the tool table, a row can take a pocket
by swapping numbers with the pocket it picks; no row can give its pocket up to nobody. Resolution: if a customer needs an
empty pocket, `Pocket.tool: Option<u32>` in a new machine config format (a `machine-formats` release, an x7wr version
step).

## A grblHAL job has no released entry point after its first canned drill (`specs/x0k2-continue-job` slice 1, adrs X3, 2026-12-17)

Continue job rebuilds the state before a pass start with the words of Curvyo's own change and probe lines (`G53`, `G38.2`,
`G10`, `G43.1`, `G49`, `M6`, `T`); the canned cycles `G81`, `G83` and `G98` that a grblHAL job writes for Drill are still
refused, in the strict and the scoped rebuild alike. So after the first canned drill of such a job no entry point is
released and Continue job offers the cause "Cannot rebuild the state before line n: G81" (a job without a canned cycle,
GRBL included, is not affected). Resolution: bkdk's canonical interpreter replaces `modal`, or the scoped rebuild learns the
retract and the cycle state.

## A foreign `G53` after a reset on a machine without homing goes to a counted-from-power-up position (`specs/x0k2-continue-job` slice 4, adrs X8, 2026-12-23)

A machine that cannot home (`$22=0`) counts its machine position from where the board started. After a reset its
position is the operator's word (Continue job's Workpiece confirm), and Curvyo's own entry retracts in work coordinates
(`G0 Z<z>`), never with `G53`. A foreign file whose remainder contains `G53` still sends it, to a machine position that
names no fixed place there, as a fresh run of that file would. Curvyo's own jobs write `G53` only with a tool-change plan,
and an entry with a stored plan stays refused on such a machine ("Tool change needs a homed machine"). Resolution: the
shift and turn of the remainder (slice 6, criterion 30) copies `G53` lines unchanged on purpose; refusing them on
a machine without homing is a later rule if a customer meets it.

## A grblHAL changer job with `G43` releases no entry point after its first tool change (`specs/x0k2-continue-job` slice 3, adrs X7, 2026-12-23)

`curvyo-cnc-core/src/gcode/m6_change.rs` writes `G43` and `G43 H<n>` for a grblHAL changer with a tool table, and `modal` refuses
both in the strict and the scoped rebuild (only `G43.1`, the sensor's own length, is taken). So such a job releases no point
after its first change, and the tool length of its table never reaches the work-offset rule of X7 (`StopPoint.length` is stored
for a fixed-sensor job only). Nothing is designed around it: a job of this kind continues only before its first change. Next
step: the scoped rebuild takes `G43 H<n>` once the table length is read live, or bkdk's canonical interpreter replaces `modal`.

## The connector is not copied for an AppImage, and the installers are not signed or notarised (`specs/crx6` slice 3, ADR 0107 decision 1, 2026-12-22)

`release.yml` builds deb, rpm, NSIS and dmg with the connector next to the app's executable, as workflow artifacts only. An
AppImage start would read "connector program not found": the app does not yet copy the program to
`<app data>/connector-bin/<version>/` (`find_program` takes the app's folder only; `0169` plan item 12.5). Nothing is signed:
macOS signing and notarising of the connector with the app, Windows signing with the installer (`0169` plan item 12.4), and a
GitHub Release are not built and are the customer's decision. **Resolution:** the copy in the app when AppImage is wanted; the
signing steps in `release.yml` once certificates exist.

## A failed token save after a first setup leaves a connector owned by a token nobody holds (`specs/crx6` slice 1, ADR 0071, 2026-12-21)

The token comes back once, with `ConfigApplied`, and the first applier becomes owner. When storing it fails after the apply
(credential store gone, disk full), the connector has an owner and no client holds the token. The same gap is in `curvyoctl`,
whose store is opened before it sends but can still fail on write. The app now says so instead of calling the setup done.
**Resolution:** a reset at the connector's host (`curvyoctl reset` there), or a two-step setup in which the connector confirms the token before the owner takes effect (an ADR 0071
change, a customer decision).

## The Machine pane's Settings tab is slice 1 only (`specs/3q0n` slice 1, ADR fv64 and me2y, 2026-12-13)

Accepted gaps: (1) `curvyoctl settings` names the connector with `--connector <name>` (the other
verbs take it as a positional, which would clash with the keys); (2) no value locks, no
`Locked` outcome and no client kind in `Hello` (slice 2, ADR xw54); (3) the profile fill (rapid,
acceleration, laser mode, max power, bed size) exists for the laser profile only, a CNC profile has
no such fields yet; (4) Read stays offered in an alarm, because GRBL answers `$$` there and the
connector takes the read (accepted `0174` behaviour), although S1-C8 names Alarm for Read and
Write; Write is refused there; (5) grblHAL numbers the catalogue does not name are raw rows, and
the `$ES` enumeration of ADR fv64 (alternative D) is deferred; (6) the machine pane has
Settings, Set up (slice 1b) and Jog (slice 4, the footer pad is gone); Points, the test run and
the jog devices (slices 4c, 4b, 5, 6) are not built.

## A New workspace cut off after its genesis leaves an orphan room (`yccg-cloud` PR c1, ADR 0040 note 2026-12-17, 2026-12-17)

A browser's New workspace (criterion 44) writes the room's genesis before anything local. When the
page closes or crashes after the genesis reached the relay and before the local record is written,
the server keeps the room with its keyring and, when the relay had stored it, the sealed first
snapshot (the list with the document's name, the empty document): linked to and counted to the
account, listed on no device, readable by nobody else, and deleted with the account or its old
cloud space. Within the same page a retry makes no second room (same session), and Cancel deletes a
room whose session was admitted and caught up (`workspace_room_admitted`), dialling again when the
link is down; a `Deleted` that does not come within 15 s keeps the key and the marker, and the
browser deletes the room at its next start (`lib/heldSweep.ts`). A session admitted only up to the
relay's `Welcome` and cut before it caught up is not known as admitted, so its Cancel deletes
nothing. **Resolution:** a clean-up of unlisted rooms by their admin device, or an admin view of a
room's age and size, if such rooms are seen in practice; accepted until then.

## `openidconnect` pulls `rsa` 0.9 under a `cargo deny` ignore (`yccg-cloud` slice b, ADR k68q decision 8, 2026-12-08)

The customer chose the `openidconnect` crate (Frage qe0w B). Version 4.1.0 requires `rsa ^0.9.2`,
which carries RUSTSEC-2023-0071 (Marvin timing attack on RSA private-key operations); `rsa` 0.10.0
(2026-11-08) is fixed, but `openidconnect` does not use it yet. The server only verifies RS256
signatures with public keys and holds no RSA private key, so it is not exposed; `deny.toml` ignores
the advisory with that reason. **Release-blocking (Proposal):** no Curvyo release ships while the
ignore is present unless the customer decides otherwise. **Resolution:** remove the ignore when
`openidconnect` resolves to `rsa >= 0.10.0`; checked at every Renovate update of either crate and
before every release (`cargo tree -i rsa`).

## The server cannot check that the hop to it is encrypted (`yccg-cloud` slice a, ADR 7xv5 decisions 5 and 6, 2026-12-09)

Replaces "The cloud's proxy-to-server hop is plain HTTP" (2026-12-08). The server speaks plain HTTP
(Frage eypw A, answered 2026-12-09) and listens on `127.0.0.1:8787` when nothing is configured, so a
proxy in its network namespace or a TLS sidecar in its pod keeps the hop on one machine. An address
the operator sets on purpose (flag, environment or config file), loopback or not, is simply used:
no start refusal, no extra key, no warning at start (customer, 2026-12-09, Frage 4vp1, a variant of
A; certificate files in the server, option B, declined). The server cannot check that the hop to a
non-loopback address is encrypted; if it is not, an observer on that hop reads session cookies,
bearer tokens, relay tickets and OpenID callback parameters in clear (content stays sealed).
**Resolution:** none planned; a documented operator responsibility (guide, security document §12.3
X5). Note 2026-12-11 (`yccg-cloud` PR a2): loopback by default; an address the operator binds on
purpose makes the hop's encryption his responsibility (X5). Every example of
`docs/guides/proxy-examples/` keeps the hop on loopback (same host, the server's network
namespace, or a TLS sidecar in the pod).

## Standing alert lines are announced on every visit, and read-only rows are not labelled (`yccg-cloud` PRs a0 and a2, UX review 2026-12-11)

The a0 plain-address notice (`PlainAddressNotice`) and the a2 cloud line (`CloudLineView`) are
`role="alert"` on every mount, so a screen reader announces the same standing state each time the
Share tab is opened; ux-notes 8 asks for once per session. The read-only Server rows (the a2 cloud
address in `CloudAddressRow` and the linked row in `ShareTab.tsx`) draw the label "Server" and
the address as two texts, not tied by `role="group"` and `aria-labelledby` (or a `dl`).
**Resolution:** one follow-up for both: announce a standing line only the first time it mounts in
a session (a module-level flag), and tie each read-only row's label to its value.

## The cloud's web files carry no validator (`yccg-cloud` PR a2, 2026-12-11)

`curvyo-sync-server/src/web.rs` marks hashed files `immutable` and every other file `no-cache`,
but sends no `ETag` or `Last-Modified`, so a browser downloads the fonts and word lists again on
each load instead of revalidating them. **Resolution:** an `ETag` from size and modification time
with `If-None-Match`, when a slow link shows the need.

## `grbl-tcp` sends jobs to the machine unencrypted (`0173`, ADR 7xv5 decision 7, 2026-12-09)

`curvyo-connector-io/src/tcp_link.rs` streams the job text, status and `$$` settings in clear to a
GRBL network controller (Frage 534 A, 2026-12-05); the firmware speaks no TLS and asks no password.
It conflicts with R-SYS-015. **Decision (customer, 2026-12-09, Frage xznn, a variant of A):** a
documented exception; the connector connects as today (no `plain_network` key, no confirm, no
refusal), and the README and the connector guide carry a visible warning with the recommended
isolated-network setup (for example a Raspberry Pi as access point running the connector).
**Resolution:** a secured controller transport when firmware offers one.

## A sign-out or group change at the OpenID provider reaches the cloud only when the session ends (`yccg-cloud` slice b, ADR k68q decision 6, 2026-12-08)

The cloud keeps no provider token, so a user disabled, signed out or removed from a group at the
provider keeps his cloud session up to its idle (7 days) or absolute (30 days) limit; admin rights
follow within 12 hours. The cloud admin's disable is immediate. **Resolution:** OpenID Connect
Back-Channel Logout 1.0 when a provider and a customer need it.

## SIGKILL, power loss and a forced shutdown cut a running job (`yccg-cloud` slice d, ADR m3wr decision 7 J9, 2026-12-09)

Replaces "A service restart of the connector host stops a running job" (2026-12-08). After slice d a
termination signal finishes the running job before the connector exits, a second one stops it
safely, and the unit has `TimeoutStopSec=infinity`. What remains: SIGKILL (`systemctl kill -s KILL`,
the OOM killer), power loss, and a host shutdown that its target forces after `JobTimeoutSec`
(30 minutes on systemd's shipped targets, where the second SIGTERM still gives a safe stop and only
the final SIGKILL cuts). A cut job comes back interrupted and is never resumed automatically (J16).
**Resolution:** none planned; a UPS for the connector host and the machine is the operator's.

## The Style area of a selected clip group does not show the content's style (`0067`, UX re-check, 2026-11-30)

With a clip group selected the Style area shows a solid black fill (a gradient content rectangle clipped by an unfilled ellipse) and, once the clip is a path, a Markers section the content does not have. A plain group of the same two objects shows the same, so this is the group behaviour of `0023`, not caused by clipping, but `0067` criterion 22a and ux-notes P9 ask the panel to reflect the content. **Resolution:** read the style of a clip group from its content (not the clip), a small story of its own.

## The PCG32 generator exists twice, in ui-core and in codes-core (`0170` slice 4, ADR 0108 amendment A4, 2026-12-04)

`curvyo-codes-core/src/scan/noise.rs` is a copy of `curvyo-ui-core/src/tiling/pcg32.rs` (M. E. O'Neill's
`pcg32_oneseq`, `docs/guides/pcg32.md`): a `*-core` crate may not depend on ui-core, and the noise of the scan
conditions needs the same bytes on every platform. Both copies are checked against
`tests/fixtures/tiling/pcg32.json`, so they cannot drift unseen. **Resolution:** one `pcg32` module in a
core crate both depend on (a small shared crate needs an ADR), when a third user appears.

## A QR series of `0170` slice 5: what is not built yet (ADR 0111, 2026-12-04)

Built: the register, the derived cells, the canvas, Export SVG and Convert to paths. Not built, each a gap
in ADR 0111 decision 10 that a later slice closes: (1) **jobs of the four machine families, print and the
page thumbnail** still read the stored code, which for a series is its first row; so a job of a document
with a series is refused ("A QR series cannot go into a job yet: Convert the series to paths first"), never
written partly. (2) **Streaming:** an export expands the whole series in one path, so it is capped at the
Convert cap (32 MB of outline, with the message naming how many codes fit); ADR 0111 asks for one instance
at a time. (3) **Per-row Background:** Convert to paths of a series drops a code's Background part (it never
burns). (4) **A blocked row's cell** is left empty on the canvas instead of a dashed frame with its row
number. (5) **The Column pick list** inside a template text field is not built: a `{column}` is typed
(the Placeholders line names them). (6) A refusal of Create clone, Booleans, Combine and Stroke to path on a
series is silent (the command does nothing); a generated code cannot have linked clones today (a clone converts
it to a path first), so the refusal "Unlink the clones of this code first" is a guard. **Resolution:** a
slice of its own that streams `series::row_record` into the output consumers.

## Every editing step in a very large document pays for the whole-document read (`0158` slice 4, PR #87 and #118, found 2026-11-29)

In a document of 100 000 nodes every editing step costs about 335 ms in a release build, because the
session's whole-document read (`DocumentRead::of`, the object cache of `curvyo-editor-wasm`,
`session/object_cache.rs`) is rebuilt once per document version and walks every node of the CRDT; the step's
`sync_context` and the next frame's `draw_list` both need it. It is on `main` since PR #87 (`0044`, the read
cache, 2026-10-10) and PR #118 (`0050`, the step's reads, 2026-10-14), not caused by `0158`; found while
measuring the Blob merge (`blob_merge_cpu_time`: 387 ms for the commit, of which the merge itself is about
50 ms). **Resolution:** an incremental read that updates only the nodes a step changed (architect, a story of
its own); until then `0158` criterion 22 bounds only what the merge adds to a plain stroke (100 ms).

## The stroke shape recogniser duplicates vectrace's circle and ellipse fit (`0158` slice 5, ADR 0095 H1, 2026-11-29)

`curvyo-geometry-core::stroke_shapes` (the recogniser of hand strokes) repeats about 60 lines of the
least-squares circle fit and the moment-based ellipse fit that `vectrace` keeps private (`0088` part B,
`fit_outline`, tuned for traces with a fixed 0.2 mm tolerance). The tolerances differ on purpose (a
hand stroke is not a trace), but the maths is the same. **Resolution:** a public fit API in `vectrace`
(circle and ellipse fit of a point list), taken in `stroke_shapes` when `vectrace` next gets a release
(a fix goes to that repo, CLAUDE.md §6).

## `ChunkView::samples` returns the width as bare `Option<f64>` (`0158` slice 3 review, 2026-11-29)

`curvyo-geometry-core::ChunkView::samples` returns `(Point, Option<f64>)` with the width in millimetres
(CLAUDE.md §5 units). The type runs on into `curvyo-render-core` (`build_pencil_chunk`, `pencil_preview.rs`)
and `curvyo-editor-wasm` (`pencil.rs`, `pencil_brush.rs`). **Resolution:** `Option<Length>` through all of
them, one refactor commit.

## No native-versus-wasm golden of stroke burns (`0166`, `adrs.md` B12, 2026-11-28)

The GRBL goldens of `specs/0166` (`curvyo-laser-core/tests/burn_goldens.rs`, `burn_*.gcode`) run
natively only. Their stroke loops come from the geometry-core kernel, which used kurbo `hypot` on the
platform's libm until the kurbo fork (ADR vtqk amendment 3) and now computes on `libm`; the golden
still has no wasm32 leg.
**Resolution:** run `burn_goldens.rs` under `--target wasm32-unknown-unknown` in CI like
`adjust_goldens.rs` (ADR 0073 §1). (issue: [#538](https://github.com/curvyo/curvyo/issues/538))

## Release budgets that already failed on main (audit 2026-12-02, single-threaded, quiet machine)

Not caused by the machine families; listed so they stay visible: `0101` 29 b (16 to 27 ms of 16),
`0126` phase 4 frame_phase "all selected" (205 to 218 ms of 32; 44 to 48 ms of 12), `0087` 14 image
copy (61 to 68 ms of 50), `0144` 17 QR v40 (92 to 105 ms of 100, flaky). **Resolution:** a perf/tester pass
per story owner; the nightly budget job shows them.

## Two very slow `0158` tests hit the timeout under a parallel gate (2026-11-30)

`curvyo-editor-wasm::acceptance_0158_slice3_tester::c10_far_part_of_the_preview_is_frozen_live_fit_batches_of_eight`
takes 25.8 s alone and `acceptance_0158_slice5_timed_tester::s04_answer_does_not_depend_on_how_the_samples_are_batched`
27 s; both hit nextest's 90 s timeout under a parallel gate and now get 180 s in `.config/nextest.toml`.
**Resolution:** a nightly profile or a smaller input; a tester task. (The `0016` rotate scaling test
measures thread CPU time already.)

## Every editor-wasm acceptance test links its own large binary (machine families, 2026-11-29)

`curvyo-editor-wasm/tests/` holds several hundred integration test files; each links the whole crate with
its dependencies into its own debug binary, so `target/debug/deps` grew past 600 GB during the machine
families work and filled the disk twice (linker bus errors, "No space left on device"). **Resolution:** merge
the tester files into a few test binaries (one `tests/acceptance/main.rs` with modules), and/or
`[profile.dev] debug = 0` for tests; a refactorer pass. Until then a long session deletes
`target/debug/deps` and `target/debug/incremental` when `df` drops under 25 GB.

## Machine families UI: review leftovers, long view functions and broken browser scripts (`0159`–`0161`, ADR 0098, 2026-11-29)

**Update 2026-12-02:** the 39 old-style spots of the UX review (`docs/design-drafts/2026-11-machine-families/
ux-review-2026-12.md`) and its P3 findings 25, 26, 29, 31, 32 and part of 28 and 30 are on the `ui/looks.ts`
tokens and components now. What remains:

- The browser scripts in `frontend/tests/browser/*.cjs` `fill()` the laser Power/Speed fields as text boxes,
  which are Value fields now (Frage 438 A); they are not part of the gate.
- `FamilyBodyView` (`panel/FamilyBody.tsx`, 1270 lines on 2026-12-09, the view's closures over one `body`) is far over ~60
  lines; the view functions of the Rust side, `MachineRowView` and `FieldView` are split.
- P3 28: the empty "Marking" lane heading stays, because `listGroups` keeps both sections with their drop slot
  (`ux-notes.md` 4.1); leaving it out on family pages is a UX decision.
- P3 30: the Fixture jobs header shows the count muted at the right, but its accessible name and `0103`
  criterion 1 still say "Fixture jobs (N)"; the criterion's wording needs updating.
- P3 33: the Fonts tag strip still grows its cells to fill each row; sizing them to their words shows the
  strip's border-coloured ground at a row's end (the P2 23 filler), so it needs a UX look first.
- The group captions inside family bodies (`HEADING` in `FamilyBody.tsx`, "Satin underlay" in `FabricsTab.tsx`)
  stay 11 px muted list captions, not the 12 px `SECTION_HEADING`.

**Resolution:** a UX decision on 28, 30 and 33, then a refactorer pass for the long functions.

## A code's glyph funnel does not fail closed (`0144` slice 2, ADR 0092 review, 2026-11-27)

`instance::generate` reads the glyph tables from the per-thread `GlyphRegistry` the session publishes.
`code_glyphs::glyphs_for` answers the included sans for a face it does not hold, and a kind with a `Font`
parameter and no table draws its code without text (only a `glyph_missing` notice). Today every writer
publishes first, but a future writer that regenerates a code outside the selection would store wrong
outlines under the stored `FontRef` without a refusal.
**Resolution:** a write funnel (`plan_resize`, `plan_value`, `switch_kind`, `place`) refuses a `Font` kind
whose named face is neither in the registry nor mapped there as missing, and the registry holds the included
sans on every publish. Trigger: the next writer of generated objects, or slice 3.

## 1D code keys in the host (`0144` slice 2, ADR 0092 review, 2026-11-27)

`instance_resize::free_view` reads the keys `module_width` and `bar_height` for the live readout of a free
resize ("Module width 0.40 mm"), so a `Resize::Free` kind without them gets no preview at all, and
`instance_switch` treats the key `width` as derived. The gear's `GEAR` readout is the older case of the same.
**Resolution:** the kind names its readout keys and its derived keys in the contract (for example
`Resize::Free { x, y }` and `Param.derived`). Trigger: a second `Free` kind or a family other than codes.

## Code keys of the two colours in the host (`0144` slice 4, 2026-11-27)

Slice 4 adds to "1D code keys in the host": `generators/panel.rs` hides the rows `finder_colour_on`, `finder_colour`,
`background` and `background_colour` on a laser page and names the steps "Change finder colour" and "Change background"
from them; `instance_value.rs` starts `finder_colour` from the fill when `finder_colour_on` is switched on; the contrast line
reads the part keys `background` and `finder`. Same remedy as there: a declared "colour group" in the manifest.

## No native-versus-wasm golden of the codes (`0144` slices 1 and 2, 2026-11-27)

Criterion 1 asks for equal output native and `wasm32-unknown-unknown`; the codes goldens and the glyph table
builder run natively only. Equality rests on the code using only IEEE basic operations (ADR 0092 review 1).
**Resolution:** run the SVG goldens of `curvyo-codes-core` and one EAN-13 with text through the wasm build,
as for the other `*-core` goldens once a wasm test runner is in CI.

## The copy kernel writes anchors more than once (`0154`, ADR 0088 decision 9, 2026-11-26)

`objects::copy_subtree` (paste, duplicate, every import, the fill of `0154`) copies every register
with `copy_map`, then rewrites the anchor ids with `renumber_anchors` and the points with
`translate_meta`. A new object costs about 23 µs in a release build; a fill of 50 slots with a page
of 200 objects takes about 0.40 s, so `0154` criterion 8 asserts 500 ms instead of 100 ms.

**Resolution:** write each register once, with the new anchor ids and the offset applied while
copying (behaviour-preserving, measured with `into_slot_budget.rs`); then tighten the `0154` budget.

## Document library: the browser's member reads on the page's thread (`0137`, 2026-11-24)

In the browser build the Library reads the members of a changed stored entry (and unpacks a file
without `library.json`) on the page's thread, not in a Web Worker as ADR 0084 decision 10 proposes.
A first scan of many changed documents can hold the page for that time.

**Resolution:** move `WasmLibraryIndex::put` into a worker with the wasm module, as the recovery
worker of ADR 0079 does.

## Foreground mode and `--require-local-start` stay as a legacy (`0128` A28, Frage 247 A, 2026-11-20)

The run flags of slices 2 and 4 (`--fake-controller`, `--serial`, `--require-local-start`,
`--pair`) still start the connector in foreground mode, with the terminal's Enter as the start
press. Tests and demos use them; the service never does.

**Resolution:** move the tests and demos to a configuration applied with `curvyoctl`, then remove
foreground mode and the terminal press.

## The open setup window and TCP relays (`0128` A4, addendum D6, 2026-11-20)

For 30 minutes after each start of an unconfigured connector, the first host on the local network
that applies a configuration becomes its owner. The local-address check sees the TCP peer, so a
relay on the host or the LAN (nginx `stream`, `ssh -R`, Tailscale serve, Docker's userland proxy)
makes every peer look local.

**Resolution:** accepted (ADR 0071 decision 2); the guide says to set the connector up before it is
exposed through a proxy or tunnel. Enrolment through the relay (slice 6) may replace the window.

## `jobs.log` and `admin.log` are never rotated (`0128`, addendum D9, 2026-11-20)

Both logs only grow. `GetLog` reads their ends backwards, so a long log costs disk, not time.

**Resolution:** a size limit with one rotated file, when a workshop shows the need.

## `curvyoctl` links all of `curvyo-storage-io` for the credential store (`0128`, addendum D2, 2026-11-20)

The credential store lives in `curvyo-storage-io`, which also brings the font list, zip and the
trash: 145 crates in `curvyoctl`'s tree instead of 82 with the keychain crate alone.

**Resolution:** move the credential store into a crate of its own (needs an ADR) if build time or
binary size bites.

## Test grid chips overlap the page label and the Operations toggle at the page top edge (older than `0123`, 2026-11-19)

The chips of a test grid placed at the top edge of its page sit on the page label and the
Operations toggle. Seen in the `0123` browser check; it predates that slice.

**Resolution:** place the chips inside the grid's frame or move the page label and the toggle
clear of them.

## Home, End and the strip keys on the test grid bar (older than `0123`, 2026-11-19)

Home and End and the strip keys (the arrow keys of a segmented strip) do not work on the test
grid bar the way they do on the Dither strip and the other segmented pickers. Seen in the `0123`
UX review; it predates that slice.

**Resolution:** give the test grid bar the shared strip key handling.

## A raster job at the dot limit is built on the main thread (`0123`, ADR 0069 §12, 2026-11-19)

The sweeps of a raster job are worked in ticks of 300,000 dots on the main thread (one share per
animation frame), and Export or the Toolpath view builds the rest at once. An item near the
50,000,000-dot limit therefore takes about 170 ticks (a few seconds of shares) before its numbers
settle, and pressing the Toolpath view or Export during that time blocks the frame for the whole
remaining build (up to a few seconds in a release build). The edit frame itself stays within
50 ms (criterion 37 d).

**Resolution:** build the job in a worker (needs the session's inputs to cross the worker boundary,
ADR 0001), or let the Toolpath view and Export wait for the ticks.

## Each engraved image holds its grey pyramid beside the working image (`0123`, ADR 0068 §3, 2026-11-19)

The job and the canvas now share one working image per asset (the canvas draws the copy the job
decoded and the job takes the canvas's), and the job and the Operations view's preview share one
grey pyramid per asset. The pyramid still adds about 1.3 bytes per pixel next to the RGBA working
image (about 21 MB for a 16 Mpx picture), kept while the image is in an Engrave.

**Resolution:** build the pyramid's first level from the decoded bytes and drop the working image
of an image the canvas does not draw, or keep only the levels the Interval reads.

## Two devices aligning one profile's sets at once can leave duplicate set copies (`0113`, ADR 0059 §10, 2026-11-16)

The set mirror of a page is aligned to its profile record by uid, creating a node for each set,
fixture or job the mirror lacks. In a shared project, two devices that align the same page before
they have synced each create the missing nodes with their own node ids; the merge keeps both, so
the page shows the set (or fixture) twice with the same `set_uid`. The alignment deletes a second
node of a uid, but it runs only on a newer record; until then the duplicate stays, and a set edit
on that page writes the mirror as it is. Development build, no compatibility promise; the
duplicate is visible and its trash removes it.

**Resolution:** derive the node ids of aligned nodes from the uid (as the format-36 migration's
sketch page), or run the alignment after a merge that brings in set nodes.

## Layout commands on 200 pages take 38 to 66 ms in a debug build (`0109`, 2026-11-11)

One orientation change, drop or delete on 201 pages measured 38 to 66 ms thread CPU (cheapest of 3, debug build, developer machine);
the first test limit of 100 ms failed on the CI runner, so the test is now a regression guard at 500 ms. The layout is O(pages^2) by
design (ADR 0051). Look at it again if a project with hundreds of pages feels slow on a layout command; the 200-page check
(`0059` criterion 14, a budget the implementer's plan set, not the customer) measured about 4 % slower than before 0109 (draw
9 to 10 ms on a developer machine, cause unproven, probably the test's own set-up) and failed its 20 ms limit on the CI runner in
four of five runs, so its switch and draw limits are now regression guards at 50 ms.

## Concurrent page size changes, drops or deletes can merge into overlapping pages (`0109`, 2026-11-10)

ADR 0051 runs the page auto-layout only inside a local size command, drop or delete; reads, opens
and merges never write. Two devices that change the size of pages, drop or delete pages
concurrently each
move their own neighbours, and the per-page frame registers merge last-writer-wins, so the merged
plane can hold overlapping pages or a page moved twice. It converges and loses nothing; the overlap
stays until the maker drags it apart (a size change, a drop and a delete never separate pages
that overlapped before, ADR 0051 §2, §3, §3a).

**Resolution:** a "tidy pages" command, or a layout pass in the sharing story's merge-residue
handling (ADR 0015 Consequences), when a story asks for it.

## A live-shared document keeps a second copy of its log for checking updates (`0110`, 2026-11-11)

To keep a newer-format or malformed update out of the live document, `import_updates_checked`
(`curvyo-document-core/src/history/updates.rs`) imports each remote update into a trial copy of the
log first and checks it there. The copy is made once (when the document is attached to a live link,
or at the first import) and kept: it catches up with the local changes since the last import and
takes the same bytes as the document, so a check costs the update plus one walk of the objects
tree (the open-file validation, as before this story). A refused update drops the copy; the next
import forks again. Release, 1,000 objects: one remote edit at frame start 3.6 ms (main 3.1 ms);
the fork itself (about 5 ms with the warm-up walk) happens when the link is attached. The copy
doubles the log's memory for a live-shared document. Opening a file (`Document::open`) still
exports the whole oplog as JSON once to check the format registers.

**Resolution:** check the update's own changes without a copy (decode the update's change
metadata) and validate only the objects the update touches; measure with
`frame_start_budget_for_one_remote_edit_in_1000_objects` first.

## The variable-width and Spiro wasm budgets are not checked in CI (`0110`, 2026-11-11)

ADR 0053's amendment sets ≤ 4 ms in wasm for the typical variable-width outline and ≤ 16 ms for a
200-node freehand path, and the Spiro solves are budgeted at 4 ms; the budget tests
(`variable_stroke_cpu_budget.rs`, `spiro_cpu_budget.rs`) measure the native release build only. The
wasm figures were not measured in CI; a regression that only the wasm build shows (no SIMD, a
slower `f64` path) would go unnoticed.

**Resolution:** run the two budget tests under `wasm-bindgen-test-runner` in the nightly job,
measuring CPU time there (Node's `process.cpuUsage`), with the wasm limits.

## Stored Spiro curves depend on the solver version, which the format does not record (`0115`, 2026-11-12)

A Spiro path stores only its controls; the curve is derived by the solver. `0115` changed the solver
from G4 to G2 (customer SPIRO-G2 A, an exception to `0110` criterion 8), and nothing in the file says
which solver drew a path. A format-42 file opened on a `0110` build draws the G4 curve for the same
controls without warning, and a width profile slides with the shape. Live peers cannot diverge today
because documents with editable curves are not shared (ADR 0053, "Compatibility with older sync
peers"). ADR 0053 no longer claims a solver version in the cache key (the cache is in-process). The
rework of 2026-11-12 (ten fixed Newton steps, the last one drawn, no G4 fallback) changed the curve
of controls whose iteration does not converge a second time, still without a format change.

**Resolution:** before the share block is lifted, peers must agree on the solver version (capability
protocol) or the version is stored per path; the next change of the Spiro solver needs the same.

## Spiro G2 has no wasm test (`0115`, 2026-11-12)

`spiro_g2_reference_0115.rs` runs on native only (the wasm build of `curvyo-geometry-core` runs the
golden test only). The SVG export of Spiro paths has a golden since the tester's review
(`curvyo-editor-wasm/tests/spiro_0115.rs`).

**Resolution:** run the G2 property tests under `wasm-bindgen-test-runner` with the nightly budget
tests.

## No native-versus-wasm golden of the G2 walks (`0115`, 2026-11-13)

The Spiro answer is the same on one platform, but across native and wasm only within floating-point,
and can differ near the discrete decisions (`floor` in `wrap_turns`, the `drawable_step` bisection,
the `POLISH` switch, the `CONVERGED` break). No test compares a G2 walk native against wasm. Nothing
stores the curve (only the controls), so this is acceptable.

**Resolution:** a golden of the G2 walks run on both targets, with the wasm test above.

## The live Spiro stroke is tessellated off the screen too (`0115`, 2026-11-13)

The Pen's preview stroke is flattened at screen tolerance over its whole length. In a drawing
100 m wide (the `far x1000` family of `acceptance_0115_random_tester.rs`) that is some 30 000
triangles, most of them off the screen, up to about 1.7 ms of a pointer event of at most about
2.3 ms; laser-bed drawings stay at or below 1.2 ms. The test holds that family to one 16 ms frame,
the others to the 2 ms of criterion 3.

**Resolution:** cull the stroke's spans to the visible canvas before tessellation (a viewport
parameter for the render-core preview).

## Stroke to path of a variable width gives line segments (`0110`, 2026-11-10)

The fast variable-width outline (ADR 0053, amendment 2026-11-10) is a polygon on the 0.001 mm grid within 0.01 mm of
the exact edge, so Stroke to path and SVG export of a varying profile give many corner nodes instead of Bézier pieces.
A uniform profile still uses the exact stroke outline.

**Resolution:** fit cubics to the outline rings within the same tolerance when a story needs editable converted
outlines or smaller SVG files.

## Concurrent moves can orphan clones through containment (`0100`, 2026-11-09)

ADR 0045 §4 refuses a command that would put a clone inside a group its original draws, but two
legal moves by two peers (one moves clone C of G1 into G2, the other moves G2 into G1) merge into
a cycle. The reader makes those clones orphans and the repair after the merge deletes them, as for
the other link residue ADR 0015 leaves for the sharing story. An undo or object undo can build one
too; only the reader catches it.

**Resolution:** when the sharing story handles merge residue (ADR 0015 Consequences), lift the
later-moved clone out of the group (ADR 0014 §11) instead of deleting it.

## The pairing code's secret is `Copy` and never wiped (`0096`, 2026-11-04)

`PairSecret` in `curvyo-crypto-core::pair_code` (ADR 0040 decision 4) is a `Copy` 25-bit value, so
copies of it stay in memory after the pairing until overwritten; the code is also shown on screen
and typed. It protects a pairing for at most 5 minutes and 5 tries, so a later memory read gains an
attacker nothing once the slot is used or expired; the crypto review of M1 rated it non-blocking.

**Resolution:** make `PairSecret` a non-`Copy` type that zeroizes on drop and pass it by reference
through `PairStart` and the pairing state machine, the next time `pair_code` is touched.

## Mutual removal freezes a device group (`0096`, 2026-11-04, Frage 146 default A)

With DEV-ROLE A every paired device is an admin. When the only two admins of a room remove each
other at the same time (a stolen device that races its own removal), ADR 0010 §5 drops both
removals and every later removal of either while they are the only admins: the stolen device
keeps every current and later key, and `reconcile` plans no removal there (ADR 0040 decision 8).
Pairing a third device makes both old removals take effect at once, so the maker's own device
leaves the group too, and both old devices stay members of the workspaces with their keys,
which no device left in the group can reach. Shown by `a_mutual_removal_of_the_only_two_devices_freezes_the_group` in
`curvyo-sync-core/tests/devices_reconcile.rs`.

**Resolution:** for now the maker dissolves the group (every device leaves), stops syncing the
workspaces, pairs again and switches them on (Frage 146 default A). A keyring rule that settles
a mutual removal (for example the earlier removal by causal order wins) is a change to ADR 0010
§5 and its exhaustive tests; it waits for the customer.

Since [ADR 0041](adr/0041-membership-lifecycle.md) decision 4 (`0097`): the held-back removals
are exposed by `Keyring::held_back()`, the maker sees a notice, Make admin and pairing warn
first, and `reconcile` adds group devices only as members in such a room, so no automatic write
releases them. The room stays frozen until a person adds an admin.

## The last device's leave leaves rooms behind (customer feedback on PR #281, 2026-11-09)

"Leave my devices" on the group's last device writes nothing (ADR 0040 decision 8): the group
room and every workspace room where it was the last admin stay on the server. A workspace room
that keeps other participants has no admin from then on: nobody there can add, remove or change
roles. The Leave sentence names those workspaces, but nothing deletes the empty group room.

**Resolution:** a relay message that retires a room its last admin leaves (protocol change), or
a Make admin offer before the leave; both wait for the customer.

## Rooms and keys of documents shared on their own stay behind (`0105`, ADR 0044, 2026-11-09)

Since sharing a single document is removed, a `0092` document room (also one a `0095` take-in
left with its `Moved` record) stays on the relay with its last state, and its epoch keys stay in
the credential store or the browser key file, unused. Nothing reads them; the file opens as a
local document (ADR 0044 decision 3).

**Resolution:** a room deletion message (protocol change, ADR 0031 has none) and a key cleanup
by room id; both wait for a story.

## `heads` in the marker's ended record is written but not read (`0105`, ADR 0044, 2026-11-09)

With the return check retired, `Keyring::admitted_after` goes, and nothing reads
`EndedRecord.heads` any more. The field stays in `share.ended.json` v2 (a format we write,
golden `share_ended_v2.json`), so older builds read it unchanged.

**Resolution:** drop it at the next `share.ended.json` version change, or reuse it if a way back
without an invite returns.

## Sync on after Sync off is a new workspace (`0105` criterion 12, ADR 0044 decision 7, 2026-11-09)

Sync off now ends this device's link and drops the marker's share files on every device, so the
workspace is Local. Sync on again is a normal Share: a new workspace id and room. A copy another
device kept from before (same folder, old id) is therefore not offered "Connect this folder"
(`0096` criteria 13 and 14 match copies by workspace id); the new workspace arrives there as a
second folder, and edits made in the old copy stay in it. "Connect this folder" still works for
a copy with the same id (Rust tests `connect_this_folder_*`).

**Resolution:** if makers miss the merge, match an old copy by the devices list's earlier entry for
the same folder (a devices list change, architect first).

## Not every Share tab text is in `curvyo-ui-core` (`0105` criterion 18, 2026-11-09)

The words test of criterion 18 covers the share text modules of `curvyo-ui-core`. A few labels of
the Share tab are still literals in the frontend ("Server", "Name shown to others", the
passphrase field, "Make workspace", "Cancel", "Choose folder...", "Join", "Copy", "Done").
None says "computer" or "this browser" (checked by hand); they are not covered by the test.

**Resolution:** move them into `sharing_text` the next time the Share tab changes.

## A mutual removal does not freeze a room through one relay (`0097`, 2026-11-05, criterion 27)

The relay closes a removed admin's connection as soon as it stores the removal, before that
admin's concurrent removal of the other is read, so through one relay a mutual removal removes
one admin (ADR 0041 decision 4). A frozen room still arises from crossed demotions, or from a
removal that reaches the relay after the remover's own demotion (a demotion closes no
connection), and from keyrings merged outside one relay; the browser journey
(`frontend/tests/browser/membership.cjs`) can show the notice that way. A linear held-back act
(the only admin removing itself) still occurs.

**Resolution:** none needed while one relay serves a room; revisit if rooms ever federate.

## The Fixture jobs section keeps an empty add toolbar (`0103`, UX review of `0029`, 2026-11-17)

With no fixture selected the add toolbar (`FixtureJobsSection.tsx`) still takes its 28 px row, so a gap stands above "No fixture jobs. Select a fixture to add one." and above the output part's pick. Backlog (U7): hide the row while `addTo` is `null`, keeping its Tab stop rules.

## Laser and document files over 500 lines (`0029`, 2026-11-17)

Already past the module limit of CLAUDE.md §5 before `0029`, each grown a little by it (lines on
`main` before, then after): `curvyo-laser-core/src/machine_profile.rs` (542, 579: `air_assist`,
`output_format`; 963 after bkdk slice 4: the three dialects of record 17), `curvyo-ui-core/src/history_names.rs` (530, 581: the output page labels),
`curvyo-editor-wasm/src/session/operations/look.rs` (501, 534: the Toolpath view branch),
`curvyo-document-core/src/manufacturing.rs` (642, 653: the page registers) and
`curvyo-document-core/src/document.rs` (1,325, 1,344) and `curvyo-document-core/src/history/rows.rs`
(522, 529: the output page labels). `session/pages.rs` was split under 500 by `0029`
(`pages_json.rs`), `session/output/tests.rs` by criterion group (`session/output/tests/`). Splitting the others is a refactoring outside the story.

**Resolution:** a `refactorer` pass per file the next time it is touched: `machine_profile.rs`
into values and record spelling, `history_names.rs` by workbench, `look.rs` into the table and the
overlay, `manufacturing.rs` by register group, `document.rs` by its command groups, `history/rows.rs`
by workbench as `history_names.rs`.

## Sync files over 500 lines (`0096`, `0097`, 2026-11-05)

Grown past the module limit of CLAUDE.md §5 by the membership lifecycle, each by the person
leave, the `left` reconcile or the ended record of the group it already drives:
`frontend/src/hooks/useDevices.ts` (930), `useSyncedWorkspaces.ts` (600),
`frontend/src/lib/backgroundWorkspace.ts` (588), `PropertiesPanel.tsx` (621),
`useWorkspaceSync.ts` (558) and `curvyo-editor-wasm/src/device_group_glue.rs` (686, library
sync of `0116`);
`useCollaboration.ts` shrank to 445 with `0105`. Splitting them is a refactoring outside the
story.

As of `yccg-cloud` PR c1b (2026-12-22): `useDevices.ts` has 1,614 lines (1,612 before that PR; the founding moved to
`useGroupFounding.ts`, the order of the writes to `lib/groupWrites.ts`) and `PropertiesPanel.tsx` 1,232 (1,219 before it: the
wiring of Start in this browser).

**Resolution:** split `useDevices.ts` into pairing, group list and person leave, and
`backgroundWorkspace.ts` into its room and its marker writes, the next time either is touched.

## Any identity ever paired counts as the maker's for good (`0096`, 2026-11-05)

`may_readmit` (ADR 0040 decision 5) re-adds a group device to a switched-on workspace when every
removal of it was written by an identity that ever was in the group, current or removed. That
undoes a stolen device's removals once it is removed from the group, but it also means an
identity paired once, even by mistake or on a device later handed to someone who now administers
a shared workspace, can never remove the maker's devices for good: its removals are undone by the
next reconcile. Only a removal by an identity never in the group stands.

**Resolution:** accepted for slice 1 (tester finding 1, lead's Proposal). A later rule could
count a former device's removals only up to its own removal from the group, in keyring causal
order across the two rooms.

## Passkey backups and pairing slots have no server-wide quota (`0096`, 2026-11-04)

The relay keeps one passkey backup per id in `backups/` (ADR 0040 decision 13). A record is capped
at 4 KiB, but anyone who can reach the relay can store records under fresh ids, as anyone can
create rooms today: the relay has no quotas at all (debt of `0092`). Pairing slots are capped at
4,096 per server (`PAIR_SLOTS_PER_SERVER`), and the cap counts slots the relay still remembers as
used or expired, up to 10 minutes after they were opened: someone who opens slots in a loop can
make pairing answer `busy` for everyone for that long.

**Resolution:** with the server quotas: a count of backups per server, slots per address, and a
rate limit per address, when a hosted or shared instance is offered.

## A passkey backup is tied to one web origin and one server address (`0096`, 2026-11-04)

A passkey belongs to the web app's origin (WebAuthn), and the record lies on the relay the browser
was paired with. A self-hosted web app served from a second domain has other passkeys, and Restore
reads from the server address typed in the Share tab, so the maker must type the same one. A
browser that cannot evaluate PRF keeps custody A and is a lost device after clearing its data.

**Resolution:** accepted for slice 1; a later accounts ADR (the hybrid of ADR 0040) can add more
passkeys as further wraps and remember the server.

## Machine profile records live in the laser extension, not in `curvyo-library-core` (2026-11-03)

ADR 0004 §8 and ADR 0011 §2 reserve `curvyo-library-core` for the record model of the
machine/material database and its `merge(local, remote)`. Spec `0026` writes the first such
records, laser machine profiles, and ADR 0038 keeps their model and codec in `curvyo-laser-core`
because a crate with one laser-only record and no merge would be speculative (`CLAUDE.md` §5).
Merge of two computers' edits of the same profile is not built: the later file wins when the
data directory is synced. The file format (`machines/<uuid>.json`) is already the one the
library crate will read, so the move is code only.

**Update 2026-11-11 (ADR 0055, spec `0028`):** material records (`materials/<uuid>.json`) join the
profiles in `curvyo-laser-core`; the shared envelope (`id`, `kind`, `format_version`, `modified`,
the id and size checks) becomes the module `record_envelope` there. Both records are laser-only
and no merge exists, so a crate is still not justified.

**Update 2026-11-15 (ADR 0062, spec `0116-library-sync`):** the record merge now exists, as
`library_merge` in `curvyo-laser-core`. ADR 0062 decision 10 names `curvyo-sync-core` as its
home, but ADR 0031 decision 1 keeps that crate dependent only on `curvyo-crypto-core`, and the
merge must parse `modified` with the existing record readers of `curvyo-laser-core` (the
dispatch rule: never a second field), so the plan's P1 put it beside those readers. The
Resolution below now moves built code, not a design.

**Resolution:** when a second machine family or the record merge of ADR 0004 §8 arrives, a
`curvyo-library-core` ADR moves `record_envelope` and the merge into that crate, and
`curvyo-laser-core` keeps only the laser fields. The file formats of ADR 0038 and ADR 0055 do
not change by the move.

**Update 2026-11-27 (ADR 0097):** the second, third and fourth family arrive together; the move is
scheduled as ADR 0097 step G3 (groundwork before the three thin MVPs, whose profiles are copied and
edited), with the merge taking read outcomes instead of calling the laser readers.

## One 0020 tester test takes about five minutes in a debug build (2026-11-03)

`acceptance_0020_tester_more::c30_a_step_of_hundreds_of_objects_asks_for_the_busy_state_and_undoes_in_one_press`
takes about 318 s in the debug build the gate runs (seen on the `0092` branch and on `main`), the
longest single test of `cargo nextest run --workspace`. It builds and undoes a step of hundreds of
objects through the unoptimised document stack. It passes; it only stretches the gate's wall time.

**Resolution:** profile the step in a debug build (the likely cost is per-object history work that
the optimised build hides), then either make that path cheaper or shrink the test's object count to
the smallest number that still asks for the busy state.

## Tiling places text instances straight (`0069`, 2026-11-02)

`specs/0069-tiling` criterion 23 (Proposal, accepted by the architect review): a text copy or text
clone instance is placed by its cell's affine and laid out straight; a source text on a path loses
its carrier in the copies and instances. Keeping the path needs the carrier cloned as an extra
member and text-on-path clone support, which ADR 0022 does not have. Resolved by a story that adds
text-on-path clones.

## A dimension cannot be left without a keyboard

`specs/0070-measure-and-dimension` (MEAS-KEEP A, customer 2026-11-01): Shift at the second pick
leaves a dimension; touch and pens without a keyboard can measure but not leave one, except by
selection first and Enter. Mobile gets no code until a story needs it.
## The trace worker has no stage cache

`specs/0089-trace-quality-and-colour` slice E (accepted by the lead 2026-10-30): `adrs.md` §6's
stage cache (S0 to S4) and the worker that keeps running with one queued job are not built. A
settings change still terminates the worker, so every preview recomputes the selection, regions
and outlines from the pixels, and the Mask view computes the selection once more per step.
Resolved by a later slice that builds `Tracer` with the cache and the generation queue together.

## The multicolour Trace bar can cover the canvas at 800 x 600

`specs/0089-trace-quality-and-colour` slice M (2026-10-30): with the panel open, Multicolour, the
Advanced block open and a swatch selected, the Trace bar is 589 px high at 800 x 600 (measured by
`acceptance_0089_m_browser.test.ts`), the worst case `ux-notes.md` §2 flagged. Nothing leaves the
window and closing Advanced or the panel brings it back to 252 to 324 px. Resolved by a scrolling
palette or a palette in the panel, for the architect and the UX engineer to propose.

## A multicolour trace of a photo peaks at about 138 bytes per pixel

`specs/0089-trace-quality-and-colour` slice M (2026-10-31): the counting allocator
(`tests/memory.rs`, `multicolour_peak_of_the_slowest_photo_is_reported`) measures 137.9 B/px
besides the picture for `customer-photo-fox-2` (2000 x 1500 px, 11 colours, 40 779 paths); the
single-colour trace of 0025 criterion 26 stays at 8.6 B/px of its 16 B/px. Not profiled yet;
the likely holders are the edge table and the per-loop chains and contours of tens of thousands
of small colour regions, all held at once for the guard. No limit is set for Multicolour; resolved by fitting and guarding in
bands of loops, or by a lower region count on photos (a coarser default palette).

## Boolean results are polylines, not curves

Boolean operations flatten curves and return polygons
([ADR 0003](adr/0003-geometry-kernel-booleans-offsetting-vcarving.md) §3).
Manufacturing output is unaffected — everything is flattened before it reaches
a machine — but the *editable* result of a union has far more nodes than
Inkscape's and is not cleanly re-editable.

A masked trace (`specs/0094-masked-composite-trace`, 2026-11-04) inherits this:
a traced shape that crosses the stencil edge comes back as a polyline over its
whole outline, flattened at 0.005 mm, not only along the edge; shapes wholly
inside or outside keep their curves. On the reference fixture M1 at Threshold 50 the
Inside result grows from 28 to 168 nodes (the disc and the bar, joined, cut at the edge).
The architect's curve-preserving clip
(`specs/0094-masked-composite-trace/adrs.md` decision 1, option a') replaces
it without a change to the job or the wire.

**Resolution:** a curve-refitting pass after boolean operations, as its own
story using `kurbo`'s curve fitting. Needs a quality bar defined first
(maximum deviation, node-count target).

## The boolean library is a pinned, young dependency with `unsafe` inside

`i_overlay` (MIT OR Apache-2.0, with `i_float`, `i_shape`, `i_key_sort`,
`i_tree`, all MIT) is the kernel's polygon engine, pinned exactly. It contains
`unsafe` (49 sites in `i_overlay` 9.0.0's own source, about 130 across the five
`i_*` crates of this lockfile: `i_overlay`, `i_float`, `i_shape`, `i_key_sort`,
`i_tree`; our own crate keeps `#![forbid(unsafe_code)]`), and `i_float` uses the pure-Rust `libm` in its float
adapter, which the kernel does not use (it calls the integer engine on a grid
of its own). It replaced `clipper2-rust` after the kernel's property tests
found wrong unions in that library (see the dated note in
`specs/0016-boolean-operations/adrs.md`). The safeguards are the golden
fixtures, the fixed-seed property tests and the regression tests in
`curvyo-geometry-core/tests/`, which every update of the pin must rerun.

**Resolution:** none planned. Revisit if a defect shows up in real files.

## The boolean kernel's wasm32 results are compared by a Node test, not in a browser

Criterion 43 of `specs/0016-boolean-operations` asks for the same result in the browser build as on
the desktop. `curvyo-geometry-core/tests/boolean_golden_wasm.rs` embeds the golden fixtures
(`tests/fixtures/boolean/`) and compares every result exactly, as grid integers. `cargo test`
runs it natively on Linux, macOS (aarch64) and Windows; the CI job `boolean-wasm-golden` runs the
same file on `wasm32-unknown-unknown` in Node through `wasm-bindgen-test-runner`. Both compare
against the same files, so a result that differs by one grid step on wasm32 fails the job.

What is not covered: a real browser engine (V8 in Node and the browsers' wasm engines agree on IEEE
arithmetic, and the kernel uses only `+ - * /`, `sqrt` and `round` after the integer snap, so none is
expected to differ), and the other targets of the wasm facade (`curvyo-editor-wasm` has no wasm
test runner; its logic is tested natively).

**Resolution:** none planned. Revisit if a browser-only difference shows up in real use; then add
a Playwright or `wasm-bindgen-test` browser run of the same file.

## The boolean command runs on the UI thread

The kernel call of a boolean operation blocks the browser's UI thread (and the desktop's webview
thread). Criterion 47a of `specs/0016-boolean-operations` asks for a "working..." notice for a call
that runs over 150 ms off the UI thread; there is no such call, and on the UI thread no text could
be painted anyway. What the command does instead: it sets the busy state (wait cursor, `aria-busy`,
presses and keys swallowed), lets the browser paint two frames, then runs the call.

Why accepted: the measured cost is small. Two operands of 1,000 nodes take about 9.5 ms natively
from press to the repainted draw list, 1,000 rectangles about 9 ms, two operands of 10,000 nodes
about 70 to 100 ms natively (up to about twice that in the browser); criteria 44 to 46 bound it,
and progress and cancel are out of scope. A worker needs a second wasm instance and a transfer of
the outlines, which no story needs yet (`CLAUDE.md` §5, YAGNI).

**Trigger:** a CI-measured operation over 150 ms in the browser build, or the PR 4 preview
(`specs/0016-boolean-operations/` P1 to P3) at 2,000 operand nodes taking longer than one frame.
**Resolution:** run the kernel call of `plan_boolean` in a Web Worker with its own wasm instance,
passing the operands' outlines; the write (`Document::replace_with_path`) and the selection stay
on the UI thread, so the session does not change owner. Then the "working..." notice of 47a applies.

## An out-of-range operand cannot be outlined on the canvas

A boolean refusal for an object beyond 10 km of the point 0, 0 names it only in the count of the
notice ("1 of 3 selected objects reaches further"): its red outline is drawn at its own
coordinates, which are off screen by definition. Rare (a file from elsewhere or a far-dragged
handle). **Trigger:** a maker reports not finding the object. **Resolution:** pan or zoom the
view to the offending object when the refusal is shown (a view change, which the session does
not make for any command today).

## A boolean operation is one commit, but one commit is not one Loro change

`Session::apply_boolean` writes one commit per operation with the label `boolean_<op>`
(`curvyo-editor-wasm/tests/boolean_command.rs` pins the label and the count). The Loro oplog is not
one change per commit: a large result (about 1,290 operations and more) is split into several
changes carrying the same message, and consecutive commits with the same label can merge into one
change. The undo slice must therefore find an operation by its commit boundaries and message, and
must not count `len_changes()` to see how many operations were made.

**Resolution (`0020-undo-redo`, ADR 0014 §2):** a step is all commits of one peer whose commit
message carries the same header `<label>;s=<seq>;t=<seconds>`, not a Loro change. A result that Loro
splits into several changes is still one step, one row and one press; two identical operations in a
row have different `s` values and so never merge, whatever Loro does with equal messages. Tests:
`curvyo-document-core/tests/undo_redo_engine.rs`
(`a_large_result_split_into_several_changes_is_one_step`) and
`curvyo-editor-wasm/tests/undo_redo_keys.rs`
(`two_identical_moves_within_a_second_are_two_steps`).

## One-outline assumptions are found by audit, not by the compiler

A path object may hold several outlines since `0016-boolean-operations` (the first in the
`closed` / `anchors` keys, the others in `extra_subpaths`; `PathSnapshot::subpaths()` lists
them all). Adding a field does not make the compiler find a reader that ignores it, so the places
below were found by an audit of every `.anchors` use and each has a test
(`curvyo-document-core/tests/compound_path.rs`, `curvyo-ui-core/tests/compound_path_select.rs`,
`curvyo-render-core/tests/compound_artwork.rs`, `curvyo-editor-wasm/tests/compound_path_session.rs`).
A new reader of `PathSnapshot::anchors` is still a place where a compound path can be forgotten.

| Where | What it does with several outlines |
|---|---|
| `path_codec` + `subpath_codec` | reads, writes and validates `extra_subpaths` |
| `PathSnapshot::rotated`, `scaled`, `sheared`; `ObjectSnapshot::translated` | map every outline |
| `translate_objects`, `duplicate_objects` (ids over all outlines), `rotate_object`, `resize_path` | write every outline; the stroke width once |
| `contains_point_in_outlines`, `hit_test_object`, `object_bounds`, `object_outline_bounds`, `oriented_bounds` | all outlines, winding summed |
| `build_artwork`, `build_live_edit_preview` | one fill path; each outline dashed alone, one stroke layer |
| `objects_in_marquee` (via `oriented_bounds`), `hit_test_objects_along` (lasso), `ClickCycle` (via `distance_to_object`, `fills_point`) | all outlines |
| `Document::resize`, `fit_to_content`, `content_bounds` (via `translate_meta`, `object_outline_bounds`) | all outlines |
| `copy_map` (deep copy of a duplicate) | recurses into the nested outline lists |
| `decorations::build` (node overlay) | reached only through `Session::paths()`, which leaves compound paths out |
| `Session::paths()`, `check_join`, `check_split`, the double-click | a compound path is not node-editable yet (customer question 7, option A) |
| future exporters (SVG, DXF, G-code) and copy / paste | must iterate `PathSnapshot::subpaths()`; none exists yet |

**Not covered yet:** node editing of a compound path (question 7, option B), Break Apart and
Combine. They can address a node as `(NodeId, AnchorId)` without an outline index, because anchor
ids are unique over the whole path. Markers on compound paths wait for `0018-stroke-markers`.

**Document-level node commands see only the first outline.** `move_anchors`, `set_handle`,
`convert_anchor_kind`, `insert_anchor`, `delete_anchors`, `set_segment_line` and `set_segment_curve`
act on the first outline of a compound path, and `delete_anchors` that leaves fewer than two anchors
of the first outline deletes the whole compound object. Unreachable today: `Session::paths()` leaves
compound paths out, and an object never turns compound (`replace_with_path` always creates a new
node). The node-editing slice (customer question 7, option B) moves them to `anchor_positions`.

**Open-file validation of anchors is lenient, for the first outline and the others alike.**
`validate_anchor` checks that an anchor is a map with a valid id; a missing or odd `point`,
`handle_in`, `handle_out` or `kind` degrades to a default on read (slice 1's forward-compatible
stance), so a file with a non-finite point in either kind of outline opens. The extra outlines follow
the rule of the first one; tightening both is one change in `validate_anchor` and a format decision.

**Resolution:** none planned; the audit table above is the checklist for the next reader of paths.

## V-carve depth comes from an approximate medial axis

V-carving uses a constrained-Delaunay approximation of the medial axis rather
than an exact Voronoi diagram of curve segments
([ADR 0003](adr/0003-geometry-kernel-booleans-offsetting-vcarving.md) §5).
Quality depends on flattening density and will differ visibly from
OpenVoronoi on sharp interior corners.

**Resolution:** adaptive flattening near concave corners, judged against
reference cuts. Only worth doing if real cuts show the error; measure before
fixing. If it is not enough, the escalation is an exact segment-site Voronoi via
`boostvoronoi` (Boost.Polygon ported to pure Rust) with `centerline`'s
medial-axis filtering on top — re-checked 2026-10-02, still the only pure-Rust
route to what OpenVoronoi does, and still not free: `centerline` depends on
`rayon` and so does not build for `wasm32-unknown-unknown`, which would make
V-carve a desktop-only capability or force a reimplementation of that filter.
That trade is what makes it an escalation rather than the first choice.

## Dash and marker walk exist twice

The canvas dashes strokes and places markers in `curvyo-render-core` (`dash_walk.rs`,
`marker_place.rs`, on `lyon`'s flattened path at display tolerance); Stroke to path
(`specs/0085-stroke-to-path/`, `adrs.md` decision 4) ports the same semantics onto exact arc
length in `curvyo-geometry-core` (`stroke_dash.rs`, `stroke_markers.rs`), because a
`render-core -> geometry-core` edge (ADR 0011 change) was not worth two small functions.
A change to dashes or markers must be made in both places. The safeguard is the parity test in
`curvyo-editor-wasm` (dash ends and marker positions within 0.05 mm, stroke edges within
0.01 mm).

**Trigger:** a third copy, or a dash or marker change that has to be made twice.
**Resolution:** move the walk into one crate both depend on (an ADR 0011 edge), with the kernel's
exact arc length as the reference.

**Update 2026-12-07 (`specs/0180-dash-corners`):** the edge exists now. A fitted dash (the default)
comes from one function, `curvyo-geometry-core` `dash_fit.rs`, on the canvas and in the job; only
the unfitted walk (the switch OFF) and the markers still exist twice.

## SVG round-trip is lossy

**Export (slice 4, 2026-11-01).** The export writes every kind of the model; a round trip through
Open gives the document back except: sketches (a group of their outlines), the link of a text
clone, the layers guides sat in (they come back in a layer "Guides"), Justify (Left with the same
outlines), a stroke that is off (its width and colour), an open outline's outer handles (they draw
nothing). Open point: the import places a column of upright glyphs by one upright lead while
the engine gives each glyph its own place in its cell, and under a text's own turn a line whose
SVG pen is not at the anchor (centred, right-aligned) leaves the rest of its 6-decimal position
in the exact matrix. So an upright column with a turn, an anchor other than its start or
several lines moves along the column on every trip (by the difference of its glyphs' places in
their cells, tenths of a millimetre), and a turned centred or right-aligned text changes its
matrix in the last digits (below a micron); both are not byte-stable after the first trip
(criterion 152; the generator of `curvyo-editor-wasm/tests/svg_export_property.rs` leaves them
out). Measured
budget (release, this VM): 20,000 paths export in 1.03 s, 16 MB.

The import of `0024` (first slice) reads a documented subset ([`svg-import.md`](svg-import.md)):
paths, the basic shapes (rectangles, ellipses and Inkscape stars stay primitives where exact),
groups, Inkscape layers, transforms, the simple `<style>` rules, colours and opacities, dashes,
caps and joins, even-odd fills (re-wound by depth), `<use>` as a linked clone or a copy, and the
page from the file's sizes and viewBox. Its second slice imports live text as editable text
objects and embedded PNG, JPEG and WebP pictures as image objects. Its third slice keeps
Inkscape's arcs (as ellipse arcs), polygons and exact stars as primitives when they draw the same
line within 0.001 mm, and imports spirals as a path and 3D boxes as a group of paths without
their perspective; rectangles with `rx ≠ ry` and rounded, randomized or twisted stars stay paths.
Everything else (clip paths,
masks, filters, markers, mesh and conic gradients, gradient focal points and `reflect`/`repeat` (counted in the import notice, `0124` criterion 27), linked images, text decorations,
foreign data such as `inkstitch:`) is ignored silently: there is no loss report and no passthrough bag (customer decisions of 2026-10-16,
ADR 0018 §5), except the gradient notice of `0124`. Linear and radial gradients import with every
stop since `0124`.

**Resolution:** driven by real files. Each failing customer file becomes a golden-file fixture
(`curvyo-ui-core/tests/fixtures/svg/`) and either widens the subset or is accepted as a
documented limit; the export slice adds the way back.

## WebKitGTK + NVIDIA proprietary: two GPU-driver problems on the Linux canvas

Both measured 2026-10-03 on Arch Linux/X11, WebKitGTK 2.52.6, Quadro P1000,
NVIDIA proprietary 580.178.04, in a real `wry`/`tao` webview — the spike that
discharged [ADR 0001](adr/0001-ui-framework-and-canvas-rendering.md) §4's owed
measurement (`specs/0002-path-node-editing/adrs.md`). Performance itself passed:
50 000 nodes at a vsync-locked ~60 fps. These are the two things that did not.

1. **WebGL2 renders nothing on some drivers unless WebKitGTK's DMA-BUF renderer is
   disabled.** The app sets no WebKit environment variable and does not relaunch itself
   (customer decision 2026-11-20); whoever has driver problems sets the variable in the shell
   (README, "Linux: WebKitGTK and graphics drivers"). Spike finding: on NVIDIA proprietary
   580.178.04 with WebKitGTK 2.5x, without `WEBKIT_DISABLE_DMABUF_RENDERER=1` the WebGL2
   context reports `WebGL 2.0` and no frame ever appears (grey/blank canvas, "Failed to create
   GBM buffer ... Invalid argument"), for `wgpu` and hand-written WebGL2 alike.

   Measured on Arch/X11, WebKitGTK 2.54.2, wry 0.57, empty-page pan/zoom: with
   `WEBKIT_DISABLE_DMABUF_RENDERER=1` CPU compositing gives ~16 fps (rAF p50 36-63 ms) on a
   4 Mpx canvas; `WEBKIT_DMABUF_RENDERER_FORCE_SHM=1` gave 55-60 fps but leaks file descriptors
   ("Failed to create shared memory: Too many open files", "Failed to allocate shared memory
   buffer of size 1991x1221") in a longer session, so it is not recommended (PR #419 had set it
   on NVIDIA; removed again). **Upstream:** the shared-memory fd leak is a WebKit issue to
   watch; not filed yet. **Resolution:** revisit with a newer WebKitGTK/driver or Tauri 3.

2. **The web process segfaults in `libnvidia-eglcore` on webview teardown**
   whenever that webview held a WebGL2 context. Rendering completes normally
   first; the crash is in the process that is already exiting, so the host
   quits with status 0 and nothing user-visible is lost. It is **not ours**: it
   reproduces identically from a plain WebGL2 page with no `wgpu`, no wasm and
   no Rust in the page, and does not reproduce from a page with no GL context.
   The cost is a coredump per application exit on affected systems, which is
   noise in the user's journal and will pollute any crash reporting we add.

**Resolution:** both are upstream (WebKitGTK/NVIDIA EGL), so neither is ours to
fix. Re-test both on each WebKitGTK and driver bump and delete whichever has
gone away; pin the versions we have tested. If (1) ever regresses in a way the
env var cannot reach, that *is* an ADR 0001 §4 question, because it would mean
no usable WebGL2 on the customer's primary platform — (2) would not be. Neither
has been checked on Wayland, on Mesa/AMD/Intel, or on Windows and macOS; doing
so is part of standing up CI's OS matrix, not a story.

## Per-node resolved styles, no shared styles

Styles are resolved and stored per node, with no cascade and no named styles
([ADR 0002](adr/0002-document-model-units-and-svg-round-trip.md) §5).
"Change every red stroke at once" and reusable style definitions are a real
refactor of the style model, not a feature flag. Under replication there is a
second cost: a bulk restyle is one CRDT operation per affected node, so it adds
log growth proportional to the selection.

**Resolution:** a named-style story, if the customer asks for it. The cascade
stays rejected — it would also put a shared parent register in the path of
every concurrent style edit.

## Rotation is a stored angle, and the per-node affine is still not built

Every object stores a `rotation` angle (`specs/0005-object-transform/adrs.md`):
a primitive's frame is its local geometry, rotated about the frame centre,
and a path's anchors are baked with the angle kept only as its box
orientation. [ADR 0002](adr/0002-document-model-units-and-svg-round-trip.md)
§5's per-node affine transform is still not built. Nothing can be sheared,
and a skewed or non-uniformly scaled rotated primitive is not representable.

**Resolution:** the first story that needs shear or a group transform
(`layers-and-grouping`, or SVG import of a skewed `<rect>`) builds the affine.
It composes on top of `rotation` with no migration. That story's `adrs.md`
decides whether the affine also absorbs `rotation` (a format bump with a
non-empty migration) or stays on group nodes only.

*2026-10-06 (architect, `edit-interaction-polish`):* a polygon or star's real
orientation is the sum of two registers, `StarFrame.angle` (the first vertex in
the shape's own frame, set by the create-drag) and `rotation` (the Select
tool's turn). The shown angle is `ObjectSnapshot::orientation()`, with no
stored change. The oriented selection box turns by `rotation` alone, so a shape
created at 78.7° has an axis-aligned box. The primitives rework can fold
`StarFrame.angle` into `rotation` with a real migration if the box should turn
with the shape. See `specs/0010-edit-interaction-polish/adrs.md`, decision 1.

*2026-10-07 (architect, `polygon-star-box-refit`):* the box limit above is
removed without a migration: the oriented box of a polygon or star turns by
`orientation()` (the same sum), derived in `oriented_bounds`, so the box direction
is the number in the readout. The two registers stay; `StarFrame.angle` plus
`rotation` is still the stored form until the affine story. Two consequences stay
open: in box-local coordinates the first outer vertex of a polygon or star is at
angle 0 (handles never add `StarFrame.angle`). The second one, "Object to path"
dropping the frame angle, is fixed by `multi-object-transform` (2026-10-10):
`Document::convert_to_paths` and the conversion of a stretch both write
`orientation()` as the path's `rotation`, so its readout and box direction do not
change. See `specs/0012-polygon-star-box-refit/adrs.md`.

## Undo cannot reach a collaborator's change

Undo and redo are scoped to the local peer
([ADR 0009](adr/0009-concurrent-editing-semantics.md) §1): Ctrl+Z
reverts my last commit, never my collaborator's, and the stack is session-scoped
so it does not survive reopening the document. This is what every CRDT editor
does and it is the only semantics that cannot lose concurrent work, but it is a
real behavioural difference from a single-user editor, and "undo the last change
to this document" is not a thing we have.

**Resolution:** two stories, neither urgent. A history view over the persisted
operation log, so "what changed and by whom" is answerable after a reopen; and
an explicit "revert this change" action in that view that can target any past
commit, including another peer's — deliberately not bound to Ctrl+Z. Peer-scoped
Ctrl+Z itself is accepted, on ADR 0009's stated default (ADR index, customer
sign-off), so changing it would need a new ADR rather than a story.

## A contested scalar loses one side's value

Merge granularity is per field
([ADR 0009](adr/0009-concurrent-editing-semantics.md) §3). Path
anchors are a movable list and text is a text container, so concurrent work on
different nodes of a path or different characters of a string both survive. But
scalars — a transform component, stroke width, a colour, a job parameter — are
last-writer-wins registers. Two peers dragging the *same* node at the same
moment produce one of the two positions; there is no numeric merge. Nothing is
corrupted and nothing is unrecoverable (the log holds both), but one edit
visibly does not take effect, and "a CRDT does not lose work" is false at this
granularity.

**Resolution:** not a code fix — finer granularity than a field buys nothing
here, and averaging two drags would be worse than picking one. It is a UX
obligation: presence must make it visible that someone else is manipulating the
object you are about to grab (ADR 0009 §2's awareness channel already carries
what that needs). A design-system story owns it.

**Mitigated** by `specs/0092-cooperative-editing` criterion 15 (2026-11-03): hovering or pressing
an object another participant has selected or is dragging shows "Ben is editing this" on it before
the change. The entry stays as documented behaviour: one value still wins.

## A page move concurrent with a resize of the same page (`0092`, 2026-11-03)

Replaces "Resize and fit merge per field across peers", resolved by `specs/0092-cooperative-editing`
criterion 31 (COOP-RESIZE B): a page's origin and size are one frame register
(`page.<id>.frame`, format 34, [ADR 0031](adr/0031-sync-engine-relay-protocol-and-transport.md)
decision 9a), a resize or fit writes the whole frame and moves no object, so two concurrent resizes
converge to one of the two whole frames (the formerly ignored two-resizes test in
`curvyo-document-core/tests/acceptance_0015_pr1_tester.rs` passes). What remains: a page move
concurrent with a resize of the same page keeps one whole frame and the move's shift of the
page's objects, not both intents. It converges and nothing is lost from the log.

**Resolution:** open; a move that writes the frame and shifts its objects as one register would
remove it, at the cost of storing object positions relative to their page.

## The document's edge and the origin tick can differ by one device pixel

The 2 px origin tick of the rulers and the document rectangle's left or top
edge are each within half a device pixel of the true corner, but are rounded by
two code paths (`rulerDraw.ts` in Canvas2D, `build_document_area` and the GPU's
f32 rasterisation), so in about one of six zoom steps near 100 % they differ by
one device pixel in x (`specs/0015-document-size-and-rulers/` UX review, PR 2).
Criterion 2's 0.5 px per mark holds. **Resolution:** find out whether it is the
rounding or the rasteriser before changing either side.

## After a pan or zoom, a window resize can put the document under the tool rail

The 72 px inset of the default view exists only for an untouched view
(`Viewport::with_document_inset`). After the first pan or zoom a window resize
keeps the view centre (`0004` criterion 10), so the document's corner can land
under the tool rail. **Resolution:** a "fit document to window" or "reset view"
command, a later story (zoom presets are out of scope of `0015`).

## The ruler's label offset exists in Rust and TypeScript

`curvyo-ui-core/src/ruler.rs` (`LABEL_OFFSET_PX`, 4 px, private) and
`frontend/src/lib/rulerDraw.ts` (`LABEL_OFFSET`) both hold the distance
between a major tick and the start of its label, because the tester's
`rulerDrawEdges` test pins the TypeScript constant. **Resolution:** return the
label start positions from `RulerView` instead of tick positions and delete
the TypeScript copy together with that test's import.

## A rotated whole ellipse still converts on a group stretch (offered follow-up)

`specs/0021-ellipse-arcs-and-shaping/` criterion 56 keeps an ellipse with an arc an ellipse
under any stretch by the singular value decomposition. Its vetoable Proposal, the same rule
for a rotated whole ellipse (so `0047` criterion 7 would no longer convert it), is not
built: it changes accepted 0047 behaviour and its tests. **Resolution:** offered to the
customer as a follow-up; the function `ellipse_after_linear_map` already does the work.

## Check the arrow keys of the radio groups in the real Tauri window

In the browser harness, the arrow keys move focus in the Unit group (and in
Style's Join and Cap groups) but did not select the item, which Radix's
`RadioGroup` should do. It may be a harness artefact (synthetic keys, the
tooltip wrapper around each item). **Resolution:** check once in the desktop
window; if the selection does not follow focus there, fix `ToggleGroup` for all
its users.

## A collaborator without the font sees substituted text

Fonts are referenced from a user-managed collection, not embedded by default
([ADR 0004](adr/0004-persistence-and-cross-machine-sync.md) §12), so a peer may
not hold a face the document uses. That peer renders a substitute and is blocked
from writing re-measured layout or converting the text to paths
([ADR 0009](adr/0009-concurrent-editing-semantics.md) §5) —
otherwise one peer's missing font silently rewrites the document for the peer
who has it. The restriction is correct and still means a collaborator can see
and edit a document they cannot render faithfully.

**Resolution:** an "embed fonts when sharing" action alongside the existing
export option, plus a visible substituted-font marker. Both are stories; the
write-back restriction must be enforced in `curvyo-document-core`, not only in
the UI, because it is a correctness rule rather than a hint.

The guard exists since before `0092` (checked 2026-11-03): Object to path refuses a text with a
missing face, and measured layout is never stored, so a peer without the font writes nothing back.
The entry stays open for the embed action and the marker.

## Record conflicts are not merged automatically

Documents converge by CRDT, but the machine/material database and library
catalogs do not: they are per-record files moved as files
([ADR 0004](adr/0004-persistence-and-cross-machine-sync.md) §6, §7). Per-record
granularity and an append-only test-result log make conflicts rare, but editing
the same material offline on two machines produces a conflict the user must
resolve.

Palette records (ADR 54aq, `0022`; from the rescope `.gpl` store files of ADR 1v1w) are not merged on the
folder-sync path either: a conflict copy next to a palette (`<uuid>.conflict.json`, `<uuid> (1).gpl` or any other
name that is no `<uuid>.json` / `<uuid>.gpl`) is ignored, not reported, and two windows that edit one palette at
the same moment end with the last write. The device-sync path merges by newest `modified` with a visible
conflict copy (ADR 09q8, slice R6 of `0022`). A palette is written without re-reading the stored record first (ADR 54aq decision 9), so an edit
can overwrite a newer record that a folder sync brought in since the palettes were listed; accepted
risk (with the library sync of `0022` R6 the group's merge decides between devices, a folder sync still has no merge) (the lists are read again whenever a colour block tab is shown). The drag to
reorder entries and the unreadable label of the Palette
tab are not covered by an automated browser test.

Palettes sync as a library kind (`0022` R6, ADR 09q8): a conflict copy sits at the end of the list (created now), not directly after its original as the UX notes ask; a conflict is copied once, by the device whose local text lost. The browser build of the sync is exercised by `curvyo-editor-wasm/tests/palettes_sync_0022.rs` over an in-memory relay only.

Material records (ADR 0055) keep their test history inside the record; each history entry has
its own id, so the merge of two copies of one material is a union of entries by id plus the later
`sets` (2026-11-11).

Machine profile records hold the fixture sets since `0113` (ADR 0060 §5a, 2026-11-16) and every
Fixtures tab edit writes the whole record: two instances (windows, tabs, computers) that edit the
same profile's sets between two reloads lose the earlier write, as material edits do. The record
journal undoes only this instance's steps and says "<profile> changed since, its sets were not
undone." when another wrote in between.

**Resolution:** detect and surface conflict copies in the UI with a
side-by-side resolution view (a story), on top of
`curvyo-library-core`'s `merge()`. Extending the CRDT to records is the
expensive alternative and is not planned.

## Loro is a young dependency in the most expensive position

The document model is a Loro CRDT replica
([ADR 0004](adr/0004-persistence-and-cross-machine-sync.md) §2). Loro was
chosen over the more mature Automerge for its movable-tree support, which a
vector document's reparent and z-order operations need. Its snapshot format and
API are younger, and the format is one we must then support forever. The
reconciliation of ADR 0002 adds a second load-bearing dependency: node identity,
z-order and **undo remapping** are Loro's behaviour, not ours
([ADR 0002](adr/0002-document-model-units-and-svg-round-trip.md) §5 and
[ADR 0009](adr/0009-concurrent-editing-semantics.md) §1), so a
correctness bug in its undo manager is a correctness bug in our editor.

**Resolution:** containment is structural, not optimistic — no Loro type in any
public API (§3), and a Loro format change is treated as a format migration of
ours with golden-file tests (§9). The residual risk is an unplanned migration.
Re-evaluate before `1.0` of the application.

## We operate a server now

The collaboration relay and cloud sync
([ADR 0004](adr/0004-persistence-and-cross-machine-sync.md) §5) bring permanent
operational work that no code change removes: uptime, TLS renewal, backups
*with tested restores* of customer data, storage growth, abuse and rate
limiting, security updates on a network-facing service, and data-controller
duties (privacy policy, deletion on request, breach process).

End-to-end encryption
([ADR 0008](adr/0008-end-to-end-encryption-of-sync-and-collaboration.md))
narrows the duty but does not remove it. Whoever runs an instance is a data
controller for **traffic metadata and account-free session data** — room and
blob ids and sizes, IP addresses, connection and update timing, participant
counts, and therefore who worked with whom and when — and **not** for plaintext
content, which no instance can decrypt. [ADR 0010](adr/0010-document-keyring-admins-and-revocation.md)
adds per-room device public keys, fingerprints and the membership history to
that list, because the keyring log is public data the relay stores and
validates: a persistent pseudonymous identity per device per room, with no
email, password or registration behind it. Backups now hold ciphertext we cannot
read: they protect against our failures, not a user's lost key.

**Resolution:** none — this is a cost, not a defect. It is listed here so it
stays visible when someone estimates the project's ongoing burden. What keeps it
as small as it honestly can be: ADR 0004 §10 holds personal data to a room
token, a display name and a per-room device public key — no account, email or
password anywhere — and ADR 0004 §13 makes self-hosting a real alternative for
anyone who does not accept our instance holding even that.

## Revocation is forward-only: it cannot un-ring a bell

Removing a collaborator rotates the document key and re-wraps it for everyone
who remains ([ADR 0008](adr/0008-end-to-end-encryption-of-sync-and-collaboration.md)
§8, [ADR 0010](adr/0010-document-keyring-admins-and-revocation.md) §8), so the
removed device cannot read anything written afterwards. It can still read
everything it already had: the plaintext `.curvyo` on its own disk, its cached
updates, and every epoch key it legitimately held. There is no mechanism — in
this product or in any encryption scheme — that retracts information somebody has
already decrypted.

This is listed as debt only because it is a gap between what "remove
collaborator" sounds like and what it does. The customer accepted it explicitly
("they get to keep the last state they had").

**Resolution:** none available, and none sought. What is actionable is wording:
the removal confirmation must state in one sentence that the person keeps what
they already have, and no UI string may say "access revoked" without that
qualifier. A UX story owns it.

## No forward secrecy, and rotation does not give it

Participants retain every epoch key they have held, deliberately, because the
relay's stored log and older snapshots are sealed under those epochs and must
stay readable to the people who were there
([ADR 0010](adr/0010-document-keyring-admins-and-revocation.md) §9). So a key
disclosed later still decrypts everything captured under that epoch, and the
relay's log is exactly such a capture. This remains the largest gap against the
"state of the art" the customer asked for.

**Resolution:** MLS (ADR 0008 option C) is the destination if group management
ever becomes a real product area; epochs, per-participant wraps and signed
membership are the same concepts it formalizes, so the move is conceptual rather
than inventive. A follow-up ADR, triggered by a story — not by this entry.

## Losing every admin key freezes a document's membership

An admin is the only role that can add, remove or rotate
([ADR 0010](adr/0010-document-keyring-admins-and-revocation.md) §12), and there
is deliberately no network path to re-grant admin without an admin key —
anything that could do so could also be done by a relay operator. If every admin
of a document loses both keychain and recovery key, the document keeps working
for its existing members but its membership can never change again. If every
*member* also loses their keys, the only copy left is an ordinary plaintext
`.curvyo` on somebody's disk, recovered by copying the file by hand and forking it
into a new document with a new genesis entry (§13).

**Resolution:** not a code fix — it is the designed worst case. The mitigation is
social and belongs in the UI: a second admin is a backup, so the share flow must
push for one at the moment a document is first shared, and the recovery-key
export must be as hard to skip as ADR 0008 §9 requires. A UX story owns both.

## The keyring's fork resolution is where a bug becomes a security bug

Concurrent admin actions fork the keyring log, and the merge is settled by three
rules — deny wins, the admin set never empties, highest epoch wins with a hash
tiebreak ([ADR 0010](adr/0010-document-keyring-admins-and-revocation.md) §5).
A wrong tiebreak re-admits a removed participant or, in the other direction,
strands a document with no admin. This is authorization logic, which is the kind
of code whose failures tests do not stumble over by accident.

**Resolution:** the rules are pure functions over an entry set with no clock and
no I/O, so small membership graphs can be enumerated exhaustively in tests —
that, plus the security review slot shared with `curvyo-crypto-core` below,
before the first collaboration story ships.

## No key recovery for encrypted cloud sync

Note 2026-12-15 (PR b4a): the per-user sync key of ADR 0008 §9 is not built and stays unbuilt. Recovery is the
device group (ADR 0040), the passkey backup (ADR 0040 decision 13) and, since PR b4a, the recovery code (ADR zway
decision 4; `docs/security/cloud-cryptography-and-data.md` P1). A fresh browser opens the documents with one of
those three or by pairing with an online device; a login never unlocks.

What stays true: a person who has lost every device, has no passkey with a backup and has no recovery code (or
never made one) has blobs on the server that nobody, the operator included, can decrypt. The design that stops us
reading the data is the design that stops us helping. The honest sentence is on screen where the person asks
("Restore my devices", "I have none of these").

What is open:

- A device group can have one key holder. Since PR c1b (`specs/yccg-cloud` criterion 133) a browser founds one with "Start in this browser",
  without a desktop: until the person makes the recovery code offered right after it, backs up with a passkey or adds a device, only that
  browser's storage holds the keys of the group and of every workspace made in it. Clearing the site data, a lost profile or
  an eviction by the browser loses them for good. The offer after the founding and the one-time step after the first workspace
  (criterion 44e) are the only reminders, and both can be declined; "Start over with an empty cloud space" (PR b4b) is then the only way
  forward and opens nothing old.
- The desktop app cannot restore from a code (the browser can); a desktop in no group gets its keys by pairing.
- The code's text lives in JavaScript strings that cannot be wiped (security document 5.5), and the clipboard and
  the saved text file can carry it outside Curvyo.

**Resolution:** none available without weakening the guarantee. The recovery code, the passkey backup and pairing
are the ways; their wording must stay in front of the person at the moment of need (the Restore row's tooltip, the
text behind "I have none of these", and the sentence of "Make a recovery code").

## A removed device can delete or replace the current recovery record

The recovery member's devices-list entry carries the record's write entropy (`backup_write`) so that any device of
the group can delete or link the record without the code. A device that was removed from the group and had
synced the list earlier still knows it. It cannot open the record or restore anything (the relay answers
`removed`), but it can delete the record or put another one (a record that does not hold the code's identity is
refused by the restore), after which the code fails with "This code does not work on this server" until a device
makes a new code. Residual of ADR zway decision 4 and of the architect's reconciliation 2026-12-15 R4; the security
document §8 row "A device that was removed from the group and kept the synced devices list".

**Resolution:** a write key that a removed device cannot know: re-derive the record's write key from the epoch key and
rotate the record at each `NewEpoch`, or keep the write entropy out of the list and let only the code hold it (which
would stop a device from removing the record without the code). Neither is built; the cost is a changed record
format (a dqvc feature level) and an ADR.

## An account that holds a record's write key can move its listing

`BackupLink` is proven by the record's write key and the connection's ticket owner, not by who made the record. A
signed-in account that holds a record's write key (a device of the group that linked it, or a removed device that
kept it) can link the record to its own account, which moves the listing: the record then counts against that
account's 64 records and is deleted with that account instead of the first one. It cannot read the record or restore
with it. Wording of the architect's reconciliation R1 and the security document §8 row "An account that holds a
record's write key".

**Resolution:** none planned; the effect is on the listing and on which account's deletion removes the record. A
check against the group's own account (the relay knows the group link) could refuse a move to an account whose group
differs; it needs the record to name its group, which it does not (the server cannot read it).

## A device's data directory holds the recovery record's write key in clear

The devices list is cleartext at rest on every device of the group (`devices/devices.loro` on the desktop,
IndexedDB `curvyo-workspaces` `group` in a browser), and since PR b4a it holds the recovery record's id and write
entropy (`backup_id`, `backup_write`). Whoever reads a device's data directory or a backup of it can delete or replace
the recovery record (the code then fails until "New recovery code") or, with a session of any account, move its
listing. It cannot read the record or restore with it. Architect review of b4a (2026-12-15) R3 b; the security
document 5.2, 5.3 and the §8 row "Reader of a device's data directory".

**Resolution:** keep `backup_write` in the credential store (desktop) and the sealed key store (browser) instead of
the list, and hand it to a new device at pairing; or the write key of the entry "A removed device can delete or replace
the current recovery record". Either changes how devices learn the key; not built.

## The recovery member is a group admin

The recovery identity is an admin of the device group (ADR zway decision 4), so a holder of the code can do everything
an admin device can: remove the person's devices, delete every room in which it is an admin, start a new epoch, make
or remove the code, rewrite the devices list (the security document §8 row "Recovery code or passkey holder"). It
needs only to add a device to the group and, while no device is online, to the workspaces. Architect review of b4a
(2026-12-15) S5; ADR zway note 2026-12-15 (b4a review).

**Resolution:** a keyring role "may AddMember only" (no `RemoveMember`, `DeleteRoom`, `SetRole`, `NewEpoch`), which
the relay's admission and every replica's keyring replay enforce. It is a keyring format change (a dqvc feature level)
and a relay admission change; not built.

## A lost recovery record is not noticed until the code is used

A recovery record that the server lost, that a removed device deleted or replaced, or whose listing moved to an
account that was deleted makes the code fail with "This code does not work on this server", but only when someone
types the code. No device checks that the record still exists, so the person learns it at the worst moment. Architect
review of b4a (2026-12-15) S4.

**Resolution:** any device of the group reads its `backup_id` now and then (`BackupGet`, no ticket) and, on `unknown`
or on a record whose identity is not the code's, shows on the Recovery code row "This code no longer works, make a new
one"; with "Remove device", offer "New recovery code" when the code was made before the removal. Needs a background
read in the group glue and a row state (UX notes 17); not built in b4a.

## Late joiners depend on a client-produced snapshot

A blind relay cannot compact a CRDT log, so snapshots are sealed and uploaded
by clients
([ADR 0008](adr/0008-end-to-end-encryption-of-sync-and-collaboration.md) §6).
A room nobody has opened since creation has no snapshot and a joiner replays
the entire update log; the log only shrinks when some client produces a newer
snapshot and tells the server it may prune, which the server cannot verify.
Join time and server storage therefore depend on client behaviour.

**Resolution:** a snapshot policy story — when a client seals one (on close, on
log-length threshold), measured against a real long-lived room. Document growth
is the related entry below.

## `curvyo-crypto-core` is our code in the path of every byte

The AEAD envelope, the header format and the invite encoding are ours
([ADR 0008](adr/0008-end-to-end-encryption-of-sync-and-collaboration.md) §4),
and so are the key wrap, the signed keyring entry encoding, the validity replay
and the merge rules
([ADR 0010](adr/0010-document-keyring-admins-and-revocation.md) §14). The
primitives are not — XChaCha20-Poly1305, X25519 and ed25519 from RustCrypto —
but the framing, the associated-data binding, the key handling and now the
authorization logic are, and framing mistakes are the usual way this class of
code fails. The crate is also the one `*-core` crate the server depends on
(ADR 0008 §5), so a bug there is a bug on both sides of the wire.

**Resolution:** a focused security review before the first collaboration story
ships, with fixed test vectors in the crate and a negative test per failure
mode: wrong document id, wrong epoch, replayed nonce, truncated tag, a wrap
transplanted to another recipient or epoch, an entry signed by a non-admin, an
entry signed by an admin who had already been demoted in its own ancestry, and
a replayed invite claim. Same review slot as the credential-storage fallback
below and the keyring merge rules above; they share the keychain module.

## Upload capability cannot always be known before trying

Whether a configured credential may push to a provider is checked at connect
time only where the provider exposes token scopes
([ADR 0007](adr/0007-asset-library-connector-and-credential-storage.md),
capability options). Elsewhere the user finds out from a rejected upload, after
committing to the action.

**Resolution:** none in general — it is the providers' API surface, not ours.
Per provider, prefer a scope check; where none exists, the error message is the
mitigation and is a UX concern. For the git sink there is no scope endpoint at
all without a forge API, so push capability is discovered from a rejected push:
case C by construction.

## The git sink depends on `gitoxide`'s youngest half

The remote `AssetSink` pushes over the git wire protocol
([ADR 0007](adr/0007-asset-library-connector-and-credential-storage.md) §14),
chosen so one implementation serves GitHub, GitLab, Gitea, Forgejo and bare
self-hosted remotes. Push is the least mature part of `gitoxide`, and the
fallback — `git2`/libgit2 — is a C dependency with no wasm build and would need
its own ADR. Two smaller costs come with it: the per-connection clone turns the
cache of §8 into a working copy that can be left conflicted by a rejected push
and that the user may also open in their own git tooling, and §10's no-force-push
rule means some conflicts end in "resolve this yourself" rather than in the
application.

**Resolution:** measure before the story, not after — push a real file to a real
Gitea remote and a real GitHub remote over HTTPS with a token, from Linux,
Windows and macOS. That result decides `gitoxide` or an ADR for `git2`. Golden
tests run against a local bare repository, which needs no network and covers
everything except the wire itself.

## Document files grow with edit history

A CRDT document carries operation metadata and tombstones, so a long-lived
`.curvyo` grows beyond its content and costs more memory when open
([ADR 0004](adr/0004-persistence-and-cross-machine-sync.md) consequences). Undo
adds to this rather than shrinking it: an undo is a new forward commit, not a
rewind ([ADR 0009](adr/0009-concurrent-editing-semantics.md) §1), so
a long edit-and-undo session grows the log twice over.

**Resolution:** a compaction story using Loro shallow snapshots, with a
measured threshold. Measure on a real long-edited document first.

## Credential storage has a hand-rolled fallback

Third-party asset-library credentials go in the OS keychain, but where no
Secret Service exists (common on Linux, the primary platform) the fallback is
our own Argon2id + XChaCha20-Poly1305 file
([ADR 0007](adr/0007-asset-library-connector-and-credential-storage.md) §1).
That is our own crypto-using code holding somebody else's paid-service secrets.

ADR 0008 §7 and §9 put the epoch keys, the per-user sync key and ADR 0010's
device identity keys in the same store, so the fallback now also decides whether
a user's documents are readable at all and whether they can still act as an
admin — a bug there is data loss and loss of document control, not only a
credential leak.

**Resolution:** a focused security review of that module before it ships, plus
the redaction rules of §4 checked in review rather than assumed. Drop the
fallback entirely if a portable alternative appears.

## No local index for large libraries

Per-record files mean a large asset or font collection is thousands of small
files, listed and searched by walking the directory
([ADR 0004](adr/0004-persistence-and-cross-machine-sync.md) consequences).

**Resolution:** a rebuildable local index (SQLite in `curvyo-storage-io`,
never authoritative), once a collection is big enough to measure the problem.

## Canvas performance on Linux/WebKitGTK: measured once, renderer not cached

The shell is Tauri, so on Linux — the customer's primary platform — the canvas
runs on WebKitGTK, the weakest of the three engines for sustained WebGL2 work
([ADR 0001](adr/0001-ui-framework-and-canvas-rendering.md), canvas section).
WebGPU is not reliably available there, so WebGL2 is the baseline. Headless
rendering for golden-image tests is also assumed rather than proven.

**Status 2026-10-03: measured, PASS** (`specs/0002-path-node-editing/adrs.md`).
50 000 nodes held about 60 fps under pan/zoom on WebKitGTK. ADR 0001 stands.

**What remains:** the spike drew from a persistent instance buffer. The
shipped renderer rebuilds, re-tessellates and re-uploads the whole draw list
on every frame. Slice 4 makes pan and zoom interactive, so a large document
may stutter where the spike did not.

**Resolution:** cache the draw list by (document version, view scale), so
that a pan only rewrites the view uniform. A draw list depends on scale and
never on origin (slice 4 rule). Do this when a real document is measured to
stutter, not before.

**Measured 2026-10-06 (`unified-object-editing` PR 1, release build, host CPU,
`Session::draw_list()` only, 100 paths of 50 nodes plus 100 rectangles, all
selected):** 102 ms per frame at rest before the change, almost all of it
reading every object out of the document, which the frame did about six times.
`draw_list` now reads once per frame (18 ms at rest) and a Select drag keeps
the snapshot it started with, so the 200-object move frame, blue overlay
included, costs 8.5 ms (`curvyo-editor-wasm/tests/unified_object_editing.rs`,
the `#[ignore]` benchmark). That meets 50 fps but not the architect's 8 ms
budget by 0.5 ms, and a frame at rest with no drag still costs 18 ms. The
cache above needs a cheap document version, a read-only accessor on
`Document` that PR 1 did not add; with it the 12 ms read disappears from every
frame, not only from drag frames. The `Session.drag_objects` snapshot assumes
the document does not change under a Select drag: no remote merge and no undo
may run during one. Revisit it when sync or undo reaches the session.

**Measured 2026-10-07 (`stroke-and-fill-styling` PR 1, release build, same
machine, same document):** every object now reads about 13 more keys (the style
schema, `curvyo-document-core/src/style_codec.rs`). The `unified_object_editing`
benchmark gives 16.5 to 21.6 ms per frame at rest (main: 16.6 to 17.4 ms on
this machine) and 13.8 to 15.6 ms for the 200-object move frame (main: 12.1 to
14.1 ms). A new `#[ignore]` benchmark, `curvyo-editor-wasm/tests/style_read_cost.rs`,
gives 14 ms per frame at rest for the 200 default-styled objects and 16 ms with
every style key set on every object (dash, join, cap). That
is below the 25 ms line the architect set (readiness check, section 5), so the
draw-list cache stays deferred for now; PR 2 adds fills and dashes, which are
tessellated every frame, and measures again.

**Measured 2026-12-06 (customer project `patches.curvyo`, 26 500 nodes; `docs/guides/editor-performance.md`).**
Moving and scaling cost 100 to 280 ms at the release and 0.5 s per undo, not in the drag frames
(12 to 24 ms, the same as a frame at rest): Loro's value cache of 2 048 containers made every
whole-document read after a commit decode the snapshot again. Fixed with the cache limit, the
per-frame path copies of non-Node tools and a per-version memo of the pages; the commit is 22 to 80
ms now. Still open here: the draw-list cache for a drag (the frame deep-copies and re-tessellates the
read), an incremental read after a commit, undo of a very large step.

**Update 2026-12-06 (pointer latency, same guide, "Pointer latency").** The cache for a drag is
built, per object instead of per document version: `curvyo_render_core::ArtworkCache` keeps the
layers of every plain object of the last frame, and a frame copies them for an object that did not
change (a drag, the Node tool, a hover, a selection, a pan that brings objects in). A drag frame of
`patches.curvyo` went from 15 to 30 ms to 1.6 to 9.6 ms, a Node tool frame from 17 to 26 ms to 3 to
3.6 ms. Still open: the moved object itself is tessellated in every frame (shifting its kept
vertices for a pure move is not bit-identical to a fresh tessellation), objects with dashes,
markers or gradients and frames with clip groups are tessellated as before, the frame still
deep-copies the read once when a live edit swaps objects, and the vertex buffer is built and
uploaded whole in every frame (`gpu_vertex_upload.rs`; the `cache-vertices` perf variant shows the
saving for a pan).

**Update 2026-12-06 (pointer latency, round 2, same guide).** The snapping targets of a drag are gathered
at its first probe and their index is built once (a press went from 25 to 35 ms to 1 to 26 ms on
`patches.curvyo`); the box of a path solves only the segments that can widen it; the live readout
no longer renders the editor on every move. Still open: a
drag frame still copies the kept layers twice and the read once or twice
(4 to 5 ms for the 6 376-node outline); the press with everything selected is 26 ms of document
reads and copies; the vertex buffer is built and uploaded whole in every frame (static and dynamic
buffers need the draw ranges rebuilt in `wasm32`-only code, to be measured with the
`cache-vertices` variant on WebKitGTK first).

**Update 2026-12-06 (pointer latency, round 3, same guide).** Resolved: the moved object is no longer
tessellated in a move frame (Frage 540 A, kept vertices shifted by the offset, preview within 1e-4 mm
of the result); the frame of a move of the biggest outline went from 5.5 / 9.4 ms to 3.7 / 4.1 ms,
everything from 3.2 / 3.6 to 1.8 / 2.1. Scale, rotate, copy and objects with dashes, markers,
gradients or clip groups tessellate as before.

**Update 2026-10-10 (`0031-segment-drag-bending` and `0034-pen-path-extension`).** The "cheap document
version" the cache needs now exists: `Document::version()` (an opaque marker that changes exactly
when something is committed or merged). The Pen's index of path ends uses it (`Session::with_end_index`
rebuilds only when the version changes: 45 ms for 5000 open paths, 0.1 ms warm,
`curvyo-editor-wasm/tests/pen_target_budget.rs`). The draw-list cache itself is still not built. A
Node-tool drag now keeps the snapshot it started with, like a Select drag (`Session::objects`): a bend
frame on a path of 5000 nodes costs about 7.6 ms after the first frame
(`curvyo-editor-wasm/tests/segment_bend_budget.rs`). The same assumption holds: no remote merge and no
undo may run during a Node-tool drag.

**Update 2026-10-10 (`0035-combine-and-break-apart`).** Combine and Break apart read every selected
object once and write one commit, so they do not need the cache: with 1000 circles in a rectangle,
2000 disjoint squares, 500 nested squares or a compound path of 5000 squares a command takes 11 to
373 ms in a release build (budget 2 s, `curvyo-editor-wasm/tests/combine_interactivity.rs`), and the
touch and nesting kernel 16 ms for 1001 outlines. The Boolean busy state (two painted frames before
the call) is shared by both cards of the rail.

**Update 2026-10-11 (`0048-split-compound-path`, `0036-cut-at-crossings`).** Split, Break apart and
Cut read every selected object once and write one commit, so they do not need the cache either. In a
release build (budget 2 s): Split of the four generated inputs 15 ms (refused, input a), 137, 153
and 272 ms; Break apart 98, 115, 136 and 267 ms; Cut of a grid of 50 horizontal and 50 vertical
lines (5,100 pieces) 237 ms through the session, of which the curve kernel is 0.5 ms; Cut of 400
overlapping circles (5,928 pieces) 350 ms. The document write dominates, as for Combine.
Known limits of Cut:
- Curves that coincide along a stretch (doubled lines, identical circles) are cut at both ends of
  it, and also at the nodes of the other contour inside it, because shared stretches are found per
  pair of segments (the line (0,0)-(20,0) under the polyline (0,0)-(10,0)-(20,0) is cut at (10,0)).
  Chaining stretches across neighbouring pairs in `curve_settle.rs` would fix it.
- Curves that only come near each other are one cut, also when the contact runs over a node:
  tangent circles from outside up to a radius of about 15 mm, whatever their rotation, and circles
  touching from inside. The cut is the middle of the contact, which can lie up to 0.02 mm from the
  geometric touch point (the curves stay within 0.001 mm of each other along up to half a
  millimetre there). Bézier circles of a larger radius that touch from outside cross twice by
  their own rounding (0.027 % of the radius) with a lens thicker than 0.01 mm and are cut at both
  crossings, 1 mm or more apart for a radius of 60 mm.
- A curve with a hairpin whose two sides come within 0.002 mm of each other is cut several times
  near its tip.
- A self-crossing whose one pass lies within 0.01 mm of a split point of the loop search is taken
  for the join and dropped.
- Split, Combine, the Boolean operations and Cut refuse coordinates that are not finite or beyond
  the kernel's range before any flattening; Break apart needs no arithmetic and only skips its hole
  flag for such a path. The flattening itself is bounded (at most 262,144 chords per segment), so
  an unchecked caller cannot allocate without limit.
- The 10,000-piece limit is checked after the whole kernel run: 2,000 x 2,000 lines produce four
  million meetings before the refusal. A cap inside `cut_parameters` would return early.
- UX follow-ups from the review of 2026-10-12: Split's one-piece refusal speaks of holes also for a
  compound path of overlapping outlines without a hole (only files from other programs hold one;
  the refusal would need a hole flag); the member boxes of neighbouring pieces that share an edge
  draw it as a solid line (two dash patterns on one line), which Cut makes common; the red
  refusal outline is drawn under the blue selection dashes where the two coincide.
- The curve module has no Bézier clipping, so two very long curves that nearly coincide cost more
  than the budgets cover.

**Update 2026-10-10 (`0044-editing-quick-wins`, milestone 1): the first half of the cache is built.**
`Session::objects()` now returns one shared read of every object, kept per `Document::version()`
(`session/object_cache.rs`); a Select or Node-tool drag still keeps its first read. Every write
and every merge changes the version, so the cache needs no other invalidation (`New` and `Open`
build a new `Session`). Frame at rest, `Session::draw_list()`, release build, host CPU, half
rectangles and half closed paths of eight nodes (`curvyo-editor-wasm/tests/draw_list_cache_budget.rs`,
`#[ignore]`):

| Objects | Nothing selected, before | after | All selected, before | after |
|---:|---:|---:|---:|---:|
| 200 | 2.8 ms | 1.5 ms | 5.0 ms | 3.9 ms |
| 5,000 | 183 ms | 69 ms | 299 ms | 202 ms |
| 10,000 | 529 ms | 155 ms | 790 ms | 477 ms |

What is left of a frame at rest with 5,000 objects: about 66 ms tessellating the artwork
(`build_artwork`, the second half of the cache: key it on version, scale and pixel ratio), and with
all objects selected about 130 ms for one dashed box per selected object (`select_decoration_input_in`
and `build_select_draw_list`). Ctrl+A with 5,000 objects is therefore drawn in about 205 ms
before `0019`'s group box replaces the per-object boxes, which is above the 100 ms of `0044`
criterion 5. **Measured again on top of the group box (#80, merged): Ctrl+A with 5,000 objects is
drawn in 11.8 ms (key 0.14 ms plus first frame), a frame at rest with all selected costs 11.8 ms,
so the artwork cache is not needed for criterion 5 and stays deferred.**


**Measured 2026-10-10 (`multi-object-transform`, release build, same machine,
`curvyo-editor-wasm/tests/multi_object_transform_budgets.rs`):** a straight
segment (both handles zero) was sent to `lyon` as a cubic with its control
points on its ends. `lyon` flattens such a degenerate curve into more pieces, and
into a different number at another position, so the blue outline of a scaled or
turned selection cost 1.4 times that of a moved one (the architect's
criterion 48 allows 1.1) and a frame at 200 objects took 6.4 ms. Drawing a
handle-less segment with `line_to` (`curvyo-render-core/src/stroke.rs`) cuts the
triangles of the 200-object frame from 88,000 to 36,000, the frame to 4.3 ms,
and makes scale, rotate and move equal. This also lowers the frame at rest; the
draw-list cache above is still the larger item. Re-measured with the older
benchmark (`unified_object_editing.rs`, release, same machine): the 200-object
move frame is 7.1 ms (was 13.8 to 15.6 ms), so the architect's 8 ms budget of
`unified-object-editing` criterion 15 is met now; a frame at rest is 15.0 ms.

## `curvyo-ui-core/src/transform_entry.rs` is past the size limit

548 non-test lines (`CLAUDE.md` section 5: about 500). `multi-object-transform`
did not grow it: its entries are in `group_entry.rs`. Split the number parser and
`EntryField` from the entry state when the next story touches it.

## The single-object writers accept NaN and infinity

`Document::set_rect_bounds`, `move_anchors`, `translate_objects`, `rotate_object`
and the `resize_*` commands do not check that the numbers they are given are
finite: a NaN or an infinity is stored as `null` in the saved file. The gesture
layer (`ui-core`'s `is_sane`) refuses such results, so no caller produces them
today. `Document::transform_objects` (`multi-object-transform`) does check, and
refuses the whole call with `ObjectEditError::NonFiniteGeometry` before it writes.
Give the older writers the same check when one of them gets a second caller that
does not go through the gesture layer (ADR 0004, "never write a value that reopens
as damaged").

## Notes on the multi-object transform (merged with the path tools)

- The cursor over a selected object's outline in a multi-selection stays
  `default`: the single-object `move` cursor over a selection is not shown for
  several (`select_cursor.rs`). Not a regression, a gap in criterion 46.

## A path result for a primitive is a conversion: a risk for undo-redo (0020)

`Document::transform_objects` takes a path result for a node that is a primitive now as
the conversion of a stretch (`specs/0019-multi-object-transform/adrs.md`, decision 8). It
cannot tell an intended conversion from a stale path snapshot. Today nothing turns a path
back into a primitive, so it is safe. Once undo restores a primitive while a gesture is in
flight, a stale path result would silently convert it again. `undo-redo` must cancel the
gestures in flight, or the conversion must carry an explicit intent.

## One peer's delete refuses a whole multi-object commit

`Document::transform_objects` resolves every object before it writes and refuses
the whole call if one is gone (`ObjectEditError::NoSuchObject`), so a selection
transformed while a peer deletes one of its objects is not transformed at all,
and the maker's drag is lost. A Select drag holds the snapshot it started with
and no merge runs during a drag today (the `Session.drag_objects` note above), so
this cannot happen yet. When sync reaches the session, skip missing objects
instead of refusing (`specs/0019-multi-object-transform/adrs.md`, decision 5).

## The canvas does not react to a `devicePixelRatio` change with no resize event

The fix below sizes the backing store once, at attach and on every
`ResizeObserver` callback — both read `window.devicePixelRatio` fresh each
time. What neither one catches: the ratio itself changing with the canvas's
CSS size unchanged, e.g. dragging the window from a 1x monitor to a 2x one.
`ResizeObserver` does not fire for that (the element's own box did not
change), so the backing store stays sized for the old ratio until the next
real resize — soft again, same symptom as before the fix, just narrower.
Not observed today: the sandbox this was verified in reports
`devicePixelRatio` 1 throughout, so this is a code-reading gap, not a
reproduced one.

**Resolution:** a `window.matchMedia('(resolution: ' + dpr + 'dppx)')`
listener (re-subscribed each time it fires, since the query string itself
encodes the old ratio) or, where supported, reading
`ResizeObserverEntry.devicePixelContentBoxSize` directly instead of
recomputing `css_size * devicePixelRatio` by hand. Low priority until a
multi-monitor mixed-DPI report comes in.

## MSAA × HiDPI memory and fill-rate cost is untested at scale

The fix below adds a multisampled offscreen color target sized to the
canvas's physical (DPR-scaled) backing buffer, recreated on every resize,
at the highest sample count the adapter's own surface format reports
supporting (`curvyo-editor-wasm::gpu::choose_sample_count`, preferring 8x
and falling back to WebGL2's guaranteed 4x floor). On a HiDPI display the
backing buffer is already up to 4x the pixel count of the equivalent 1x
canvas (`devicePixelRatio` 2 → 2x width × 2x height); 8x MSAA on top of
that is a further 8x the color-attachment memory and fill-rate cost at the
GPU level, on exactly the weakest of the three engines this product targets
([ADR 0001](adr/0001-ui-framework-and-canvas-rendering.md), canvas
section). The canvas-perf spike's 50 000-node measurement
(`specs/0002-path-node-editing/adrs.md`) predates both this slice's MSAA and
its `devicePixelRatio` fix, so it says nothing about this combination —
untested on real WebKitGTK hardware at any DPR above 1 or at 8x specifically
(which `WebKitGTK`'s own GL stack may or may not expose — unverified; the
capability query means the code degrades gracefully either way, but the
*cost* of whichever count it picks is what is unmeasured), and today's
pan/zoom is not yet interactive enough for a live stress test to mean much
either way.

**Resolution:** re-run the 50 000-node canvas-perf spike on WebKitGTK at
`devicePixelRatio` 2 once `canvas-navigation-and-selection` (slice 4) makes
pan/zoom interactive — the same spike shape, two more input dimensions
(DPR, MSAA, and now whichever sample count `choose_sample_count` actually
picks on that hardware). If it fails, the fallback lever is
`curvyo-editor-wasm::gpu::PREFERRED_SAMPLE_COUNTS`: drop the 8 from the
list (falls back to the 4x floor, still anti-aliased, a fraction of the
cost) or make the choice DPR-conditional (e.g. no MSAA once the backing
buffer is already oversampled past some ratio) before reaching for anything
more invasive.

**2026-10-08 (`stroke-and-fill-styling` PR 2):** the render pass now has a
`Depth32Float` attachment with the same sample count as the color target (a
render pass refuses a mismatch), and the sample count is chosen among those
supported by both formats. That roughly doubles the memory of the multisampled
target again (4 bytes per sample for depth against 4 for color). Not measured on
the customer's WebKitGTK machine; the lever is unchanged
(`PREFERRED_SAMPLE_COUNTS`). It buys single coverage per paint layer: a
translucent stroke with a join or a self-crossing is painted once per pixel
instead of blending twice at every node.

## MSAA has a sharpness ceiling Inkscape's Cairo backend does not

The customer compared this slice's lines directly against Inkscape's and
found them "noticeably" less crisp even after the 4x-then-8x MSAA fixes
above (`gpu::choose_sample_count`). This is expected, not a bug still to
find: MSAA resolves edge anti-aliasing at a fixed number of sample
positions per pixel, however high (8x is this fix's own ceiling, and the
highest `wgpu`'s `TextureFormatFeatureFlags` enumerates at all — see the
WebGPU note below); Inkscape's Cairo backend rasterizes with analytic/
coverage-based anti-aliasing, computed on a much finer subpixel grid —
not literally unlimited, but far more coverage levels than 8x MSAA
samples, which is what reads as smoother at the same logical line width.
Raising the sample count (8x, the max this fix reaches) narrows the gap
but cannot close it.

**Resolution, two options, left to a future spike to measure and choose
between, not decided here:**
- **Supersampling** — render the whole frame at a higher resolution (e.g.
  2x the backing buffer in each dimension) and downsample to the display
  size, approximating analytic coverage far more closely than a fixed
  MSAA sample grid, at the cost of the same multiplied fill-rate/memory
  concern the entry above already flags, now squared with MSAA stacked on
  top.
- **Shader-side analytic edge AA** — a distance-based fringe computed in
  the fragment shader (the technique NanoVG uses), which needs no extra
  resolution or multisampled target at all and runs on plain WebGL2, at
  the cost of reworking the stroke tessellation to carry the extra
  per-vertex data (or a signed-distance field) the shader needs.

Either is a separate story: both change the render pipeline's geometry or
output-texture handling, not a one-constant tweak, and should be scoped
and measured against each other before picking one, rather than folded
into a bug-fix PR.

**WebGPU note:** this product's `wgpu` instance is GL-backed only
(`Backends::GL`, `gpu.rs`) — `choose_sample_count`'s 8x finding is
specific to that backend/adapter. The WebGPU spec itself only guarantees
`sampleCount` 1 or 4 are supported everywhere; 8x (and any count above 4)
is adapter-optional and gated behind the
`TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` feature. If `Backends::BROWSER_WEBGPU`
is ever added as a target alongside or instead of GL, `choose_sample_count`
needs re-checking against that spec floor — either cap the preference list
at 4x for that backend, or explicitly request
`TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` in `request_device` and keep
querying as today.

## The quality gate covers only half the product

`CLAUDE.md` §7 describes a Rust-only gate, but ADR 0001 adds a TypeScript
frontend and an npm dependency tree. `cargo deny` cannot see npm licenses.

As of `project-file-foundation` the frontend exists and carries `oxlint` and a
`tsc -b` build step, both runnable by hand and neither wired into any gate.
There is no formatter check, no test runner, and no npm license or audit check
at all — so the frontend's dependency tree is the one part of the product that
no allow-list has ever been applied to.

**Resolution, partly done (`chore/ci-gate`):** `.github/workflows/ci.yml` now
runs `tsc --noEmit`, `oxlint` (via `npm run lint`), and an npm license check
and `npm audit` with an allow-list mirroring ADR 0006 §2 (plus the
npm-ecosystem-specific permissive licenses the real tree has —
see the workflow's own comment). What that workflow still does *not* cover,
because nothing is configured for it yet: Prettier (no config file exists),
`vitest` and Playwright (no test runner is wired up — the frontend has no
tests to run). Each needs its own setup story before it can be a gate step.
The lead still needs to amend `CLAUDE.md` §7/§8 to describe the new gate
commands once accepted; that line in this entry is deliberately left for the
lead to action, not for a chore PR to do on its own.

## Accessibility is partly ours to build

The engine supplies the DOM accessibility tree, keyboard behaviour, text input
and IME, and `ui-ux-pro-max`'s `react`/`shadcn`/`html-tailwind` data applies
directly — a large improvement over the rejected Rust-GUI options. What is
still ours: the canvas itself is one opaque element to a screen reader, and
selection, node editing and tool state have no accessible representation
([ADR 0001](adr/0001-ui-framework-and-canvas-rendering.md) §4).

**Resolution:** `docs/design-system.md` states the canvas accessibility
strategy (DOM overlays for handles and text, keyboard-only node editing)
before the first canvas story, and UI review checks it.

## Sketch solver transitively uses unmaintained paste

[ADR 0025](adr/0025-sketch-core-and-solver.md) pins ACS 0.1.19 after native/WASM
geometry, hard-constraint and pointer-performance validation for story 0066.
Its dependency chain is `acs-solver 0.1.19 -> nalgebra 0.33.3 -> simba 0.9.1 ->
paste 1.0.15`. [RustSec RUSTSEC-2024-0436](https://rustsec.org/advisories/RUSTSEC-2024-0436.html)
classifies paste as informationally unmaintained and lists no patched version.
The pinned nalgebra requires Simba 0.9, which unconditionally requires paste 1.0;
newer Simba 0.10 cannot replace it within those version constraints. Disabling
features does not remove this dependency.

**Resolution:** acknowledge only this advisory ID in `deny.toml`, consistent with
the existing informational-transitive policy below. Licence, source, wildcard
and other advisory checks remain active. Revisit on ACS/nalgebra upgrades and
remove the exception when their compatible dependency tree replaces paste.
Changing the numerical backend requires repeating the independent constraints,
native/WASM parity and performance evidence; a local fork is not introduced for
this maintenance advisory. Any future vulnerability advisory is checked normally.

## Four transitive dependencies are unmaintained, with no safe upgrade

`cargo deny`'s first real run (`project-file-foundation`, the first slice to
pull in `loro` and `tauri`) surfaces four RustSec "unmaintained" advisories,
none with a fix we control: `im` (RUSTSEC-2026-0248), `sized-chunks`
(RUSTSEC-2026-0251) and `bitmaps` (RUSTSEC-2026-0247), all pulled in by
`loro-internal`'s persistent-map use; and `proc-macro-error`
(RUSTSEC-2024-0370), pulled in by `glib-macros` via Tauri's Linux WebKitGTK
stack (`gtk`/`glib`). None are security vulnerabilities — "unmaintained"
only — and none have an upstream successor `loro` or `gtk-rs` has adopted
yet.

**Resolution:** acknowledged explicitly in `deny.toml`'s `[advisories]`
`ignore` list, each with the RUSTSEC id and this rationale, rather than
silently passing or silently failing CI. Re-check at each `loro`/`tauri`
upgrade: `im` has a maintained fork (`imbl`) loro could adopt, and
`glib`/`gtk-rs` could move off `proc-macro-error` independently of us. Revisit
when either upstream does, or when a real vulnerability (not just
"unmaintained") lands in one of these four.

## `curvyo-document-core` needs a JavaScript host on `wasm32`

The crate builds clean for `wasm32-unknown-unknown`, and that build does not
mean what it looks like it means. `loro` → `loro-internal` pulls
`getrandom 0.2` with its `js` feature enabled, which brings `js-sys` and
`wasm-bindgen` into the crate's wasm dependency tree; declaring `loro` with
`default-features = false` does not prevent it. In the browser this is free —
ADR 0001's target *is* a JS host. In a wasm host without JavaScript it is fatal
at instantiation, and ADR 0005's `wasmtime` plugin guests are such a host,
reaching this crate through `curvyo-plugin → curvyo-document-core`
([ADR 0011](adr/0011-workspace-and-crate-layout.md) consequences, "Every plugin
guest currently carries Loro").

ADR 0011 §6's ban list (`rayon`, `tokio`, …) is the wrong instrument here,
because the build succeeds: nothing fails until something tries to run the
module outside a browser.

**Resolution:** two parts, neither urgent until the plugin-host story.
`curvyo-model-core` ([ADR 0011](adr/0011-workspace-and-crate-layout.md) §8,
option D) is the structural fix and now has a second, sharper trigger than
guest binary size — a plugin guest that needs units and paths but not the CRDT
would carry neither Loro nor a JS requirement, and the extraction is a `lib.rs`
re-export plus a short ADR. `.github/workflows/ci.yml` (`chore/ci-gate`) does
**not** yet assert anything about `getrandom`/`js-sys`/`wasm-bindgen`
presence — its ban-list job only checks the ADR 0011 §6 names (`rayon`,
`tokio`, `reqwest`, `keyring`, `gix`/`gitoxide`, `mio`, `socket2`), which this
entry's own text above says is "the wrong instrument" for this case anyway.
A `getrandom`/`js-sys`/`wasm-bindgen` presence check, with its own recorded
allow-list, is still to be written — part of the plugin-host story, not
before it.

## Windows and macOS tests run nightly only (customer decision 2026-10-09)

The host gate (fmt, clippy, nextest) runs on Windows and macOS only in the
nightly run of `.github/workflows/ci.yml` (`schedule`, or `workflow_dispatch`
by hand), never on pull requests or pushes to main. Both platforms are not in
focus yet, so a break there is found the next morning, not at merge time, and
may sit red until someone fixes it. Every PR runs the ubuntu host gate, all
wasm32 jobs, frontend, deny, doc and the boolean budgets.

GitHub branch protection must not list `rust-host-gate (windows-latest)` or
`rust-host-gate (macos-latest)` as required checks: they never report on a PR,
so a required check would block every merge.

**Resolution:** move them back to the PR matrix the day Windows or macOS
matter for a release (change the `os` expression of `rust-host-gate` in
`ci.yml`), after fixing whatever the nightly run has collected by then.

## The build needs a local workaround on at least one machine

`.cargo/config.toml` carries `RUST_MIN_STACK = "134217728"` because `rustc`
overflows its default thread stack on this slice's dependency trees (`loro`,
Tauri's Linux `webkit2gtk` stack). It is committed deliberately: it is a
property of the dependencies, not of one machine, and a developer who hits the
segfault should not have to rediscover the cause.

Build parallelism is the part that does not belong in shared configuration.
Pinning `jobs` repo-wide slows every machine and every CI runner to work around
one sandbox, so it is set per-machine via `CARGO_BUILD_JOBS` instead.

**Resolution:** drop `RUST_MIN_STACK` at the next toolchain upgrade that no
longer needs it — check by removing the line and building `curvyo-app`. If a
future toolchain still needs it, it stops being a workaround and becomes a
documented build requirement in the README.

## `shadcn` pulls a vulnerable `braces` through its own codegen tooling

`npm audit`'s first real run (`chore/ci-gate`, standing up the CI workflow)
surfaces one high-severity advisory,
[GHSA-vfj7-8cjw-p6xm](https://github.com/advisories/GHSA-vfj7-8cjw-p6xm)
(stack-exhaustion denial of service in `braces`), reached through
`shadcn` → `@shadcn/registry` → `fast-glob`/`ts-morph` → `micromatch` →
`braces`. `shadcn` the *package* is not fully inert at runtime —
`frontend/src/index.css` does `@import "shadcn/tailwind.css"`, so its CSS
entry point is part of the shipped bundle — but the *vulnerable* chain
(`@shadcn/registry`'s `fast-glob`/`ts-morph`/`micromatch` glob-scanning,
used only by the `npx shadcn add ...` component-scaffolding CLI) is never
reached by importing a static stylesheet, so the real exposure is still low.
Separately, `frontend/package.json` lists `shadcn` under `dependencies`
rather than `devDependencies`, which is almost certainly a misclassification
and is why `npm audit --omit=dev` does not exclude it either. The only fix
npm offers (`npm audit fix --force`) downgrades to `shadcn@1.0.0`, a breaking
change not evaluated here.

2026-11-17: `npm audit fix` updated `@hono/node-server` and `fast-uri` in the
lockfile. [GHSA-fc5q-39xc-vjpf](https://github.com/advisories/GHSA-fc5q-39xc-vjpf)
(`picomatch` ReDoS) sits in the same scaffolding chain; its only fix is a
breaking `vite` downgrade, so it is allowlisted next to the `braces` one.
Re-check when `shadcn` or `picomatch` update.

**Resolution:** acknowledged explicitly in `.github/workflows/ci.yml`'s
`audit-ci --allowlist` for this one advisory ID, with this rationale,
mirroring `deny.toml`'s `[advisories]` `ignore` pattern — not silently
passing or silently failing CI. A real fix is two separate, smaller
decisions, neither done here because this is a CI-only change: move
`shadcn` to `devDependencies` (a one-line `package.json` edit, if nothing at
runtime actually needs it — worth checking first), and separately decide
whether to take the breaking `shadcn@1.0.0` upgrade or wait for a non-major
fix. Revisit when either lands, or when `npm audit` surfaces a *different*
advisory against this allowlist entry (which would mean the allowlisted ID
no longer matches what's actually there).

## `Session` is one module past the size limit

`curvyo-editor-wasm/src/session/mod.rs` has about 730 lines of non-test
code on `main` and about 800 after `object-transform`, against the ~500-line
limit in `CLAUDE.md` §5. Each slice adds its tool's binding, readout and
decoration input there. Per-tool files already exist (`session/select.rs`,
`session/shapes.rs`), so the split is mechanical: move the live readout and
the decoration-input assembly into their own submodules. Not done in a
feature PR because it touches every tool's binding at once.

The same PR splits `curvyo-ui-core/src/transform_handle_layout.rs` (about
550 lines of non-test code after `object-transform`). It holds two
responsibilities: transform-handle layout and hit test, and the resize/
rotate drag arithmetic (`ResizedBox`, `resize_local_box` and its helpers,
`resize_anchor_local_position`, the stroke/radius and polygon/star factors,
`rotate_pivot`, `rotate_delta_angle`, `scaled_and_floored`). Move the
arithmetic into a sibling module used by `transform_drag.rs`; a pure move,
no behaviour change.

**Resolution:** a `chore/` PR after `object-transform` merges and before
the next slice that adds a tool. Revisit if a slice needs `mod.rs` above
900 lines first. *2026-10-06 (architect):* `mod.rs` is at about 840 lines of
non-test code on `main`. The split is now task 1 of whichever of
`object-transform-refinements`, `0007-stroke-and-fill-styling` and
`advanced-selection` starts first, as a pure-move commit. The module list
is in `specs/0008-object-transform-refinements/adrs.md` ("split the oversized
modules first").

**Done (2026-10-06, `object-transform-refinements` task 1, a pure-move
commit):** `session/mod.rs` is under 500 non-test lines (Node and Pen glue,
the live select preview, `draw_list` and the open-error text moved to
`session/node.rs`, `pen.rs`, `select.rs`, `draw.rs`, `open_error.rs`), and
`transform_handle_layout.rs` keeps layout and hit test while the arithmetic
is in `transform_math.rs`. Left open, after the refinements: `select_tool.rs` (about 530
non-test lines), `transform_drag.rs` (about 505), `transform_math.rs` (about
527) and `curvyo-editor-wasm/src/wasm_api.rs` (about 770, 154 of them added
here by the entry, hint and modifier surface) are over or at the ~500-line
limit. The typed entry and double-click dispatch already moved to
`select_tool/entry.rs` and `transform_commit.rs`; `advanced-selection`, which
reworks the press dispatch, is the slice that brings `select_tool.rs` under
500, and splits `wasm_api.rs` by tool alongside its new calls.

*2026-10-06 (architect, `unified-object-editing`):* that feature's PR 1
task 1 is a second pure-move prelude for the files left over after the
refinements: the Select preview accessors out of `select_tool.rs` into
`select_tool/preview.rs`, `resize_primitive` and `pin_*` out of
`transform_drag.rs` into `transform_primitive.rs`, the skew arithmetic out of
`transform_math.rs` into `skew_math.rs`. Its new code goes into new modules
(`param_handles.rs`, `param_edit.rs`, `param_entry.rs`, `select_bar.rs`) and
its new wasm calls into `wasm_select_bar.rs`, so none of the over-limit files
grows. PR 2 removes about 80 lines from `wasm_api.rs` and most of
`session/shapes.rs`. See `specs/0009-unified-object-editing/adrs.md`, "size limits".

*2026-10-06 (implementer, `unified-object-editing` PR 1, "Left open" after the
story):* `select_tool.rs` is 375 non-test lines (the handle queries moved to
`select_tool/handles.rs`), `transform_drag.rs` about 380, `transform_math.rs`
about 435, `session/mod.rs` 510 (it gained the `drag_objects` field) and
`curvyo-editor-wasm/src/wasm_api.rs` 779 (the Select bar's calls are in
`wasm_select_bar.rs`; PR 2 removes about 80 lines here).

*2026-10-06 (implementer, `unified-object-editing` PR 2):* the shape tools are
creation-only. `session/shapes.rs` is 170 non-test lines, `session/mod.rs` 499,
`curvyo-editor-wasm/src/wasm_api.rs` 760 (about 20 lines less than the
expected 80: the Select bar's calls were already in `wasm_select_bar.rs`, and the
two new surfaces `double_click -> bool` and the polygon/star setters stayed),
`select_tool.rs` 379, `transform_drag.rs` 379. Only `wasm_api.rs` is still over
the ~500-line limit; splitting it by tool stays with `advanced-selection`.

*2026-10-07 (architect, `0007-stroke-and-fill-styling` readiness check):* two
more files are over the limit and are not in the list above:
`curvyo-editor-wasm/src/gpu.rs` (695 non-test lines, wasm32-only so untestable
natively) and `frontend/src/hooks/useEditorSession.ts` (1409 lines). `0007`
does not grow either: its pipeline and depth code goes into `gpu_pipeline.rs`
and `gpu_paint.rs` after a pure-move first task, and its panel state into a new
`useStylePanel.ts`. `session/mod.rs` is at 499, so `0007` PR 3 starts with a
pure move of the tolerance helpers to `session/tolerances.rs`.

**Done (2026-10-08, `advanced-selection` task 1, a pure-move commit):**
`curvyo-editor-wasm/src/wasm_api.rs` is 290 lines. The calls moved into one
`impl WasmSession` block per tool or concern: `wasm_navigation.rs`,
`wasm_node_tool.rs`, `wasm_select_tool.rs` (with `TransformEntryView`),
`wasm_shape_tools.rs` and `wasm_render.rs`, next to the existing
`wasm_select_bar.rs`, `wasm_keys.rs`, `wasm_move.rs`, `wasm_move_entry.rs` and
`wasm_properties_panel.rs`. `select_tool.rs` is 412 non-test lines
(the marquee, lasso and cycle are in `select_tool/gesture.rs` and
`select_tool/cycle.rs`). Left open: the test module of `select_tool.rs` is
about 2,000 lines; the ADR suggested moving it to `tests/`.
`curvyo-editor-wasm/src/session/select_view.rs` is at 497 non-test lines: the
next addition there needs a split first (decorations, cursor and hint, readout).

## Two `hostile_*` tests take minutes in a debug build

*2026-10-08 (`advanced-selection` review).* `acceptance_unified_editing::
hostile_degenerate_and_extreme_geometry_draws_and_hit_tests_without_panicking`
and `acceptance_shape_center_tester::hostile_pointer_values_through_session_never_panic_and_keep_the_file_openable`
are slow on `main` too (measured on a clean checkout of `744dfad`, 4 test
threads: 191 s for the pair, the first about 190 s and the second about 100 s).
On the `advanced-selection` branch the pair takes 275 s: the degenerate-geometry
test presses at random points, moves past the dead zone and releases at the
press point, which is now a zero-area touch marquee that selects the huge
rectangles under that point, so later draws include their boxes and handles. No
production path got slower. Neither test was changed. Proposal for a `chore/`
PR: cut the value grids to a representative subset, or move the full sweep to a
release-mode job.

## Notes for the next parts of `stroke-and-fill-styling` (from the PR 1 review, 2026-10-08)

- **Stroke width has no upper bound** (only "finite and above zero" is checked,
  in the style codec and the resize commands). PR 2's dash and render code must
  guard against overflow: a huge width times a dash ratio, a huge tessellation
  size, a width that makes the dash count or the vertex count explode.
- **`commit_resize` and `commit_gesture` still do `let _ = document.resize_*`.**
  A resize the document refuses (now also for an invalid width) silently drops
  the geometry resize. Unreachable today, because the sizes and the stroke
  factor are validated before the call, but PR 2 should handle the `Result`.
**2026-10-08 (`stroke-and-fill-styling` PR 2):** `gpu.rs` was 695 lines; its
shader, vertex shape, screen transform, pipeline and MSAA target moved to
`gpu_pipeline.rs` (a pure move, `gpu.rs` is now about 470 lines with the depth
attachment), so the depth state goes there. The editor
lines' white casing makes the white-triangle counts of older tests depend on
box size; those tests count fans only (`white_count` in
`acceptance_unified_editing.rs`).

**2026-10-08 (`stroke-and-fill-styling` PR 2 review):**

- **A straight corner-anchor segment is tessellated by its length.** A path
  segment between two corner anchors is a cubic with zero handles, and `lyon`
  flattens it into a number of line segments that grows with its length at the
  display tolerance: a segment of 1e9 mm yields about 0.8 million triangles,
  1e15 mm about 58 million, and 75 to 190 s of CPU. File validation bounds
  numbers to finite values only. A stroke of a huge coordinate range, or a
  zoom far out over one, is a way to hang a frame. Resolution: emit a straight
  segment as one line (`line_to`) when both handles are zero, and clip the
  tessellated outline to the visible rectangle before tessellating.
- **Hover now runs the whole press check on every pointer move.**
  `Session::select_hover` calls `classify_press` (handles, centre handle, the
  selected box, then `hit_test_object`). Both object tests now reject by an
  allocation-free bound first (a path's control box, a primitive's frame
  circle), which took 1000 filled objects from over 100 ms per hover in a
  debug build on the Windows runner to about 27 ms locally; the rest is
  `Session::objects()` reading every object out of the document on each move
  (the draw-list cache item above), and a surviving object still builds its
  outline twice. Fine at today's object counts. When
  `advanced-selection` adds the cycle list, compute each object's outline once
  per call, and reject by a cached bounding box first.

**2026-10-08 (`stroke-and-fill-styling` PR 3):**

- **`session/mod.rs`** is under the limit again after the tolerance helpers
  moved to `session/tolerances.rs` (a pure move). The panel's glue is
  `session/style.rs` and `session/style_view.rs`; `useEditorSession.ts` gained
  one counter and one accessor (`syncRevision`, `getSession`) and the wider
  `isFormControl` list, nothing else.
- **There is no frontend test runner.** The panel's rules are in Rust and
  tested there (`curvyo-ui-core/tests/style_panel.rs`,
  `curvyo-editor-wasm/tests/style_panel_session.rs`); what stays in the DOM
  (field text and caret, focus return, the picker's HSV state, the collapse tab)
  was checked by hand in the Browser pane. A `vitest` setup would let the
  picker's hue-keeping and the typed-field rules be pinned; it is a new
  dependency and a new CI step, so it is left to a story that needs it.
- **`ToolRail` and `ToolbarSwitch` keep their own inline `Tooltip`.** The
  design system says they become the one `ui/tooltip.tsx` wrapper; PR 3 adds the
  wrapper for the panel and does not touch the two older users.
- **Opening or closing the panel announces its width change to the viewport**
  (`Viewport::keep_origin_for_width_change`), because the existing resize keeps
  the view's centre (`canvas-navigation-and-selection` criterion 10) and would
  move the document by half the panel width. A resize that does not match the
  announcement is an ordinary window resize.
- **Who writes the UI text.** Rust builds the Style panel's subject line
  ("3 rectangles"); a refused typed value comes back as a code (`hex`,
  `percent`, `width`, `dash`, `count`) and the host owns the message. The rule from here on:
  Rust sends codes and counts, the host owns all other strings, so a later
  localisation touches one layer. The subject line stays as the one exception
  until a localisation story moves it.

**2026-10-08 (`stroke-and-fill-styling` PR 4):**

- **`DrawList` and `Vertex` live in `glyphs.rs`**, a module about decoration
  glyph geometry. Moving them to a `draw_list.rs` is the cleaner end state.
- **`curvyo-ui-core/src/session/transform_entry.rs` is 548 lines**, over the
  500-line rule, and is not split by `multi-object-transform` (found in the
  2026-10-08 architect review). Split typed-entry parsing from the entry state
  when the next story touches it.
- **A frame at rest costs 14 to 18 ms at 200 objects** (measured 2026-10-08):
  almost all of it is reading every object and rebuilding the draw list, so the
  cost grows linearly and reaches roughly 0.7 to 0.9 s at 10,000 objects. A
  draw-list cache keyed on the document revision would remove it; it is a
  separate `chore/` and a precondition for any interactive 10 fps target above
  a few thousand objects. `multi-object-transform` gates only the group box
  (under 20 ms at 10,000 objects) and reports the rest.

## The rail's width is written in three places, and `node_tool.rs` is past the size limit

*2026-10-10 (`path-tools`, architect review).* The width of the two rail columns exists as
`--rail-right: 116px` (`frontend/src/index.css`), as the tooltip offsets 66 and 10
(`frontend/src/components/railCard.ts`) and as `DOCUMENT_INSET_PX` 128
(`curvyo-ui-core/src/viewport.rs`). `frontend/tests/railWidth.test.ts` pins the three against each
other, so a third column (`0023`, `0036` to `0038`) fails a test instead of drifting. A single
source would have to cross the Rust and TypeScript boundary (a build step or a value passed from the
session); not worth it for one number.

`curvyo-ui-core/src/node_tool.rs` has about 825 non-test lines (781 before `0031-segment-drag-bending`,
which added the bend drag, 44 lines). It already held the node drag, the handle drag, the marquee
and the segment selection. The Pen's commit planning moved out of `pen_tool.rs` into
`pen_tool/commit.rs` in the same slice (`pen_tool.rs` is now about 390 non-test lines). Splitting the
Node tool's drag kinds into submodules is mechanical and belongs to the next slice that touches
`node_tool.rs`.

*2026-10-10 (`path-tools`, UX review).* Two places where the specs are ahead of the code or the code
reads differently from the notes: (1) `0035` criterion 15 and its UX notes describe a group selection
box with handles around the pieces after Break apart; `0019-multi-object-transform` is not built, so
a multi-selection shows only the dashed member boxes (note for the PO: reword the sentence or ship
`0019` first). (2) The Properties panel's subject line says "2 paths" for a compound path plus an open
path (a compound path counts as a path); the notes expect "2 objects" for a mix. Cosmetic; the rule
lives in `ui-core/src/panel_content.rs`. Also accepted as specified: Path notices cover the first row
of the Select bar (click-through, 3 s or 8 s).


**2026-10-09 (`0017-style-panel-rework`):**

- **`legacy_fill.rs` reads past a feature that no longer exists.** A version-7
  file written by the `0007` PR 4 build can hold `fill_kind` and `fill_stops`.
  The document reads such a fill as off and drops both keys on the next fill
  write (`specs/0017-style-panel-rework/adrs.md`, decision 1). The module, the
  validation of `fill_kind` and `tests/fixtures/legacy_gradient_v7.curvyo` go
  when no such file can still exist (for example once a file conversion step has
  run over every customer project). Since `0124` the gradient fill is back as a new design
  (`fill_paint` `gradient`, `fill_gradient`, `fill_gradient_stops`), so these are no longer
  the only place the word "gradient" appears in the code; they remain the only reader of the
  old keys.

**2026-10-09 (`0018-stroke-markers`):**

- **Marker placement lives in `render-core` at display tolerance.** Spaced
  markers are measured with `lyon` at `min(display tolerance, 0.01 mm)` and drawn
  every frame with the rest of the artwork (no cache). If SVG export of Spaced
  markers (SVG has no equivalent) or a manufacturing use (open question 5 of the
  spec) needs the same positions, the placement function moves to a core crate
  both can reach.
- **Markers are not part of the selection box, hit tests or bounds** (criterion
  18): a marker may stick out of the box. A marker that matters for a cut job is
  a `manufacturing-roles` decision.
- **At most 500 markers per slot of one outline and 50,000 per frame are drawn**;
  past the frame budget further markers are skipped, never the stroke.
- **A compound path applies its markers to each outline** (each outline is closed
  in practice, so only Middle shows); the spec does not say more.

## Open points of `0044-editing-quick-wins` (select all and keyboard nudge)

*2026-10-10 (architect review of #87).*

- **A held nudge writes about 30 commits per second.** Until `0020` joins them into one step,
  each key-repeat event is one `translate_objects` commit (ADR 0014 §2 is Proposed). With 1,000
  objects selected one event costs 34 ms in a release build (`draw_list_cache_budget.rs`), more than
  the 33 ms between two repeat events, so repeats can queue and the objects keep moving after the
  key is released. The oplog also grows by one commit per event (see "Document files grow with
  edit history"). **Resolution:** `0020` calls `Document::continue_step()` at the marked place in
  `curvyo-ui-core/src/nudge.rs` (`nudge()`); if a selection of thousands still lags, coalesce the
  repeat events of one frame in the frontend.
- **The "Too far from the document. Nothing was changed." text uses the key hint chip.** The
  canvas notice slot of `0020` (UX notes) does not exist yet. **Resolution:** move the text there
  when `0020` builds the slot (`frontend/src/hooks/useEditorSession.ts`, `KEY_HINT_TEXT`).
- **The object cache holds one full snapshot of every object for the life of a session**
  (`session/object_cache.rs`, an `Arc<[ObjectSnapshot]>` that is replaced, not freed, when the
  document changes). For 10,000 objects that is the size of the document twice while a frame
  works on the previous read. Fine at today's sizes; the second half of the draw-list cache (the
  tessellated artwork) should replace the snapshots with a cheaper index.
- **The reads after Ctrl+A with 5,000 objects were quadratic (fixed in `fix/panel-reads`).**
  `select_bar_state` took 114 ms, `style_panel_view` 127 ms, `path_availability` 12 ms and
  `boolean_availability` 6 ms, because each selected id was looked up with a scan of all objects
  (and `operands_in_order` scanned the selection once per object). `objects_with_ids`
  (`curvyo-ui-core/src/object_selection.rs`) now resolves the ids in one pass; the four reads
  together cost 5 to 9 ms, the slowest 4.4 ms
  (`each_panel_read_stays_within_a_frame_with_five_thousand_selected_objects`). What remains is the
  first read after any document change, which rebuilds the object cache: about 35 µs per object,
  so roughly 180 ms with 5,000 objects after a write (the "first frame" of the table above).
  **Resolution:** the second half of the draw-list cache, or an incremental object cache that
  re-reads only the objects a commit touched.
- **The nudge readout can cover a handle of a single small object** (UX review of #87): the chip,
  16 px right of and below the centre, covers the bottom-right corner-radius knob of a 21 mm
  rectangle for up to 800 ms. Cosmetic. **Resolution:** do not draw the parameter handles while a
  nudge readout shows, or move the chip off the knob.
- **The canvas has no visible focus ring** (`outline-none`), although Ctrl+A and the arrows depend
  on canvas focus: after a click on a panel control they do nothing until the canvas is clicked or
  tabbed to, with no cue. Existing behaviour, made more visible by `0044`. **Resolution:** a
  separate story for a canvas focus indicator.


## The user formats file depends on the built-in list (0045)

`document-formats.toml` is validated against the built-in formats (`0045` criteria 4c and 5:
ids and sizes are unique across built-in and user entries). A later release that adds a
built-in format with the id or the size of a maker's format, or removes a built-in group id that
the file appends to, turns a valid user file into the broken-file state, and every edit is locked.
Nothing triggers this today; `0045` Question 2 B (shipping a Laser or Embroidery group)
would. **Resolution (before the first built-in addition):** built-in group ids are never removed;
decide with the product owner how the loader resolves a user and built-in collision (for example the
user's duplicate is hidden with a notice and the built-in wins); add a test against a "future"
built-in list.

## 0043 and 0045 review leftovers (2026-10-10)

- **Segmented groups do not select on the arrow keys** (the `ToggleGroup`s and the preset strips): the
  arrows move focus and Space presses, while `0030` and `0015` say "arrows move and press". Same on
  `main`; one decision for all groups (UX review N9).
- **`describe_error` builds UI sentences in `curvyo-document-core`** (`format_library_file.rs`); `0045`
  `adrs.md` decision 7 puts messages in `ui-core`. It moves next to `import_refusal` together with
  "Could not save your formats: ..." (now composed in `useFormats.ts`). Not done in the slice because
  the tester's tests import it from `document-core`; move it with those imports.
- **Tab strip tooltips open to the left** over the other tab; `side="bottom"` would be kinder (UX N10).
- **The list jumps by a strip height under the pointer** when a star or a Show switch changes the quick
  selection with the panel at the top (UX N11); consider scroll anchoring.
- **List semantics:** the formats list is a `group` with buttons; `role="list"` and `listitem` rows would
  let a screen reader announce the count (UX N13).
- **`session/mod.rs` is over 500 lines** (537 non-test lines before the slice; 571 after `0020`; `session/keys.rs` has 506); split the glue calls out
  when the next slice touches it. *2026-10-19 (`0072`):* `session/mod.rs` is at 1391 lines in
  total after `0072` (it gained the Pen entry field and its press routing).
  *2026-10-31 (`0066` revision 2):* `session/mod.rs` (1643 lines in total, +1) and
  `session/keys.rs` (1141, +3) grew again for the Alt mode cycle and the Ctrl lock state.
- **The Select bar overlaps the properties panel below about 600 px window width** (UX review of `0040`, found at 420 px; below the 800 x 600 minimum, so not fixed there).

## The click on a reference mark is decided in TypeScript (0047)

The press order (a mark before the handles), the 3 px / 8 px slop and Escape between the press and
the release of a click on a reference mark of the typed move live in `useEditorSession.ts`, not in
`curvyo-ui-core` ([ADR 0001](adr/0001-ui-framework-and-canvas-rendering.md) §1, and decision 3 of
`specs/0010-edit-interaction-polish/adrs.md` put such rules in `ui-core`). The typed texts live in the
DOM chip, so the frontend has to run the release anyway. Criterion 40 of
`specs/0047-transform-polish/` ("3 px: nothing happens") therefore has no automated test; the geometry
(`hit_mark`, `Session::move_mark_at`) is tested in Rust.

**Resolution:** `Session::pointer_down` consumes a press on a mark and `pointer_up` executes it, with
`DragOrigin` for the slop; the frontend then passes only the texts and the Copy flag at the release.
Do it with the next slice that touches the move chip.

## Open points of `0047-transform-polish` (tester review, 2026-10-11)

- **A very large commit is stored as several Loro changes.** Loro splits a commit of this size
  into more than one change: a conversion of a 1024-point star gives 15 changes instead of 3, and
  the same holds for any very large path. The commit is still logically atomic (one call, the same
  message and timestamp), and a reader or peer sees the whole result after the import; the change
  count only matters for history and for `0020`'s step counting.
- **The double-click interval is a fixed 500 ms** (criterion 21 of `0047`), not the platform's
  setting, which a webview does not expose. Revisit if a platform's own interval is needed.
- **Escape between the press and the release of a click on a reference mark is not handled in the
  slider-style hook or in the frontend.** The Rust session ignores it and writes nothing, so the
  outcome is right; it just is not a tested step (see the entry on the mark click above).

## UX review leftovers of `0047-transform-polish` (2026-10-11)

- **The hue thumb can read 1 degree off after Escape in a colour drag** (90 before, 89 after): the
  committed colour is restored exactly, but the picker re-derives its hue from the 8-bit RGB. Not
  caused by this slice (the picker sync of `0017`, `pickerSync`); the fix is to keep the picker's HSV
  across an Escape that restores the same colour.
- **The Move chip grows upward on a mode switch when it is flipped above the box** (its bottom edge
  stays put), over the box and its top marks. Same side in both modes, as specified; the covered marks
  are reachable through the Reference control. Recorded in the design-system row so nobody reports it.
- **Not verified by the UX review (browser pane only, no device):** touch and pen (8 px slop, 22 px mark
  targets), Ctrl copy at a mark click, Escape between the press and release of a mark click, a click on
  a mixed Ratio or colour slider, the 10,000-object frame with the box drawn, a dark theme, and screen
  reader output. The customer tries these in the app; the sliders' tooltips were seen.



## The history cache stays in memory for the whole session

`Document::warm_history` (`0020-undo-redo`) reads the log once after Open and builds Loro's checkout
cache so that the first undo is as fast as later ones. The cache is not freed until the document is
closed: +48 MB and about 260 ms at 154,000 operations in the Loro spike
(`docs/spikes/loro-history-primitives.md`); the measured figure for this build is in ADR 0014 §13.
The step index and the container chains of the log add to it. Freeing it when the History tab is
closed (`free_history_cache`) is possible but would put the cold cost back on the next undo.

## Undo and redo do not restore the Node tool's segment selection

`0020-undo-redo` restores the selected objects and the Node tool's selected nodes by anchor id
(`UndoStack`, `SelectionSnapshot`). A selected segment (two adjacent anchors) is not restored: after
Ctrl+Z the segment is deselected. Minor; the snapshot would need the segment's end anchors.

## `compound_path_interactivity` has little headroom

The release test `curvyo-editor-wasm/tests/compound_path_interactivity.rs` budgets 100 ms for the
commit of a move of a big compound path. Measured back to back on 2026-10-11 on the same machine:
`origin/main` 79 to 98 ms, `story/groups` 74 to 86 ms. The headroom of 2 to 21 % is old, not from
`0023`, and the test can fail on a busy machine (one run beside other jobs took 256 ms). If it
flakes in CI, find what the move commit of a 5,000-anchor object spends before raising the budget.

## The refusal outline of a group is drawn on its leaves

When Union, Combine or Break apart refuse a selected group, the red outline (`0016` criterion 15,
`0023` criterion 28) is drawn around every leaf of the group, not around the group's box. It reads
fine (the group box stays under it), but the spec says "the offending group is outlined in red".
`RefusalMarks` holds object ids; a group box mark needs a second kind of mark and a draw path in
`curvyo-render-core/src/refusal_outline.rs`.


## Object history: the timeline of a group is a follow-up, and some limits are accepted

`specs/0041-object-history` was built without two criteria that need groups. **Criterion 27 (the
duplicate of a group)** is done with `0023-groups`: `Document::duplicate_objects` writes `clone_of`
on the new group and on every copied member, and `tests/groups_object_history.rs` checks that all of
them inherit rows. **Criterion 18 (the timeline of a group)** is still open: the History tab's
Object scope needs exactly one selected object, and a selected group is several leaves, so a group
has no Object scope (the Document list shows) and Ctrl+U says "Select one object." The timeline of a
group is meant to be the steps that touched the group node or any object below it, and an object
undo of a group restricts the step to the group's subtree. A member entered inside its group has its
own timeline and Ctrl+U works on it; Group and Ungroup are Replace steps there, so Ctrl+U takes
them back whole. **Resolution:** a follow-up slice: `ObjectIndex::steps_of` for a subtree,
`Touched::only` for a subtree, and the selection of a group as one object for the scope.

Accepted limits of the slice, each visible in the code:

- **Anchors are not restored into path copies (follow-up).** Object undo of a step the copy
  inherited from its original writes a register only where the copy still holds the original's
  value after the step (criterion 7); a rectangle's, ellipse's or star's frame is merged number by
  number, so the copy gets the size back and keeps its place. A copy is displaced and a path's
  anchors are nested lists with ids of their own, so a move of the original, and every geometry
  step of a path, write nothing and are passed over (at most 256 per press). For a path copy only
  style steps are taken back. **Resolution:** write anchors into the copy by position with fresh
  anchor ids passed in by the session, which completes criterion 25 for paths.
- **A press that finds nothing to write leaves no row.** When every candidate of a copy was passed
  over the press reports "Nothing to undo for this object: its earlier steps only moved or reshaped
  the original." and writes nothing.
- **Ctrl+U on a copy never takes back the Duplicate itself, nor the original's drawing.** Both
  would remove the copy; Ctrl+Z takes the Duplicate back. This departs from the Create-only example
  of criterion 6 for copies.
- **Left open by the UX review of 0041** (non-blocking): the notice for Ctrl+Z of an object undo reads
  "Undid: Undo Draw rectangle" (a double negative; two tester tests pin the text); the Document
  scope's Undo tooltip omits "You, 12:03" (needs the target's author and time from the session).
- **The shown ids are rebuilt on the first read after a new step.** The abbreviation of a step id
  depends on all other ids (ADR 0014 §3); the rebuild is a few milliseconds at 20,000 steps and
  happens only when rows are read, not on the commit path.

## The Select bar draws over the strip below about 640 px (browser build) (`0051`, 2026-10-11)

The desktop window has a minimum width of 800 px, where the bars' overlay row is 324 px and ends
at the strip. The browser build has no minimum: below about 640 px of window width the viewport is
narrower than the bars and the Select bar is drawn over the strip and the body. **Resolution:** a
minimum width for the editor in the browser build, or a wrap rule for the overlay row. Not needed
for the desktop app.

## `node_tool.rs` is over the module size guide (`0053`, 2026-10-14)

`curvyo-ui-core/src/node_tool.rs` has about 930 production lines after `0053` added the node
marquee, against the ~500-line guide in `CLAUDE.md` §5. The Join rules (which pairs of end nodes
can be joined, and the reason line when they cannot) are a separate responsibility. Move them into
their own module the next time a slice changes the Node tool (likely `0055`). Update 2026-10-19:
`0055` brought it to about 967 production lines (Join and Split outcomes for the notices) without
the split; it stays open. Update 2026-12-05 (`0172` slice 1): the Join rules moved to
`node_tool/join.rs` (95 lines); `node_tool.rs` has about 1045 production lines and stays open (the drag
kinds are the next split). Update 2026-12-06 (`0175` slice 3): the Alt lasso added `Drag::Lasso`, the
Alt press variant and `NodeTool::lasso` (about 45 lines, the rest of the gesture is in `node_lasso.rs`
and `lasso_line.rs`); the file stays open.

## Node marquee rings are drawn as one mesh per ring (`0053`, 2026-10-14)

5,000 ringed nodes cost about 10.6 ms per frame against 3.2 ms for the plain Node-tool frame
(release, dev VM). This is inside the 16.7 ms budget of `0053` criterion 25. The fix is one ring
mesh drawn as GPU instances, which belongs with the renderer item "Canvas performance on
Linux/WebKitGTK" above. Each frame also builds a map of all anchors to find ringed positions;
passing positions with `ringed_nodes` would skip that.

## Image decoding blocks the webview's main thread, and a decoder panic ends the editor (`0058`, ADR 0017, 2026-10-14)

The editor core runs as wasm in the webview on desktop and in the browser (ADR 0001 §3), without
threads. A 12 Mpx JPEG decodes in the frame loop's thread, so the canvas stops for the length of the
decode (the import shows the `wait` cursor; opening a project with several large images decodes
them one per task). A panic inside a decoder aborts the wasm module and loses unsaved work,
because `catch_unwind` does not work on `wasm32-unknown-unknown`; the defences are the header
pre-checks, the decoder limits and a time-boxed fuzz run before the PR. The decoder tree
(`image` and its format crates) may contain `unsafe` in dependencies, counted by the spike of ADR
0017. **Resolution:** decode in a Web Worker with its own wasm instance (needs a second module
and a message protocol), or a streaming decoder with a deadline. Not needed before images are a
daily workflow.

Built 2026-10-26: a project's pictures are decoded on their first drawn frame, all in that frame
(no "one per task" yet, so the frames of a project with three 12 Mpx images show together after
about half a second instead of filling in one by one); a texture is released as soon as no drawn
image names it (hidden, deleted or another project), not after 30 s off screen, so unhiding a
large picture decodes it again. The desktop picker hands each file to the page as a JSON array of
numbers (the existing `pick_project` path), several times the file's size in transit for a 100 MB
photo. **Resolution:** decode one image per animation frame with the pending hatch of `0058`
criterion 30; an eviction clock passed in by the host; a binary IPC channel for file bytes.

## A template's size limit covers the packed file only

`specs/0046-document-shapes` criterion 22 refuses a template file over 64 MiB
(`curvyo-editor-wasm` `MAX_TEMPLATE_BYTES`). The limit is on the packed `.curvyo` bytes; what
`unpack` expands them to is bounded only as on the Open path (the container reader's own limits),
not by a template-specific cap. And the desktop host's `pick_project` (`curvyo-app`) reads the
whole file into memory before the core sees the length, so a much larger file is read in full
before it is refused. **Resolution:** check the file size in `pick_project` before reading (one
`metadata` call), and give `unpack` an expanded-size cap shared by Open and Template.

## Editor wasm size (`0074` onward, ADR 0020, 2026-10-24)

The release editor wasm (`curvyo_editor_wasm_bg.wasm` after `wasm-bindgen`, no `wasm-opt`) is
large and grows with every text feature. Measured 2026-10-24, release build as in
`frontend/scripts/build-wasm.sh`, Rust 1.99.0, `wasm-bindgen` 0.2.129:

| Revision | Bytes | gzip -9 | Since `4ece1b1` |
|---|---|---|---|
| `4ece1b1` (before the text engine) | 10,373,991 | 3,405,489 | |
| `main` at `3ff03cf` | 12,670,295 | 4,202,645 | +2,296,304 (2,242 KiB) |
| `story/text-kerning` (`0079` slice 4) | 12,763,446 | 4,227,451 | +2,389,455 (2,333 KiB) |
| `story/text-on-path` (`0080` slice 1) | 12,866,733 | 4,268,422 | +2,492,742 (2,434 KiB) |

Most of the growth is the text engine (`harfrust`, `read-fonts`, `skrifa`, about 1,290 KiB when
it came in with `0074`); the rest is the text features and other slices since. The earlier
per-slice running totals in this entry undercounted: `main` at `5535342` was already 2,105,496
bytes above `4ece1b1`.

`wasm-opt -Oz` (binaryen version 132, default features) on the `0080` build: 9,905,609 bytes
(-2,961,124, -23 %), gzip 3,916,280 (-352,142, -8 %). Most of the raw saving is the name
section: stripping only debug info and producers gives 10,713,444 bytes (gzip 3,938,676). The
optimized module gave byte-identical results to the plain one for `font_file_faces`,
`WasmFontChecks::check` and `face_preview_path` over the 17 bundled font files; the pass takes
about 3 minutes.

**History:** the CI job `wasm size` (`.github/workflows/wasm-size.yml`) writes the size and the
delta against main to the job summary of every pull request and records a row on every push to
`main` on branch `metrics/wasm-size`: [table](https://github.com/curvyo/curvyo/blob/metrics/wasm-size/wasm-size.md),
[chart](https://github.com/curvyo/curvyo/blob/metrics/wasm-size/wasm-size.svg). The rows above seed it.

**No hard budget (customer, 2026-10-24).** The size budgets of ADR 0020 (700 KiB, then 1.3,
1.4 and 2 MiB) are withdrawn: the size is not squeezed unless it becomes a problem. Features keep
reporting the size they add.

**Resolution:** open. Levers when start-up time or download size matters: a `wasm-opt -Oz` pass
in the release build (keeping the name section in development builds), and loading the text
engine as its own wasm module on first use of the Text tool.

## Text recognition in Trace adds a runtime, weights and a thread pool (ADR 0028, 2026-11-01)

[ADR 0028](adr/0028-ocr-text-in-trace.md) (Proposed, `specs/0091-trace-text-recognition`) accepts
these costs; numbers from `specs/0088-trace-recognition/research-ocr.md`, to be re-measured in the
first slice's PR:

- **Editor wasm about +0.93 MB gzip** (4.45 MB raw) for `rten`, loaded by the main thread too
  although only the trace worker runs it. No limit (customer, 2026-10-24, see "Editor wasm size").
- **Installer and web app +10.3 MB** of PaddleOCR weights in `frontend/public/models/` (Frage
  111 A), also in the repository.
- **`rayon` in the wasm tree of `vectrace`, `ui-core` and `editor-wasm`**, only through
  `rten`: a scoped exception to "no threads in `*-core`" and to the ADR 0011 §6 ban list.
- **First OCR of an image costs 4 to 5 s** of worker CPU in wasm (single thread, `+simd128`);
  cached per image for the session only.
- **OCR is not promised bit-identical between native and wasm** (`rten` picks SIMD kernels per
  target); golden files are native, the product runs wasm only (ADR 0028 §6).

- **Many short lines read slowly** (2026-11-01, `0091` criterion 28): recognition, not detection,
  takes the time. Wasm in Node: tester poster (8 lines) detection 0.85 s, recognition 1.76 s; the
  customer's font manager screenshot (804 x 698 px, 78 lines) detection 0.35 s, recognition
  17.4 s. Natively on one thread 0.32 / 0.32 s and 0.10 / 3.22 s. Each line is padded to 1024 px
  for the recogniser; at 320 px the screenshot reads in 1.23 s natively but the poster loses two
  umlauts (Ä read as Â, Å), so the pad stays. Tried 2026-11-02 (`vectrace/tests/padding.rs`
  guards the strings of the 1024 px read): each line padded to its own width in 64 px buckets and
  lines of one width batched reads the screenshot in 3.85 s in wasm (0.83 s natively) and the
  poster in 0.72 s, but changes 23 of 94 strings ("Äpfel" read as "Apfel" on the tester poster;
  on the screenshot partly better, "Hershey Script"), so it was not kept; any minimum pad below
  1024 px still loses the "Ä". Batching at 1024 px gains nothing (17.1 s). Next levers: a
  recogniser that reads short lines alone, or OCR on the user's request only.
  Since 2026-11-02 the lines are read by a pool of workers (min(cores - 1, 4), each loads the
  weights once, about 37 MB wasm memory each), strings unchanged: Chromium, 8 cores, "Reading
  text" on the screenshot 6.6 s (one reader 22.2 s), on the tester poster 2.3 s (3.3 s). The
  screenshot's text pass and font fit before the trace then take 14 s (78 lines). Profile
  (native, thread CPU, screenshot): text pass 0.16 s, font fit 9.2 s, of it 8.6 s the tier search
  and 7.9 s the per-face fits of the matcher (`fits_of`), 0.7 s the single-line fits; no cut in
  the matcher keeps every result, so the lines are fitted on the same pool (2026-11-02, results
  byte-identical to one worker): the fit before the trace 15.0 s -> 6.1 s, the whole job 38.9 s
  -> 14.4 s on the screenshot (tester poster 7.5 s -> 5.2 s). A pool worker holds about 76 MB of
  wasm memory with the weights, the faces of the tiers and its share.

**Resolution:** open. Levers: OCR as its own wasm module loaded on first use (removes the main-thread
cost, needs a second `-wasm` crate and an ADR), width buckets and batching in recognition (several
short lines in one padded input), a smaller detector. `rayon` leaves when `rten` makes it optional.

## The clone frame budget is not asserted on CI (`0049` criterion 44, 2026-10-24)

The absolute frame budget of 150 ms after the original of 10,000 clones moved (`0049` criterion 44,
also `0057` criterion 41) is checked on a developer machine in a release build only. CI runners
measured 152 to 206 ms of CPU time for it, depending on the runner. Customer decision 2026-10-24
(B): `curvyo-editor-wasm/tests/clone_budget.rs` asserts the 150 ms only when the `CI` environment
variable is not set and prints it on CI; the hardware-independent ratio (clones at most 1.2 times
ordinary copies plus 5 ms) stays asserted everywhere in release.

The same rule applies to the marquee frame of `0053` criterion 25 (16.7 ms;
`curvyo-editor-wasm/tests/node_marquee_interactivity.rs`, 2026-10-25): CI runners measured 18.2
and 19.4 ms of CPU time on PR #193, a developer machine 9.8 to 9.9 ms on the same commit.

**Resolution:** open. A dedicated benchmark runner with stable hardware would let CI assert the
absolute budgets again.

## The canvas draws more than 2,000 dashes per object solid (`0085` criterion 11, 2026-10-26)

The canvas draws more than 2,000 dashes per object solid (no draw-list cache); Stroke to path
follows it (`DashPattern::MAX_DASHES_PER_OBJECT`, read by `curvyo-render-core` and
`curvyo-geometry-core`), so a dense dash on a long path is outlined as a solid line.

**Resolution:** open. Raising the cap needs the cache.

## The tracer refuses a region with 65,000 holes or more (`0025` criterion 16, 2026-10-27)

`visioncortex` labels the clusters of one crop with `u16` and panics at 65,535. Our labelling is
`u32` and hands it one boundary at a time, so the panic cannot occur; the one place left where the
library's limit would show is a single region with that many holes, and criterion 16 turns it into
the status "Too much detail: raise Specks." (`vectrace`, `MAX_HOLES_PER_REGION`).

**Resolution:** open; the reason went with visioncortex (`specs/0089` slice D walks every
boundary itself on `u32` labels), so the limit can be lifted when criterion 16 is revisited.

## Native and wasm traces differ in the last few nodes (`0025` criterion 18, 2026-10-27)

`visioncortex` measures corner and splice angles with `f64::acos`, which is the platform `libm` on
native and Rust's `libm` on wasm. The golden files are native and exact; `npm test` compares the
wasm build with equal path counts, nodes within 1 % and boxes within 0.01 mm. The preview and
Create paths run in the same wasm worker, so what is previewed is what is created.

**Resolution:** resolved 2026-10-29 (`specs/0089` slice D): visioncortex left the tracer; our own
contour, corners and fit use basic operations and `sqrt` only, and `npm test` compares the wasm
trace with the goldens exactly (equal counts, points within 1e-6 mm).

## The first reduced copy of a large image is made on the main thread (`0025` criterion 58, 2026-10-28)

The reduced copy (longest side 1,000 px) of a 16 Mpx image takes about 42 ms of CPU native
(release), on the main thread, the first time the image is previewed; it is then kept. In wasm it
may pass the 50 ms of criterion 58. Making it in the worker needs a second trace entry point.

**Resolution:** open.

## The trace wash has no dark-theme value (`0025` criterion 68 b, 2026-10-28)

The traced image is washed by white at 65 % (a path drawn directly above the image in the Trace
tool). Criterion 68 b also names the canvas colour at 65 % for a dark theme, but there is no dark
theme yet (`docs/design-system.md`), so the colour is fixed in `curvyo-editor-wasm`
(`session/trace.rs`, `TRACE_WASH`).

**Resolution:** open; the dark theme swaps the wash colour when it is built.

## The Layers tooltip of a trace group lasts for the session (`0025` criterion 30, 2026-10-28)

The counts behind "Traced: 7 paths, 412 nodes." in a trace group's Layers row come from the
session that ran Create paths; they are not in the project (criterion 33: no format change), so a
reopened project shows the row without that line.

**Resolution:** accepted unless the customer wants the line after reopening; then it would be
derived from the group's compound path instead.

## Public seven-argument `trace_job`

`curvyo_ui_core::trace_job` (seven positional arguments) is used only by tests. Move it into a
shared test helper later and keep `trace_job_with` as the one public entry point.

## The Linux Import dialog is bound to GTK3 (`0087` criterion 26, 2026-10-28)

The preview pane of the Import dialog (`curvyo-app/src/import_dialog.rs`) is a GTK3
`FileChooserDialog` preview widget. GTK4 removed preview widgets, so when Tauri moves to GTK4 and
WebKitGTK 6 the dialog has to be rebuilt (an own pane in a GTK4 window, or an in-app file browser).

**Resolution:** open; rewritten with the Tauri GTK4 move.

## A Flatpak build would lose the Import preview (`0087` criterion 26, 2026-10-28)

Inside a Flatpak sandbox the file dialog has to go through the xdg desktop portal
(`org.freedesktop.portal.FileChooser`), which has no preview option. A Flatpak build would show the
portal's dialog without our pane.

**Resolution:** open; decided when a Flatpak build is planned.

## The SVG preview's rasterizer lives in `curvyo-app` (`0087` criterion 26, 2026-10-29)

The Import dialog's SVG preview draws with a small anti-aliased fill of its own
(`curvyo-app/src/raster.rs`, with a work budget against hostile files). It is pure and has one
caller, so it stays in the app crate for now.

**Resolution:** open; when a second caller needs CPU rasterization (an export thumbnail, a raster
check in tests), move it into a `*-core` crate (needs an ADR).

## File bytes cross the host boundary as JSON number arrays (`0087` criterion 6, 2026-10-29)

`read_local_files` (pasted and dropped local files), `pick_import_files` and the other commands that
hand file bytes to the page return `Vec<u8>`, which Tauri serializes as a JSON array of numbers:
about four times the file's size in text, parsed on the page's main thread. A file near the
100 MB import limit costs several hundred MB of IPC text and noticeable time.

**Resolution:** open; move file bytes to a raw IPC response (`tauri::ipc::Response`) or a channel
when the import of large files is worked on.

## Trace peak memory reaches 20 to 80 B/px on small pictures and with Upscale (`0089` slice A, 2026-10-29)

ADR 0023 §8 and `specs/0089` adrs.md §8 expect about 11 B/px steady state and 16 B/px at most.
The slice A reference run (`reference_table`, counting allocator, peak above the input per source
pixel) measures 5 to 8 B/px at Logo / Line art on 1x pictures, but 20 to 80 B/px on the smallest
0.25x pictures (fixed per-trace overhead over few pixels) and 20 to 29 B/px with Upscale
(Engraving), because the 2x copy counts four times per source pixel. The 16 Mpx memory test still
passes; no self-made limit is set.

**Resolution:** open; revisit with the stage cache of `specs/0089` adrs.md §6 (slice E), which
changes what is held between traces.

## One Recognise text step can take up to 2 s on a script line (`0088`, 2026-10-31)

The CPU targets of `adrs.md` decision 8 are met (tester and implementer, native release, thread
CPU: tier-4 hit cold 253 ms of 300, 64 faces first run 1.07 s of 1.3, cached 243 ms of 300,
descriptors 13 ms a face of 15, worst case 200 faces 3.06 s of 4). The run builds one cold face
per step, then searches one line per face source per step. A single line of joined script (Great
Vibes at 24 mm in the synthetic harness) still takes up to 2 s in one step, because each face is
fitted again at its own size and the line is turned up to eight times; the bar cannot paint or
stop during that step. Not measured in wasm yet.

**Resolution:** open; split a line's search into one face per step when a customer run shows the
wait.

## System font faces read by Recognise text stay loaded for the session (`0088`, 2026-10-31)

A run that reaches tier 5 hands the bytes of up to 64 system faces to the session's `FaceStore`,
with their recognition references; nothing evicts them until the session ends (New, Open, close),
so one such run can hold some tens of MB.

**Resolution:** open; drop faces the document does not use after a run, or bound the store, when
memory use shows it.

## Sketch constraint glyphs are redrawn FreeCAD icons (`0066` revision 2, 2026-10-31)

The Constraints rail card and the canvas constraint symbols use single-colour redrawings of the
FreeCAD Sketcher constraint icons (LGPL-2.1-or-later, `docs/third-party-assets.md`), kept in one
file, `frontend/src/components/sketch/icons/constraintIcons.tsx`, as the UX notes ask.

**Resolution:** open; replace with Curvyo's own icon set when the design system gets one, and
drop the attribution entry then.

## Snapping pixel zones are bare `f64` (`0060`, found in `0090` ADRs, 2026-10-31)

`DocumentSnapping`'s capture and release zones (`curvyo-document-core/src/snapping.rs`) and the
resolver's pixel quantities are plain `f64`, against `CLAUDE.md` §5 (units are newtypes).
`0090` introduces a screen-pixel newtype for the grid.

**Resolution:** open; move the snapping zones onto the same newtype in a `chore/` PR.

## Text recognition grows the editor wasm by 0.84 MB gzip (`0091`, 2026-11-01)

`specs/0091-trace-text-recognition` slice 1, ADR 0028: `curvyo-ocr-core` with `rten` grows the
editor wasm from 19.56 to 22.92 MB raw (5.88 to 6.72 MB gzip -9, +0.84 MB) for code the main
thread loads but only the trace worker runs; the weights add 10.3 MB to the installer and the web
app. With wasm SIMD (ADR 0028 note of 2026-11-01) the OCR of the 2000 x 2000 px reference poster
takes 3.0 s CPU in wasm, the weights load in 0.19 s, peak linear memory 178 MB. No limit is set
(`CLAUDE.md` §3). Resolved by a worker-only module, if the size ever matters.

## A line no face fits searches every face tier in Trace (`0091`, 2026-11-01)

`specs/0091-trace-text-recognition` slice 1: the font fit runs in the trace worker (the page only
reads the font files the fit asks for and hands them in), so the main thread is free; the
8-line reference poster fits in 1.4 to 1.6 s thread CPU natively. A line no face fits (set in the
nearest face, Frage 114 B) is still searched through every tier, the system fonts included (up to
64 faces read and prepared in the worker), and a new worker after a stopped job prepares its faces
again. Resolved by a stage cache that keeps the worker (see "The trace worker has no stage
cache") and a faster matcher.

## Create paths with many recognised texts: one long first fill (`0091`, 2026-11-02)

**What:** after Create paths on the customer screenshot (~60 new text objects) the renderer's first
fill of the new text shapes is one main-thread task of 179 to 190 ms (Chromium). The reading and
fitting phases stay under 110 ms.
**Why accepted:** it happens once per Create paths, and the cause is the renderer, not Trace.
**Resolution:** open; belongs with "Canvas performance on Linux/WebKitGTK" (glyph shapes cached or
filled in slices).

## Pattern fills reach only the canvas, SVG export and Convert to paths (`0071`, ADR 0029, 2026-11-02)

PNG export and laser and plotter jobs do not exist yet, so `specs/0071-pattern-fill` criteria 26
and 27 are tested for SVG only. Each of those outputs must read the pieces from
`curvyo_geometry_core::pattern::pattern_pieces` (ADR 0029 §8), never expand patterns on its own.
Resolved by the first story that adds PNG export or a machine job, with a pattern golden.

2026-11-17 (`0029`): pattern fills run as their outline in 0029. The first machine job (GRBL)
burns a patterned shape's outline only and does not read `pattern_pieces` yet (safe default; no
pattern golden yet). Still open for laser jobs and PNG export.

## Pattern fill: previews and edge cases (`0071`, 2026-11-02)

- A refusal check on commit generates the pattern once more to know it fits (one generation, at
  most tens of ms at the defaults).
- The history previews and a document preview draw a patterned shape without its pattern
  (render-core only skips the solid fill): only the live canvas expands pieces.
- The SVG export writes a linked clone as `<use>` of its source; a clone scaled against its
  source then shows the source's pattern scaled, while the canvas keeps spacings in mm.
- "Strokes as paths" leaves Lines pieces as stroked paths.
Resolved when the previews are taken up (Proposal: with the next Style panel story).

## Pattern fill: the work limit is a measured native budget (`0071`, 2026-11-02)

The work limit (`curvyo_geometry_core::PATTERN_MAX_WORK`, about 100 ms of a native release build,
lead 2026-11-02) is not a customer limit. Its unit costs (`pattern/cost.rs`, `Step::unit`) are an
upper envelope fitted to 220 cases measured natively on midna (`plan.md`, "Measurements"); the
wasm build was not measured and is slower, so a pattern near the limit may hold the browser tab
longer than 100 ms. The envelope is up to six times above the real cost for some cases (Crosshatch
in Shapes mode, closed pieces on outlines with thousands of fine spikes), which refuses patterns
that would have been fast. Resolved by a wasm thread-CPU measurement of the same cases and, if
the refusals bother the customer, generation off the UI thread (a worker), after which the limit
can be raised.

## Tiling Apply of 10,000 instances is near its 500 ms target (`0069` criterion 40, 2026-11-02)

An Apply that creates 10,000 instances with every variance channel on costs about 300 ms of thread
CPU locally and 507 ms on the CI runner (release build): about 170 ms are the Loro writes of the
instances (clone, own placement, own style, cell key, tree node) and about 110 ms the session's
read of the new document after the command. A seed change on 10,000 costs about 294 ms locally
after the duplicate reads were removed. The 500 ms targets are Proposals, so
`curvyo-editor-wasm/tests/tiling_budget.rs` reports them without asserting; the preview budget
(50 ms, measured 6 ms) stays asserted.

**Resolution:** open; candidates are writing own style only for the varied fields and a cheaper
post-command read for large groups. Decide with the customer whether a hard target is wanted.

## A live source drag of a 100 x 100 tiling costs about 85 ms a frame (`0069` criterion 29, 2026-11-02)

While the source of a tiling is scaled or node-dragged, every clone instance is resolved and
drawn as itself each frame (customer 2026-11-02, "it should be live"). With 10,000 instances of
a 50-segment source a frame costs about 85 ms of thread CPU (release, local), against about
40 ms before, when the instances were held still; a 10 x 10 tiling costs about 1 ms.
`curvyo-editor-wasm/tests/tiling_budget.rs` reports it against a 16 ms Proposal target without
asserting.

**Resolution:** open; candidates are drawing the instances from one tessellation of the source
under their matrices, and moving rather than copying the swapped objects.

## The relay speaks plain HTTP on loopback by design and lets anyone create a room (`0092`, 2026-11-03; reworded 2026-12-11)

Note 2026-12-11 (`yccg-cloud` PR a1): plain HTTP on loopback by design (TLS at the operator's
proxy, ADR 7xv5, ADR 49wc); strangers are held by the limits of ADR 17n3 decision 6 (per-address
connection and proof limits, a per-room record rate); quotas come in PR a4, login for room
creation in slice b2. The title was "The relay has no TLS and lets anyone create a room".

Note 2026-12-14 (`yccg-cloud` PR b2a): the second half narrows to clouds whose login is not required.
With `admin settings set login required` a new room needs an account (a ticket, or a device of a
linked device group), also during the grace period, and every connection needs one after it; a cloud
with login `off` or `optional` still lets anyone who reaches it create a room, held by the limits and
the quotas.

Note 2026-12-08: under Frage eypw A TLS stays out of the binary by design (ADR 49wc); the TLS
half of this entry becomes "The cloud's proxy-to-server hop is plain HTTP", and quotas, limits and
room deletion come with `yccg-cloud` slice a (ADR 17n3).

Note 2026-12-09: the plain `ws://` half is decided by the transport rule (ADR 7xv5, R-SYS-015):
clients refuse `ws://` to any address that is not loopback and the server listens on loopback
unless the operator sets another address; the remaining hop entry is "The server cannot check that
the hop to it is encrypted".

`curvyo-sync-server` speaks plain `ws://` and creates a room for any genesis it receives
([ADR 0031](adr/0031-sync-engine-relay-protocol-and-transport.md) decision 11, COOP-HOST): fine on
the LAN demo, where the content is sealed anyway (ADR 0008), but anyone who reaches the port can
fill its disk. There are no quotas and no rate limits. The browser build cannot join a `ws://`
relay from an `https://` page, so it waits for `wss://`.

**Resolution:** the Kubernetes step: a TLS-terminating ingress offering `wss://`, then room
quotas and rate limits in the server (own story).

## Unauthenticated connections can hold a 64 MiB message each (`yccg-cloud` PR a1, architect review S7, 2026-12-11)

Up to 512 unauthenticated connections (ADR 17n3 decision 6) may each send one message of up to
64 MiB before admission; the shared inbound budget of 128 MiB applies only after the WebSocket
layer has read a whole message, so the worst case is 512 × 64 MiB in memory. Known gap in the
security document §12.3.

**Resolution:** a smaller message limit before admission (a `Hello` and a `Proof` are small), set
on the socket until the relay admits the connection.

## The relay's file store allows one replica (`0092`, 2026-11-03)

One server process owns its data directory (criterion 38): the room logs, keyrings and snapshots
are plain files appended and renamed by one thread, so two replicas on one volume would corrupt
them, and two volumes would split the rooms. A restart is the only failover; clients reconnect
within 30 s (criterion 20).

**Resolution:** open; a store with its own replication, or rooms partitioned across replicas by
id, when one instance is no longer enough.

Note 2026-12-11 (`yccg-cloud` PR a1): the memory half is gone (the relay keeps an index, the
envelopes stay on disk, ADR 1zr0 decision 6), and one process per data directory is now enforced
by an exclusive lock on `<data>/lock` (ADR 1zr0 decision 7). One replica remains.

## Joining needs a member online (`0092`, 2026-11-03)

COOP-JOIN A: the invite link holds only a one-time secret, and the joiner gets the document key
from an online member's `RewrapEpoch` ([ADR 0010](adr/0010-document-keyring-admins-and-revocation.md)
§7 as amended). With no member online the joiner waits, and an invite that expires (by the
admitting member's clock) before a member sees the claim is not completed: the joiner asks for a
new link.

**Resolution:** accepted for slice 1; the verified flow of slice 2 adds no offline path either. A
key in the link (ADR 0010 §7's original shape) would remove the wait at the cost of the server
holding a link that opens the document.

## A record that stays damaged is skipped after one resync (`0092` criterion 25, 2026-11-03)

A received record that does not open or import is shown once and the session resyncs from the
room's snapshot (`ClientSession::record_rejected`, `curvyo-sync-core/src/client/inbound.rs`). If the
same record fails again, it is skipped instead of looped on. Updates that depend on it then stay
pending in Loro and do not show until a newer snapshot (from a member that imported it) covers
them. Only a misbehaving member or a damaged relay store produces such a record.

**Resolution:** open; a member could upload a fresh snapshot when a peer reports a skipped record,
or the relay could drop a record no member can open. Decide when it shows up outside tests.

## Two `sha2` lines in the tree (`0092`, 2026-11-03)

`curvyo-crypto-core` uses `sha2` 0.11 (the line `ed25519-dalek` 3 and `hkdf` 0.13 use) while the
rest of the workspace is on 0.10; `cargo deny` warns about the duplicate. Costs build time and
wasm size, no behaviour.

**Resolution:** move the workspace to `sha2` 0.11 when its other users (`digest` 0.10 tree) allow,
in a Renovate batch.

## One wasm trap poisons the main instance for good (2026-11-04)

A single trap in the main wasm instance leaves it unusable ("null pointer passed to rust" on every later call), and the app has no recovery or reload path yet.

## Only a Save from the window writes a thumbnail (`0095` criterion 6, 2026-11-03)

The thumbnail in `thumbnail.png` is drawn by the page's GPU renderer into an offscreen canvas on
Save (`frontend/src/lib/pageThumbnail.ts`, `WasmThumbnail`) and put into the container by the host
(`curvyo_storage_io::with_thumbnail`). Every write without a window has none: a new or duplicated
workspace document, a file written by the background writer or a join (M5, M6), a later CLI or
headless save. Their rows show the placeholder until the document is saved from the window. A
document saved where no WebGL context exists (a webview without GPU) gets none either.

**Resolution:** open; a CPU rasteriser of the draw list in a core crate (see "The SVG preview's
rasterizer lives in `curvyo-app`") would let every writer draw one. Decide when the background
writer lands or a headless save is built.

## A shared workspace never purges its tombstones (`0095`, ADR 0037 decision 6, 2026-11-03)

A deleted document or folder stays in the list as a tombstone, and its state stays in the
workspace room and in every workspace snapshot, so that any member can restore it (criterion 40).
Each device also keeps a copy as `.curvyo-workspace/deleted/<id>.curvyo` (**Proposal** of M7,
for the architect: a member has no other local copy to restore from or to put into the next
snapshot). A workspace that deletes much grows without bound.

**Resolution:** a purge rule (age, or an explicit "Delete for good" by an admin) with a later
slice of the workspace; needs an ADR addendum (who may purge, what a member offline at the purge
does).

## A workspace folder is watched by polling every 2 s (`0095` criteria 5 and 7, ADR 0037 decision 2)

The File tab rescans the open workspace every 2 s (names, sizes, times; a shared workspace also
reads each changed file's sharing members). 500 documents cost 0.5 ms per scan, so this is cheap
for the target, but it is late by up to 2 s and scans when nothing changed.

**Resolution:** an OS file watcher in `curvyo-storage-io` (`notify`, an ADR for the dependency)
once a workspace of thousands of files or a battery complaint shows the cost.

## Workspace names are compared without Unicode normalisation (`0095` criteria 13, 38, ADR 0037 decision 6)

Names are compared under `to_lowercase` only. "Café" typed as one code point on one computer and
as "e" plus a combining accent on another are two names: both stay, neither gets " 2", and on
macOS (which normalises file names) the two files can collide on disk.

**Resolution:** NFC before every comparison and on every name written, with a dependency
(`unicode-normalization`) and an ADR note; tests with decomposed names from a macOS peer.

## A missing document whose records keep arriving holds the marker cursor back (`0095` criterion 41, 2026-11-03)

When a document of a shared workspace is "Missing on this computer" (another program removed its
file), its records cannot be written into a file, and the marker cursor never passes a record
that is not in a file (M5 rule). Until the maker uses Download again, every reconnect asks the
relay from that cursor again, so the replay grows with every record of the workspace after it. No
edit is lost; criterion 41 asks only for the row state and Download again, which work.

**Resolution:** keep the records of a missing document beside the marker (like the kept copies of
deleted documents) so the cursor can pass them, or offer Download again automatically when the
replay passes a size.

## Notices name the author of a rename or move only when that member was seen online (`0095`, `ux-notes.md` section 7)

A rename or move notice names the member whose list record carried it, by the list replica peer
that member's presence announced in this session (**Proposal**). A change made offline and merged
while its author is not online, or before the first presence heartbeat (2 s), says "Someone".
The criteria (36, 37) ask only for the change to reach the disk; the UX notes name the member.

**Resolution:** keep the list peer to label mapping beside the marker (it only grows by members),
or record the author in the list's node meta with an ADR 0037 note (a list format addition).

## A workspace snapshot is sealed on the main thread (`0095` criterion 31, ADR 0037 decision 8, 2026-11-03)

The main session seals every part of a workspace snapshot in one go when the snapshot is due
(about 1 ms per MiB on the measuring machine): a 100 MiB workspace stalls the window for about
100 ms each time a snapshot is due. The worker holds no keys (decision 8), so the sealing cannot
move there without an ADR change.

**Resolution:** seal and send one part per tick of the sync pump, so no tick seals more than one
part (4 MiB).

## The relay holds staged and current snapshot parts in memory, and staging has no size limit (`0095`, ADR 0037 decision 7, 2026-11-03)

A room keeps its current multi-part snapshot and the parts being uploaded in memory as well as
on disk, so a busy workspace room can hold two snapshots at once. Each message is capped at
64 MiB (ADR 0031 decision 10), but the number of parts of one upload is not: a member can stage
any number of parts until its connection closes.

**Resolution:** a per-room ceiling on staged bytes (refuse the upload past it with `Protocol`),
and serve the current snapshot's parts from disk instead of memory.

**Closed 2026-12-11** (`yccg-cloud` PR a1, ADR 1zr0 decision 6): the relay keeps an index of
lengths only and the server serves every snapshot part and record from disk; staged bytes per
room are capped at `STAGED_BYTES_MAX` (refused with `Protocol`).

- **0095: share.json v2 parsed twice.** `curvyo-storage-io/src/workspace_share_files.rs` (`names_workspace`) reads `share.json` v2 as raw JSON next to `curvyo-document-core`'s `WorkspaceShareRecord::from_share_json`. Fix: `remove_marker_share` takes a predicate that `curvyo-app` fills from document-core (architect review, 2026-11-03).

## The format-36 page-kind migration can duplicate a clone in a shared room (`0098` criterion 19, ADR 0042 §9, 2026-11-05)

The migration is one commit at open. In a shared workspace, two devices that open the same
format-36 document before they have synced each move the page sketch and each create the linked
clone left in its old place: the sketch page converges by its deterministic id, the clone does
not, so two identical clones lie on top of each other. Development build, no compatibility
promise; the result is visible and either clone can be deleted.

**Resolution:** none planned. If old shared files ever matter, run the migration only on the
device that holds the room's newest snapshot, or derive the clone's identity from the sketch's.

## Document fonts (`0107`, ADR 0047, 2026-11-09)

- **Unused embedded fonts stay in the file until the document wipe.** A font a text no longer uses
  keeps its `assets/<hash>.bin` (history and undo may need it), like pictures. Pruning on save
  would break undo of a text deletion.
- **Fonts are Stored, not compressed.** TrueType and CFF fonts compress by about 40 to 60 percent;
  a file with a CJK font is large. Compressing the font members is a follow-up that needs a member
  flag or extension and a reader change.
- **"Installed" compares family and style names**, not bytes (FONT-INSTALL-MEANING default): a
  same-named font with other bytes counts as installed and the embedded bytes still draw the text.
- **Embedding follows OS/2 `fsType`** value 2 (restricted licence) as not embedded
  (FONT-LICENCE default A); other restrictions (preview and print only) are treated as allowed.
- **Fonts count against the 512 MiB asset budget** shared with pictures; no limit of our own.

## Find centre lines freezes the main thread at Apply and while previewing large results (`0117`, 2026-11-18, measured 2026-11-19)

Since round B the kernel and the preview run in the worker (ADR 0063 amendment 2026-11-18, W)
and Apply prepares its drawings in slices of 20,000 result nodes (under 1 ms native each), but
the write itself is one `document.batch`, so it stays one undo step. Measured on 537 traced
whales (93,438 nodes, about 10,000 result paths; native release, thread CPU,
`criterion_18_the_preview_and_apply_of_100000_nodes`, 2026-11-19; wasm is slower):

| Main thread at 93,438 nodes | Time | Budget (ADR 0063 C, native) |
|---|---|---|
| A frame of the subjects before the bar opens | 78 ms | |
| The first frame with the preview (`frame_draw_list`, its mesh built) | 1.0 s | 50 ms |
| Each next frame with the preview (the preview mesh is cached; the rest is not yet profiled) | 0.43 s | 50 ms |
| The batch of Apply | 0.78 s (1.03 s before the delete skipped its full read) | 50 ms |
| The first frame after Apply (the new paths' variable-width artwork) | 1.24 s | 50 ms |
| The next frame after Apply (about 10,000 profiled paths; not yet profiled whether it is general rendering of profiled paths) | 0.63 s | |

The worker's linear memory (wasm in Node, the same 537 whales): 76 MB after the subjects,
**306 MB after the first painted preview** (the preview message 35 MB, Optimise 50 % with inner
areas 45 MB), above ADR 0063 W's first 256 MB (now 320 MB, a Proposal, asserted in
`frontend/tests/centreLinesWorkerMemory.test.ts`); it does not shrink, and the worker is
terminated when the bar closes. **Resolution:** drop the painted-outline memo for large results or send the
outlines in parts.

The batch grows about linearly (75 ms at 54 whales, 0.2 s at 135, 0.53 s at 270): insert about
0.47 s, width points 0.28 s, delete the rest. A whale or the dolphin commits and draws in under
0.1 s. Accepted for now (Frage 227 CENTRE-COMMIT-FREEZE, default A: the PR states the freeze in
"What changes in the demo"). **Resolution:** a `document-core` transaction open across slices
(an API change, its own ADR 0063 amendment and architect review) or a cheaper bulk insert;
seeding the `width_outlines` memo from the worker's painted outlines; and a preview drawn from
the worker's polygons without a per-frame rebuild.

## kurbo 0.13.1 curve fitting hangs or panics on unbounded candidates (`0117`, 2026-11-16, root cause 2026-11-19)

`kurbo::fit::cubic_fit` puts no upper bound on a candidate's arm lengths `d0`, `d1` (its own
comment: "We could implement a maximum d value here"). Near a zero denominator a finite candidate
gets arms of millions of chords. When it passes the ray test on a "spicy" range,
`CurveDist::eval_arc` calls `inv_arclen` with `epsilon = 1e-9 / arclen`: above about 1e7 units of
arc length the bracket of `solve_itp` cannot shrink below one ulp and it loops for ever (release
and debug), above about 2e10 `1u64 << nmax` overflows (a panic in debug). In the app that stalls
the centre lines worker. Found by the proptest `noisy_pieces_far_from_the_origin_fit` (seeds in
`curvyo-geometry-core/proptest-regressions/centre_line/fit.txt`). **Workaround:**
`centre_line/safe_fit.rs` recomputes kurbo's candidates and ray test for each range before kurbo
fits it (via `ParamCurveFit::break_cusp`, which `fit_to_bezpath_rec` asks first) and splits a
range that would measure a candidate longer than 10 m; the anchor merge skips such a range;
pieces still fit in local coordinates. No issue is filed yet (the lead files it upstream; the
link goes here). **Resolution:** drop `safe_fit.rs` once kurbo bounds the arms. Draft issue for
`linebender/kurbo`:

> **`fit_to_bezpath` / `simplify_bezpath` can hang (release) or overflow `1u64 << nmax` (debug)
> on a candidate with unbounded arms.** kurbo 0.13.1. `cubic_fit` returns candidates whose `d0`
> or `d1` is finite but huge when `0.5 * d0 * s01 - s1` is near zero. If such a candidate passes
> `eval_ray` and the range is spicy, `eval_arc` calls `c.inv_arclen(c_arclen * s, 1e-9)`; with
> `arclen` above about 1e7, `solve_itp`'s `epsilon = 1e-9 / arclen` is below one ulp of `t`, so
> the loop never ends; above about 2e10, `nmax >= 64` and `1u64 << nmax` overflows. Repro:
> `simplify_bezpath` of the Catmull-Rom curve through the points of a random walk of 8 steps of
> 0.01 to 0.5 units with turns up to ±3.2 rad and accuracy 0.15 (the seeds in our proptest file).
> Suggested fix: the maximum `d` value the comment in `cubic_fit` proposes (for example
> `d0, d1 <= 1e3`), and an `epsilon` floor in `inv_arclen` relative to `t`'s ulp.

## kurbo 0.13.1 curve fitting accepts a cubic that runs past its source (`0117`, 2026-11-20)

`fit_to_cubic` measures a candidate's error by rays cast from the source curve only, so a
candidate that runs on past the source's end along a straight run is accepted: on the dolphin a
crest's straight leg was fitted with a 121 mm handle and painted 15 mm outside the shape.
**Workaround:** `centre_line/safe_fit.rs` (`strays`) samples each fitted cubic and splits a piece
whose cubic strays more than three times the accuracy from the piece's points (no issue filed
yet; the lead files it upstream with the one above). **Resolution:** drop `strays` once kurbo
measures the error both ways.

## Centre lines: known remainders (`0117`, 2026-11-18)

Accepted by the customer on 2026-11-18; the paths and junctions stay as they are and are refined
for satin stitch (embroidery family) rather than here.

- A crest wider than about 130 degrees, or one with a rounded trace corner, has no tip spur: the
  two arms stay two paths (trunk plus overlapping branch). Two thin orca crests are not reached.
- A flipper corner paints up to 0.51 mm outside the shape; one orca leg 0.166 mm at a 50 degree crest.
- T-junction branch ends are butt-cut rectangles (real branches, not tips); the preview draws the
  branch outline over the trunk when Overlap is above 0.
- Applying at 10k nodes or more freezes the main thread for 0.8 to 1 s (Frage 227, default A);
  the preview costs 0.43 s per frame at 93k nodes; the native 100k test is `#[ignore]`d; the
  worker memory is 306 of 320 MB at 93k nodes.
- Optional input of the earlier plan: more nodes per joined tip (about 8 width points each).

**Resolution:** satin-stitch story; off-thread commit for the freeze.

## Gradient fill: known gaps (`0124`, 2026-11-18)

- **A History document preview greys laser-page gradients by today's pages.** The version's
  leaves are placed on the current document's pages (`session/frame.rs`,
  `laser_gradient_ids`), not on the pages the version had; a leaf that moved between a drawing
  and a laser page since shows the other look. **Resolution:** read the homes from the version's
  own pages when the preview builds its read.
- **The tiling bar's instance preview draws gradients in colour on a laser page.** Its preview
  instances have fresh ids that are not in the laser set (`session/tiling_view.rs`); the applied
  tiling is grey. **Resolution:** grey by the source leaf's home.
- **The stop table is cut at the device's largest 2D texture.** One row holds 1,024 stops; a
  frame whose distinct stop lists need more rows than `max_texture_dimension_2d` (2,048 on
  WebGL2's minimum, so about 2 million distinct stops) uploads only the rows that fit, and the
  shapes that read past the cut are drawn transparent (`gpu_stops.rs`,
  `DrawList::stop_texture_within`). Equal stop lists share their rows, so 10,000 shapes with
  one list cost one row. **Resolution:** a second texture or a texture array when a real file
  reaches it.
- **SVG export writes every gradient's stops in full.** Each exported shape gets its own
  `linearGradient` or `radialGradient` with all its `stop` elements (`write_gradient.rs`);
  shapes with equal stops do not share one stop vector through `href`, as Inkscape writes its
  vector gradient plus a per-object link. A file of 1,000 shapes with one 9-stop gradient
  repeats the stops 1,000 times. **Resolution:** write one stop-only gradient per distinct stop
  list and `href` it from each shape's gradient, keeping the ids stable and the output
  byte-identical across exports.
- **Three selection bars use shadcn's `--accent` instead of `--editor-accent`.** In the panel
  `--accent` is shadcn's grey hover surface (`docs/design-system.md`, 2026-10-03 wiring note),
  so the 3px bars of `OperationRow.tsx` (line 127), `MaterialRow.tsx` (line 73) and
  `MaterialPick.tsx` (line 177) show grey, not the selection blue. Found in the `0124` UX
  review, where the Gradient block's active-stop bar had the same mistake (fixed there).
  **Resolution:** a separate fix PR switches the three to `--editor-accent`.

## Image optimisation: known gaps (`0135`, 2026-11-19)

- **The whole asset store sits in wasm memory, with up to about 1 GiB of assets.** Pictures and
  fonts (512 MiB) plus derived AI results (512 MiB, ADR 0077 §6) are held in the editor's
  memory in the browser build. **Resolution:** when an out-of-memory is measured, page assets
  from IndexedDB or the container on demand instead of holding the store.
- **A second wasm instance holds a second Loro replica of the open document, without assets (`0136`, ADR 0079 §4, 2026-11-23).** The recovery worker keeps its own replica of the open document, so in the browser build the operations sit in memory twice; the replica holds no asset bytes. **Resolution:** when an out-of-memory is measured, drop the replica and reseed the worker from the container, as a reseed already does at an idle moment. Trigger: a measured out-of-memory.
- **Operating the model origin and CDN is a customer operating duty (Frage 280 A, 2026-11-19).**
  A domain, an origin bucket and a CDN in front, plus an upload per model version (ADR 0076),
  must be kept alive for the AI tools to download on demand (models are never bundled); the app
  does not work around a lost host except through stored results. **Resolution:** the runbook
  `docs/runbooks/ai-models.md` (slice 3) lists the three files, their conversion, the upload paths,
  where the pinned hashes go and the host settings; bundling was rejected by the customer.
- **Upscale misses the 30 s target on machines with few cores (slice 3 and `0143`, 2026-11-23).**
  With the pool of ADR 0078, 1 Mpx takes 19.8 s (Upscale) and 6.9 s (AI denoise) on 8 cores in
  Chromium; with one or two logical cores (N = 1) about 80 s and 27 s, behind a progress bar,
  Cancel and "Running on one core". Firefox and the desktop webviews are not measured.
  **Resolution:** native inference in the desktop app (ADR 0078 option D) or a WebGPU runtime,
  each its own ADR, when a maker reports it.
- **The desktop app caches models in the webview's IndexedDB, not in its data folder (slice 3,
  Proposal).** ADR 0076 §8 names `curvyo-storage-io` commands (`model_append`, `model_commit`,
  `model_read`, `model_remove`); this slice uses the browser store in both builds, so a desktop
  model can be evicted like a browser one (it then downloads again after the consent line).
  **Resolution:** the four app commands and a desktop `ModelStore` behind the same interface.
- **Stored AI results are not sent to workspace peers (slice 3, 2026-11-23).** ADR 0077 §7
  has derived assets travel as asset records; the sync, the background writer and adopting a
  document push only the pictures' and fonts' assets (`image_assets`, `received_assets` in
  `curvyo-editor-wasm`), so a peer sees the step's result as missing and does not burn the
  picture until it runs the step. **Resolution:** include `referenced_derived_assets` in those
  three paths and store a received derived record with `insert_derived_asset`.
- **No About licence list exists yet (slice 3).** ADR 0076 §9 puts the models' licences,
  attribution and training data in the About dialog; the app has no About dialog. The data is in
  `ai_models_json()` and beside each file on the host (`LICENSE.txt`). **Resolution:** the About
  dialog story lists the models (and the OCR weights, `docs/third-party-assets.md`).
- **The step drag's ghost is the row's name, not the row (2026-11-20).** The `0101` reorder drag
  shows a picture of the dragged row; the Adjustments list shows its name in a 70 % chip.
  **Resolution:** draw the row itself as the ghost when the list gets a second drag polish pass.
- **The Levels histogram reads the rows above at most 256 Kpx and per channel only after grey
  (2026-11-20, Proposal).** It is a readout: Denoise above it runs on the grey of a reduced mip,
  not per channel at the pane's level (criterion 16). **Resolution:** read the Before and after
  pane's reduced picture of the rows above once the pane keeps per-step results.
- **Only the memory budget, not a failed allocation, skips a step (criterion 56, 2026-11-20).** A
  run checks its bytes against `RUN_BYTES` (160 MiB) before each step; a real allocation failure
  in wasm still aborts. **Resolution:** fallible allocation of the step buffers if a measured
  out-of-memory appears below the budget.
- **An image copied into another document loses its adjustments (criterion 10, slice 2,
  2026-11-20, Proposal).** Copy and Paste adjustments, Duplicate and clones carry Preset,
  Strength, Dither and stack; the app's object clipboard between documents is not part of slice
  2, so a picture pasted into another project arrives as imported. **Resolution:** the object
  clipboard story carries the image node's registers with its asset.
- **The Crop bar has no entry chip on a handle (slice 2, 2026-11-20).** `ux-notes.md` §3.9's
  double-click on a crop handle opening its entry chip is not built; the bar's four fields are the
  exact route. **Resolution:** the chip with the Crop bar's next polish pass.

## `library_list` duplicates the format guards of `devices_list` (`0116`, 2026-11-15)

`curvyo-document-core`'s `library_list` (ADR 0062 decision 2) repeats the private format-guard
helpers of `devices_list` — the bound document, the newer-format scan and the hex id check —
instead of sharing them: the plan's P7 kept `devices_list` untouched mid-story rather than
refactoring a module every group file reads. The copies can drift apart when either list's
guards change.

**Resolution:** the refactorer unifies the guards behind one private helper module of
`curvyo-document-core`, with the goldens of both lists as the behaviour proof.

## A frontend test that a centre-line drag sends one job is timing-dependent (older than `0135`, 2026-11-20)

`frontend/tests` `centreLineJobs` "a drag sends one job" can fail on a loaded machine: it waits on
wall time for the debounced job. **Resolution:** drive the debounce with a fake clock.

## The group glue holds every synced font's bytes in memory (`0116` slice 2, 2026-11-20)

The room's snapshot carries the blobs of switched-on fonts (the relay prunes the records a
snapshot covers, ADR 0062 decision 3), so `DeviceGroupGlue` keeps the bytes of every synced font
and licence file resident while the group is open: up to the 512 MiB library budget, held and
arriving bytes together (a blob no entry names makes room first). Typical libraries are tens of
MiB; a library near the budget costs about that much wasm heap, and at a snapshot upload about
three times that at the peak (the held bytes, the encoded snapshot, its parts and their sealed
copies: over 1.5 GiB of wasm memory), and every snapshot uploads all blobs again. The glue also
asks the page for bytes it lacks (`library_font_wants`); a snapshot waits for blobs still
arriving as parts (30 minutes at most per hash) and for the page's supply of bytes it holds (10
minutes at most per hash), never longer.

**A restart loses the transfer state.** What is still being sent or received (`assembling`,
`to_push`, `pending_acks`) lives in memory only. After a restart a half-received blob is lost and
a font switched on while offline never pushes its parts; the row then reads as transferred,
because nothing is owed any more. Only the next snapshot of a device that holds the bytes
repairs it (the page supplies them on the next start). Re-pushing the unacknowledged own blobs
on Online needs a persisted outbox of hashes.

**Resolution:** a streaming snapshot that reads each blob from the host while it is sealed, or a
relay-side blob store beside the snapshot (a protocol change, so an ADR).

## Fonts: a documented gap in the desktop's document bytes (`0116` slice 2, 2026-11-20)

`read_font_document` returns text only (the first 1 MiB), so licence and readme files travel as
UTF-8 text and a PDF document of a font folder does not travel. **Resolution:** a bytes command
for font documents beside `read_font_document`.

## Connector: waiting jobs live in RAM, 512 MB is the floor (`0132` slice 1, 2026-11-23)

The connector keeps every waiting job's text in memory next to the file in `jobs/`: up to 20 jobs
and 256 MiB of waiting texts plus the current job's 64 MiB, so about 320 MiB at most. A Pi with
512 MB of RAM runs, a Pi with less may not. **Resolution:** read a waiting job's text from `jobs/`
when it becomes current (the file is already there) and keep only its entry in memory. It needs
the controller to take a streamed text instead of an `Arc<str>`, so it waits for a real case.

## The jog's hold is paced by time, not by position (`0118` slice 2a, adrs J6, 2026-11-23)

A held jog writes increments of a tenth of a second and never queues more than about a quarter of a
second of motion, counted by the nominal feed. GRBL's acceleration makes the real motion lag the
nominal one, so the queue can hold a few millimetres more than the count says; the jog cancel
(`0x85`) flushes it, and a connector that dies leaves at most that queue. The travel clamp uses the
position of the last report and the end of the last written line, never a live position.

**Resolution:** accepted; a live position loop would need GRBL's `Bf:` and `MPos` in every report and
buys nothing the cancel does not already give.
Since `3q0n` S4-C7 (2026-12-14) the increments are written only right after a status report, which
a hold asks for every 100 ms, and every `$J=` line goes out right behind a `?` of its own, so a jog
GRBL ended by itself is seen standing short of the answered motion before the line starts it again.

## A feed hold whose stop stands while a jog line is on its way is missed (`3q0n` slice 4, S4-C7, 2026-12-14)

GRBL 1.1 answers a `!` (console, pendant, button) during a jog with the jog cancel: it decelerates
still reading `Jog`, flushes its planner and stands `Idle`, but keeps the `$J=` lines still in its
receive buffer and runs them. The connector sees the cancel by position, whatever the stop takes: a
planned block runs to its end or is flushed, so GRBL standing short of the summed `$J=` lines it
answered `ok` by more than 0.01 mm plus one step (`curvyo-connector-core` `stopped_short`) is a stop
from outside, and every `$J=` line is written right behind a `?`, so the report GRBL prints just
before it meets the line shows that stand. What remains: a stop that comes to a stand after GRBL
answered that `?` but before it parsed the line (the line's own transfer, about 2 ms of every
100 ms increment at 115200 baud) lets the line start a new jog. That jog runs like a normal hold;
its position and its timing differ from one only in the flushed motion that never comes, which shows
only when the hold stands, so it goes on under its client's keep-alives until the release, Stop or
the dead man. The virtual GRBL parses a line one to three steps after it arrives, so up to three of
ten moments per poll period fall into the window there (`jog_3q0n_s4_c7.rs` counts them).
**Resolution:** open; closing it needs a hold that never has a line in flight across a stop, for
example one long `$J=` per hold that the release cancels, which gives up the quarter-second bound of
a connector that dies (`0118` adrs J6): an architect's and the customer's call.

## "Homed since connect" is the connector's belief, not the machine's (`0118` slice 2a, J5, 2026-11-23)

The flag is set by the end of a `$H` and cleared by an alarm, a loss, a reconnect and a reset the
connector did not ask for. A machine whose steppers lost steps, or whose axes were moved by hand
with the motors released after homing, is still "homed", so the travel clamp trusts a position that
is no longer true; a controller without limit switches that reports `ok` to `$H` is trusted too.

**Resolution:** accepted; GRBL's own soft limits (`$20`) stay the last guard, as for any sender.

## `curvyo-editor-wasm` depends on `curvyo-laser-core` directly (observed in `0141`, 2026-11-23)

ADR 0034 §2 and the ADR 0011 note of 2026-11-02 list `editor-wasm → extension-core` only, but
`curvyo-editor-wasm/Cargo.toml` depends on `curvyo-laser-core`, and the session calls it in many
modules (settings, operations, job, fixtures, materials, library sync); ui-core calls it outside
`extensions.rs` as well. The `Extension` trait of ADR 0080 covers only the registry dispatch and
does not absorb these calls. **Resolution:** an ADR that either records the edge as accepted (the
laser is a compiled-in, trusted extension the session drives) or moves the calls behind ui-core;
trigger: a second manufacturing extension that needs the same session plumbing.

## Rails scroll and a single column on small screens (customer, 2026-11-23)

Adding the Generators tool to the More tools card (spec `0141`, Frage 327) makes the tool rails taller;
in the smallest window (560 px) column A already scrolls under the Tools card by an ad-hoc rule.
**Resolution:** rework the rails so that they scroll to fit any screen height, and on a small screen
show all rails as one column, below each other (customer, 2026-11-23: "simply there for now").
Trigger: the next card that grows, or the first report of a hidden tool on a small screen.

## Thread-local extension settings in `curvyo-ui-core` (observed in `0141`, 2026-11-23)

`curvyo-ui-core/src/extensions.rs` keeps the session's `ExtensionSettings` in a thread-local
(`set_active_extension_settings`, set by `Session::recording_unguarded`), read by
`group_transform::commit_group` for the resize of a generated object. This is ambient state in a
`*-core` crate (CLAUDE.md §6: callers pass everything in): a commit path not entered through the
session reads stale or default settings (everything enabled). **Resolution:** `commit_group` and its
eight callers take `&ExtensionSettings` (or it joins `ScaleModes`), and the thread-local goes.
Trigger: the next change to `commit_group`'s signature, or before `0099`'s instance arm lands.

## Generator UX review leftovers (observed in `0141`, 2026-11-23)

UX review of `0141` was fixed except for three deferred items (UX notes §9, §10, §13), all additive:
(1) one Generator block for several selected generated objects of one kind, with Mixed where values
differ and a typed value writing all; today a multi-selection shows no block; (2) the knob's hover
dimension look and the double-click entry chip of a knob; (3) step names read from the step's own fields
(`gk`, `gp`) so that the History tab shows "Gear: Teeth" after a reopen; today the kind-specific name
lives in the session's undo stack and a reopened file shows the label's fallback ("Change parameter").
**Resolution:** (1) a shared-value read over several objects in `instance.rs`; (2) the knob overlay and an
entry chip in the session; (3) the history row reads the step's fields in `curvyo-document-core`.
Trigger: the first customer report, or `0099`'s instance arm.

## Rounded: the Inkscape goldens are mostly hand-computed (`0145` slice 1, 2026-11-23)

The formula of `ring_rounded.rs` matches the one real Inkscape 1.4.4 save in the repo (the
`s_round` star of `curvyo-ui-core/tests/fixtures/svg/inkscape_shapes.svg`, q = 0.3, 5 points, Ratio
0.4: the handle lengths and tangents agree to 1e-5). The other values (q -1, -0.3, 1, 3 and the
hexagon) are hand-computed from `adrs.md` decision 1 (`rounded_0145.rs` in `curvyo-ui-core`,
marked provisional). **Resolution:** the customer exports them from Inkscape 1.4
(`adrs.md` decision 7); the issue is ISSUE-NEEDED.

## Rounded: what the first build leaves out (`0145` slice 1, 2026-11-23)

The minor ticks under Ctrl, the "Drag ghost" rendering of the looped shape during the drag
(the preview is the existing live outline), the double-click entry chip on the knob being checked
in a browser, and the centre handle yielding while the knob is merely hovered. **Resolution:** a
look at the demo decides which of them the customer wants.

## Rounded: criterion 12 is not met, and the 4 px rule of criterion 1 fails on dense stars (`0145` slice 1, 2026-11-23)

- **Criterion 12 (2 ms per pointer event, flatten included) is not met for the 1024-point star at
  q = 10.** Measured in the test profile (`curvyo-editor-wasm/tests/rounded_0145.rs`): the outline
  0.1 ms, a pointer event of the drag under 2 ms, flattening at the display tolerance of 0.25 px
  about 4 ms (55 000 segments), and the whole frame (`frame_draw_list`) of a drag about 54 ms. The
  5-point star at q = -10 is within the budget (frame 1.6 ms). The test bounds the flatten at
  10 ms and the frame at 500 ms and says so. **Resolution:** the architect and the customer decide
  (clip the outline to the view before flattening, or lower the point count the budget applies to).
- **Criterion 1 (a knob never within 4 px of another glyph at rest) fails for some stars.** The
  Rounded knob against the other glyphs, measured: 7 points at ratio 0.3 and 96 px (gap -6 px), 8
  points at ratio 0.7 (-0.2 px), 12 points at ratio 0.3 (-7 px); in the property test of
  `param_handles.rs` the Rounded knob is left out of the star case and `the_rounded_knob_keeps_four_pixels_on_regular_shapes`
  covers only 5 and 6 points at ratio 0.38 to 0.5 from 104 px (6 points at ratio 0.4 and 96 to 103 px: gap -5 px, the Curve knob 5 px from the Rounded knob). The Curve knob, placed after the
  Rounded knob, falls back to clearing the glyphs and the inner knob only when it cannot clear all
  of them, so it may sit within 4 px of the Rounded knob. Below 96 px and for dense stars (ratio
  below 0.2, many points) the same happens. **Resolution:** a look at the demo; the knobs could
  take a second ring of positions or the Curve knob could yield to Rounded.

## Randomized: criterion 30's flatten is not met at r = 10, q = 10 (`0145` slice 3, 2026-11-24)

The outline of a 1024-point star at `r = 10`, `q = 10` is recomputed in about 0.4 ms (test profile,
`curvyo-editor-wasm/tests/randomized_0145.rs`), within the 2 ms of criterion 30, and a 5-point star
at `r = -10`, `q = -10` flattens in 0.04 ms. Flattening the 1024-point star for the display at
0.25 px gives about 165 000 segments in about 8 ms: handles scaled by `1 + r*d4` (up to 6 times the
Rounded handle) make three times the segments of slice 1's 55 000, so the 2 ms for outline plus
flatten is not met, as for criterion 12 of slice 1 (same row above). In the release profile: outline 0.11 ms, flatten 4.4 ms, a drag event 6 µs, the frame 38 ms, so outline plus flatten
is about 4.5 ms against 2 ms. The test bounds the flatten at
10 ms, asserted in the release profile only. **Resolution:** the same decision as for criterion 12
(clip to the view before flattening, or lower the point count the budget applies to).

## The fake controller's frame ends by its line pace, not by its head (`0118` slice 2b, F6, 2026-11-23)

The fake controller finishes a frame when its lines have run at the set rate, while its head traces
the outline at the frame feed; the two timelines differ, so a fast fake line rate ends the frame
before the head arrived. The GRBL controller ends a frame only after the planner is idle.

**Resolution:** accepted; the fake serves tests and demos without a machine, and the simulator tests
cover the real order.
## Generator geometry uses bare `f64` millimetres (observed in `0147`, 2026-11-24)
`curvyo-generators-core` keeps the public edges typed (`Length`, `Point` in `SlitPattern`, `Band`,
`Window`, `Footprint::rounded_rect`), but the internal geometry (`Slot`, `Footprint` spans, `Hollow`,
`Sizes`, the layout pieces, `Contour` pieces) calculates in plain `f64` millimetres and radians, as the
gear and box code before it (CLAUDE.md §5: units are newtypes). **Resolution:** a `Mm` newtype (and an
`Angle`) used by `contour.rs`, `footprint.rs` and `wall*.rs` together, once a second path-based generator
(`0149`) shares them. Trigger: the first unit mix-up, or `0149`'s slice 1.

## Rounded on the ellipse: the look is the customer's call, no rectangle (`0145` slice 2, 2026-11-24)

The ellipse is drawn on the unit 4-ring E, S, W, N scaled by `rx`, `ry`; only `q_c = 0.3905`
gives today's ellipse, every other value is a diamond-to-flower family that the customer judges
at the demo. The rectangle keeps its corner radii (Frage 326, answered B). A rounded ellipse
exports as a path with the shadow (Inkscape has no live equivalent, so `d` is the outline) and
imports back live from the seventh shadow number. **Resolution:** none planned; a squircle would be its own
spec.

## A `NodeId` doubles as the target of one part (`0147` slice 3, 2026-11-26)

A part target `member.<node>#<part>` travels as a `NodeId` that carries the part key inline
(`NodeId::with_part`, ADR 0082 §10), so `OperationSnapshot.members` and `curvyo-laser-core`'s nearest
rule needed no change. Such an id names no tree node; every consumer that looks an id up in the tree
must use `NodeId::node()` first, and nothing in the type says so. **Resolution:** an owned `Target`
(node path or node plus part) through `OperationSnapshot.members` and the laser rule. Trigger: a second
kind of target that is not a tree node (a path box's `wall-<n>` is the same kind and does not count),
or a bug from an id with a part reaching a tree lookup.

## Parts row hover and part context menu (`0147` slice 3, 2026-11-26)

The Parts row of the Generator block does not highlight its part on the canvas on hover, and the
part has no context-menu entry for Detach or Attach (UX notes §9 lets slice 3 leave both out). **Resolution:** build them only if
the customer asks at the demo.


## `curve25519-dalek` 4.1.3 stays in the tree through `spake2` 0.4 (RUSTSEC-2026-0620, 2026-11-29)

[RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html): scalar multiplication in the
AVX-512 backend of `curve25519-dalek` can give wrong results; patched in 5.1.0 only. `curvyo-crypto-core`
and `ed25519-dalek` are on 5.1.0. `spake2` 0.4 (`curvyo-connector-io`, ADR 0035) requires
`curve25519-dalek` 4, which has no patched release. The 4.0 to 4.1.3 line selects that backend only when
built with a nightly compiler; `rust-toolchain.toml` pins stable, so the builds we ship do not contain it.
The advisory is on the `ignore` lists of `deny.toml` and `.github/workflows/audit.yml`.
**Resolution:** move to `spake2` 0.5 (on `curve25519-dalek` 5) when it is released, then remove both
ignore entries. Trigger: the `spake2` 0.5 release, or any move of the toolchain pin off stable.

## The stitch font catalogue's history grows with every full regeneration (ADR 0100, 2026-12-02)

The fork `curvyo/embroidery-fonts` keeps its converted fonts on the `catalogue` branch. Unchanged
folders keep byte-identical output. A converter bump that changes the bytes (`zip`, `flate2`,
`write-fonts`, the geometry) adds the whole catalogue to the history again: an estimated 100 to
250 MB compressed, measured at the first run. The fork's README reports the size (criterion 182);
nothing is capped (the customer's rule on sizes).
**Resolution:** squash the `catalogue` history (a force-push on a branch Curvyo reads), only with the
customer's approval. Trigger: the repository nears GitHub's recommended 1 GB.

## A read of the session renders the whole editor, and a frame tessellates the whole edited text (2026-12-06)

Every command ends in `syncFromSession`, which sets state in the editor's root hook, so React
renders the whole editor (20 to 45 ms of main thread in Chromium). For a typed key it runs as a
transition after the frame (`useText.afterInput`); every other command still waits for it. In
the session a typed key tessellates the whole edited text again and lays it out three to four
times (`docs/guides/editor-performance.md`, "Text input": 1.4 ms for 250 characters, 9 ms for
1 000 characters of a script face).
**Resolution:** take the editor's state apart so that a read renders only what changed (stores
per panel, as `lib/valueStore.ts` does for the drag readout); keep an edited text's layers per
line and its layout per edit state. Trigger: the next report of lag after a click or a key, or a
text of more than 1 000 characters in real use.


## Internationalised host names must be typed as punycode (a0)

The transport rule (`curvyo-sync-core::server_address`) treats an encrypted address with a host
outside ASCII (`wss://bücher.example`) as encrypted, and a plain one as refused, but
`normalize_server_address` reads no such host: the Server field and "Change address..." say "Not a
server address." and the maker types the `xn--` form (`xn--bcher-kva.example`). Criterion 127 does
not say either way; the rule must not depend on a lookup, and a punycode conversion needs a
dependency (`idna`) the slice did not justify.
**Resolution:** convert the host with `idna` in `normalize_server_address` once a maker reports it.
Trigger: the first report of an address with an umlaut that is refused.

## The CSP narrowing is confirmed on WebKitGTK only, and `[::1]` does not work there (a0)

**Confirmed 2026-12-09 on WebKitGTK 4.1 (Linux, Xvfb, stand-in page served with the app's `csp` and `devCsp` as a response header; the app itself was not launched):** `ws://192.168.1.20:*` and `ws://10.0.0.7:*` are blocked, `ws://127.0.0.1:*` and `ws://localhost:*` are allowed, and **`ws://[::1]:*` is blocked** (WebKitGTK does not match a bracketed IPv6 host source). So a local cloud reached as `ws://[::1]:8787` does not connect on the Linux desktop; `localhost` and `127.0.0.1` do. WebView2 and WKWebView are unconfirmed.

The desktop webview's `connect-src` allows plain `ws:` only to `localhost`, `127.0.0.1` and `[::1]`
(`curvyo-app/tauri.conf.json`, criterion 131, a second fence behind the client check and the source
guard `frontend/tests/noDirectWebSocket.test.ts`). Whether WebKitGTK, WebView2 and WKWebView honour a
wildcard port in a host source is not confirmed on any of them; a webview that does not would also
block the loopback sockets of a local cloud.
**Resolution:** on each webview open the inspector and run `new WebSocket('ws://192.168.1.20:8787')`
(blocked by the policy, a console line) and `new WebSocket('ws://127.0.0.1:8787')` (allowed, fails to
connect only if nothing listens); if one fails, drop the `connect-src` change and let criterion 131 be
carried by the source guard alone. Trigger: before the PR of a0 is accepted.

## Std float math under the CNC builders: `Vec2::length`, geometry-core's flatten, no guard (`0161` slices 13 and 14, CN52, 2026-12-09)

The Adaptive walk and the Plunge finish take their lengths from `libm` (`clearing::dist`) and their
directions from `libm` `sin` and `cos`, so a browser build should write the bytes of the native
goldens (CN52). Two upstream calls still use the platform's math: `Vec2::length` in
`curvyo-document-core/src/units.rs` (`f64::hypot`) and the arc flattening in
`curvyo-geometry-core/src/flatten.rs` (`f64::hypot`); the offsets and the flattened rings every
clearing starts from pass through them. Nothing stops new std `sin`, `cos`, `hypot` or `acos` calls
in `curvyo-cnc-core`. **Resolution:** `libm` in `Vec2::length` and flatten (re-blessing the goldens
whose bytes move), then a guard in cnc-core (a `clippy.toml` `disallowed-methods` list for the std
float functions, or a test that greps the crate's sources).

## A CNC session file over 500 lines (`0161` slices 13 and 14, 2026-12-09)

`curvyo-editor-wasm/src/session/cnc/effect.rs` (653 lines, 560 on main) is over the ~500 lines of
CLAUDE.md §5; slices 13 and 14 added the drawn plunge points and offset outline. `view_json.rs` was
split by responsibility in slice 15 (`view_text.rs`, `view_rows.rs`, `view_checks.rs`) and
`operation_options.rs` lost its writing to `operation_options_write.rs`. **Resolution:** split
`effect.rs` into the cut's build and its drawing when it is next touched.

## Bare `f64` depths in a Pocket pass's unit (`0161` slice 15, CN58, 2026-12-11)

`curvyo-cnc-core::PassUnit` holds `top_mm` and `bottom_mm` as bare `f64` against CLAUDE.md §5 (units
are newtypes): a unit's top is 0 or an Edge pass's corner (`depth - r_b`) and needs no range of its
own, and `Depth` starts at 0.1 mm. **Resolution:** a `DepthMm` newtype that admits 0 (or `Length`)
for both, when the units next change.

## An Adaptive Pocket rebuilds on the main thread (`0161` slice 13, criterion 146, 2026-12-09)

An edit of an Adaptive Pocket's numbers (Engagement, Leave, Offset, the tool) rebuilds its walk
on the next read of the page, on the browser's main thread: about 0.5 s native and 1.2 s in wasm
for a 100 x 100 mm pocket with a 6 mm tool (`frontend/tests/cncWasm.test.ts`), during which the
page does not answer. Edits that
Adaptive does not read keep the cached walk. **Resolution:** build Adaptive cuts in a worker (as the
OCR pool does) and draw the last cut until the new one arrives; trigger: a customer report of a
stall, or pockets larger than the budget's.

## Adaptive restarts retract instead of routing through cleared material (`0161` slice 13, CN54, 2026-12-09)

A restart of the Adaptive walk links to its start at depth only when the straight move stays in the
region and in cleared material; otherwise it retracts, rapids and plunges (about 300 restarts on
the 100 mm pocket, most of them retracts). A route through the cleared cells (a shortest path on the
`ClearedMap`) would keep the tool down and save the retracts' air time. **Resolution:** a path search
on the cleared cells for links within a few tool diameters, measured against the rapids it saves.

## Embroidery modules over 500 lines after `0160` slice 17 (2026-12-12)

The Lettering operation (`specs/0160-embroidery` slice 17) grew four files that were already over
the ~500 lines of CLAUDE.md §5: `curvyo-embroidery-core/src/plan.rs` (581 to 607: the per-run joins
and the not-a-text count), `item_runs.rs` (502 to 508), `operation_settings/mod.rs` (534 to 538,
the Trim field) and `curvyo-editor-wasm/src/session/embroidery/view_json.rs` (583 to 584; the
Lettering lines are in `lettering_job.rs`). **Resolution:** move `ItemStitches` and
`item_stitches` out of `plan.rs` into `item_stitches.rs`, and the checks of `view_json.rs` into
`checks.rs`, when each is next touched.

## Modules over 500 lines and functions over 60 lines after the heads and maintenance follow-ups (2026-12-12)

`specs/qg91-machine-heads` (add-ons, heads, watts) and `specs/zxzg-machine-maintenance` left these
files over the ~500 lines of CLAUDE.md §5: `curvyo-laser-core/src/machine_profile_copy.rs` (706;
`heads` and `active_head`), `machine_profile_file.rs` (609), `material_record_file.rs` (565),
`curvyo-connector-io/src/grbl/controller.rs` (648), `hub.rs` (611),
`curvyo-editor-wasm/src/session/machines/fields.rs` (650) and
`curvyo-connector-core/src/message.rs` (707; the six task messages). Two functions are over ~60
lines: `Hub::on_reply` in `curvyo-connector-io/src/hub/addons.rs` (63) and `lettering_runs` in
`curvyo-embroidery-core/src/lettering_outline.rs` (65). `operation_settings.rs` and
`curvyo-connector-io/src/server.rs` were split below the mark (`operation_settings_overrides.rs`,
`server_accept.rs`). **Resolution:** when each is next touched: the copy's heads reading and
writing into `machine_profile_heads.rs`; the message enum's payload types (`ControllerInfo`,
`ControllerSettings`, `Progress`, `ListEntry`) into their own module; each file's reader and writer
into two modules; `on_reply`'s pause branch into its own function; `lettering_runs`' per-glyph
split into its own function.

## Modules over 500 lines after 0022 (2026-12-09)

`curvyo-document-core/src/drawing_insert.rs` (524: the SVG import writer, 0022 added the thread link
registers and their format raise), `style_codec.rs` (503: the two thread keys and the drop on a colour
write), `styles.rs` (594: `edit_style_linked`), `document.rs` (2128, the format history comments and the
export view grew by the colour keys), `curvyo-ui-core/src/svg_export_parts.rs` (805: the thread attributes)
and `curvyo-editor-wasm/src/session/library_sync.rs` (601: the palette kind) were over the ~500 line mark
before 0022 or reach it only through a few lines of it; each holds one responsibility that a split
would only cut in the middle (the import writer's two passes, the style key table and its codec, the
document root). The slice put its own new code in new modules (`thread_link.rs`, `thread_uses.rs`,
`project_colours.rs`, `palette_*.rs`, `colour_*.rs`).
**Resolution:** split `drawing_insert.rs` into the node writer and the registers writer, `style_codec.rs`
into reads and writes, and move the format history of `document.rs` to its own module, in a refactor
PR with no behaviour change. Trigger: the next feature that adds to one of them.

## The fake Avahi test bus exists twice (yccg-cloud a3)

`curvyo-connector-io/tests/common/dbus_bus.rs` and `curvyo-sync-server/tests/support/dbus_bus.rs` are
the same 465 lines (a private `dbus-daemon` and a fake Avahi on it), the server's with the `mdns`
feature gate removed and the same hard-coded service type in its browse signals. A third copy was not
made for the cloud finder's browse (`curvyo-app/src/cloud_discover.rs` is tested with `Event`s).
**Resolution:** one shared test helper (a dev-only module included by `#[path]`, or a test-support
crate with an ADR) that takes the service type; the browse of the cloud list then gets a bus test.
Trigger: the next change to either copy.

## The height map's visit cap is not measured in a release build (`aavx` slice 1, PV4, 2026-12-13)

`VISIT_CAP` in `curvyo-cnc-core/src/height_map/cell_rule.rs` (47 million cell visits per full map
build) should come from the reference build in a release build, as PV4 names. It was measured in a
test build only (27 million visits per second, which would give 32 million); a release run of
`aavx_c16_the_finer_map_builds_within_its_budget` did not get to the test (2026-12-13: the workspace
release build stops at `curvyo-app`). 47 million is kept, a **Proposal**, so no page gets a cell
coarser than the 0.25 mm of `0161` criterion 115's job. **Resolution:** measure VISIT_CAP in
release (`cargo nextest run --release --workspace -E 'test(aavx_c16)'` once the release build
passes, or that test's crates alone) and set the cap from it.

## Bare `f64` lengths in the height map's own API (`aavx` slice 1, review 8, 2026-12-13)

`Grid::with_stock` takes `Length` since the review; the rest of `curvyo-cnc-core/src/height_map`
(`Grid::over`, `Grid::for_area`, `CellZ::mm`, `swept_mm2`, `choose_cell`, the segment points) still
passes millimetres as `f64`, the precedent `0161` slice 9 set for the map's inner loops (CN44).
**Resolution:** move the map's public constructors to `Length` and `Area`, keeping `f64` inside the
sweep, in a refactor PR with no behaviour change. Trigger: the next public function the map gets.

## Modules over 500 lines after the CNC stock and 3D preview (`5mrn`, `aavx`, 2026-12-13)

`curvyo-document-core/src/path_model.rs` (575: the `NodeId` text form joined the path model),
`curvyo-editor-wasm/src/session/operations/index.rs` (560: the stock leaves the leaf index) and
`curvyo-ui-core/src/step_scope.rs` (605: four step labels) grew past the ~500 line mark by a few lines
each; each holds one responsibility a split would cut in the middle. The review fixes grew
`curvyo-cnc-core/src/checks.rs` to 591 (its tests are half of it; the arc's chords joined the stock
check) and the session's `cnc/stock_tests.rs` to 588 (tests only); `curvyo-ui-core/src/select_tool.rs`
was over the mark before (3,138 now, the outline-only press). `height_map/grid.rs` was split (the map
moved to `height_map/map.rs`). **Resolution:** move `NodeId` and its text form to its own
module, the index's group walk to its own module, the step scope's label table to its own module,
the stock check of `checks.rs` and its tests to `stock_checks.rs`, and the stock session tests into
two files by criterion, in a refactor PR with no behaviour change. Trigger: the next feature that adds to one of them.

## Machines tab list scroll cutoff (qg91 UX review, finding 3)
The Machines tab's list is cut off at the bottom by the scroll area when the last section is open; pre-existing, not from `qg91`. Trigger: the next change to the Machines tab layout.

## My devices and documents outside their workspace show no deleted, full or cannot-store state (`yccg-cloud` PR a4)

A workspace the server deleted, filled or could not store shows its state and the alerts only in the
Share tab of the workspace that is open (`specs/yccg-cloud/ux-notes.md` 7.1, 7.2, 7.4). The My devices
block has no deleted, full or cannot-store line for a background workspace, and a document opened
outside its workspace shows no alert in its own session. A background runner that is refused `deleted`
is written off in the devices list (architect review R2), so no device dials the room again, but the
person is not told in My devices. **Narrowed (b2b UX fixes, 2026-12-14):** the deleted state of the
device group's own room is now in My devices (alert with OK, state word on the rows, and the group is let go after OK);
what is still missing are the deleted, full and cannot-store lines for a *background workspace* in My devices and the
alert in a document's own session. **Resolution:** the lines of ux-notes 7.1, 7.2 and 7.4 for background workspaces in the My
devices block and the alert in a document's own session. Owner: the PO decides whether criterion 12's
wording needs it before the customer demo.

## The device group's own room cannot be deleted from the server (`yccg-cloud` PR a4)

"Delete from server" is offered for a shared workspace only. The room of the device group (the list
of devices and the library) can be deleted with the operator's `admin delete-room`, but no device
has a button for it. **Resolution:** a story that decides what deleting the group's room means for its devices (a
new feature, so the customer decides); until then the operator's command is the only way.
**Narrowed (b2b UX fixes, 2026-12-14):** what the *devices* of a deleted group room show is built (an account deletion deletes
the group's room, and every device says so and lets go of the group). Still open: a device cannot delete its own group's room
without deleting the account.

## `admin delete-account`'s dry run lists every room of the account in one reply (`yccg-cloud` b2b UX fixes)

`admin accounts` and `admin rooms` are paged (`admin_wire_pages.rs`), but `account-rooms` is not: it lists all rooms of one account
in one reply of at most 1 MiB (about 250 bytes a room, more with the names of other accounts that share it), so an account of several thousand
rooms makes the dry run answer "did not answer as expected". The deletion itself (`--confirm`) is not affected. **Resolution:** page `account-rooms` the same way, or
cap its table at the 10 largest as the browser's table does. Trigger: an account with more than a few thousand rooms, or the next change to the dry run.

## A device's workspace refusal `account-disabled` does not say whose account is meant (`yccg-cloud` b2b UX fixes)

The relay sends the same reason (`account-disabled`, reason 11) when the device's **own** account is disabled or being deleted and
when the **room's** account is disabled, and every link and group connection is its own relay session that sees only its own refusal.
So a device of an account that is being deleted, in a workspace of **another** account, reads "<name> is closed on this cloud: the
account it belongs to is disabled. Your copy stays here." (`cloud_access_text::account_disabled`): true of the room's account in
the plain case, wrong in this one. The device cannot tell the two apart without either a new reason code (a protocol change) or
joining the group session's state to the workspace line, which is a guess whenever both accounts are affected. What the person sees:
that sentence on the workspace, for as long as the deletion runs, and for as long as a failed deletion stays `deleting`, which can be
hours until the operator runs `delete-account` again; the group's own state ("Deleted on the server" with the alert) is right next to it.
The browser cannot reach it (workspaces are made in the desktop app). **Resolution:** a reason for "your own account is the
problem" (ADR 17n3 decision on refusal reasons; architect first), then "<name> is closed for your devices: their account is
disabled. Your copy stays here." Trigger: the next change to the refusal reasons, or a customer who shares workspaces across accounts.

## `acceptance_0097_tester::a_leaver_whose_leave_was_lost_can_be_added_back` depends on the simulator's random latency schedule (`yccg-cloud` PR a4)

The test asserts on a state device A reaches by chance in a 20 ms window. PR a4 gave `Usage` a fixed
latency in `curvyo-sync-core/tests/support/sim.rs` so that the old seeds keep their schedules. It is
not a product race as far as the code shows (keyring entries and their `Pong` ordering are
unchanged), but the test is hidden behind a seed and so it is written down. **Resolution:** the
tester makes the test wait for the state it asserts (or drives it deterministically), and the
`Usage` special case in `tests/support/sim.rs` goes. Trigger: the next change to the simulator's
latencies.



## b2a: controls that make a room are not greyed after the cloud refused one

`specs/yccg-cloud/ux-notes.md` 15.3 asks that, after the first `login-required` refusal of a new room (Share, Sync to my devices
for a new workspace, Add a device without a group), those controls grey with the reason "This cloud requires a login." until the
device is linked. PR b2a shows the refusal itself (the alert `This cloud requires a login to add rooms. ...` under the Share and
the switch, the state word and line of My devices), and the Rust text `REQUIRES_LOGIN_REASON` is built, but no control greys. A
press after the refusal asks the cloud again and is refused again, harmlessly. Fix: remember the refusal per server address in
memory (`useWorkspaceSync` and `useDevices`) and grey the three controls through the reason pattern of the Invite person button.

## b2a: `/api` has no per-source rate limit

`GET /api/me` and `POST /api/ticket` with any cookie reach the accounts task, whose inbox holds 1,024 messages; a flood from one
source keeps it full, so sign-ins and ticket requests answer 503 `busy` while it lasts (the relay and the devices of a linked group
do not wait on it). Today the operator rate-limits `/api` at the reverse proxy (`docs/guides/cloud-accounts.md`, "Busy cloud"). Fix: a
per-source budget in `curvyo-sync-server` for the routes that reach the task, like the relay's limits against strangers.

## Sign out everywhere does not close the account's ticketed relay connections

A relay connection keeps the account of the ticket it was opened with until it closes. Sign out and Sign out everywhere end the session
and close no relay connection, so a `Link` sent on such a connection is still accepted, and a device of an unlinked group keeps syncing
until its next reconnection (UX review of b2a, S3 and N6). Only `admin disable` and an account deletion close them (`put_gate`).
Resolution: the accounts task tells the hub to close the account's ticketed connections when its sessions end (as `put_gate` does for a
disable), and the page asks `/api/me` again.

## b2b: the accounts table's window ignores the height of an open details row

Above 200 accounts the table draws only the rows in view, with spacer rows of `rowHeight` per hidden row. The open account's details row
is taller than a row and is not part of that sum, so the scroll position can jump by the height of the details when it is open and the
person scrolls. Fix when it is seen to matter: add the measured details height to the spacer after the open row.

## b2b: the admin tab's fresh sign-in offers one provider

ux-notes 15.7 asks for "one outline button per provider"; the signed-in `/api/me` lists none, and signing in with another provider
would be another account, so the page offers the session's own. If a cloud ever lets one person hold accounts at two providers
under one admin, `/api/me` has to list them.

## b2b: an account deletion runs on the accounts task, and `/api` has no per-source budget

A deletion (`accounts_delete.rs`) runs synchronously on the accounts task: one hub round trip and one tombstone per room. Every
`/api` call (tickets, `/api/me`, sign-in callbacks) waits behind it, and a full inbox (`ACCOUNTS_INBOX` = 1,024) answers 503 or
`#signin=incomplete` while it lasts. The hub and the relay never wait on the task. The known gap of `/api` without a per-source budget
("b2a: `/api` has no per-source rate limit") makes the same wait possible by flooding. Fine for b2b (deleting is rare, an operator
act or one person's own); fix with the per-source budget, or by running the room steps of a deletion off the task.

## A desktop sign-in link can be replayed by another user of a shared computer (`yccg-cloud` b3, ADR k68q note 2026-12-15, 2026-12-15)

The desktop's sign-in opens `https://<cloud>/api/oidc/start?provider=..&app=<port>&state=..&challenge=..` in the system browser. On
Linux that address is in the argument list of the program that opens the browser, so another user of the same computer can read the
port, the `state` and the challenge. He cannot redeem the app's own code (the verifier lives only in the app's memory, PKCE), bind the
app's port or obtain admin rights (an app session never has any), but he can lure the person into opening a start address he made
with **his own** challenge and port: where the provider signs the person in silently, the one-time code goes to his port and he gets
an app session of that person, for up to 30 days. The session shows as "Desktop app" in the person's Sessions list and ends with
Sign out there or Sign out everywhere; it can read the account, fetch tickets, link and list sessions, but not administer or delete
the account. Not stopped by the code because a desktop cannot tell that a start address is its own once it is out of the app's
process. **Resolution:** none planned for a single-user computer, which is the case this app is made for; where a computer is
shared, sign out at the provider and use a browser profile of your own. A future fix would pass the
challenge to the browser through a one-time local page instead of an address.

## b3: the desktop's "Your sign-in has ended." depends on the host's memory

The host marks a cloud's session as ended when the cloud answered 401, and the mark lives in memory only: after a restart the block shows
the signed-out state without that line (the per-browser flag `curvyo.cloud-signed-in` of the web view still tells a connection that
this device had a session, so "Sign in again" works for a group that is not linked). ux-notes 16.3 says the flag is the deleted
record; the key store cannot keep a deleted record, so a durable mark would be a file of its own. Not built: the line is a courtesy.

## b3: sign-out offline, one connection at a time, size of `route`

- **Sign-out offline** (architect review S1): a desktop deletes its bearer only after the cloud answered, so an offline person cannot drop it locally (guide: "Sign out needs the cloud"). A "Forget on this computer" button next to the `offline` alert would, if people ask.
- **The listener holds one connection at a time, 5 s each** (S7): any local process can hold it and make the browser's request wait (denial only, in the threat rows of the security document). A shorter `READ_LIMIT` (2 s) is possible if that is seen.
- **`curvyo-sync-server/src/api.rs` `route` is 91 lines** (S4, 67 in b2b): a flat `match` over the routes, one line each; split by prefix (browser, bearer, admin) when the next route is added.
- **A Cancel that comes during the redeem waits for it** (S6): `cancel_sign_in` holds the sign-in lock while it joins the sign-in's thread, which may be in the 10 s redeem; a poll of the progress waits meanwhile. Nothing is kept after the Cancel (the bearer is not stored once the flag is set), so only the wait remains.

## b3: the opener's own device name, the alert after Sign out

- **The pairing opener never stores its own name** (UX third pass, older than b3; the cause found and fixed for new groups in
  the b4a third UX pass): the device that opened a pairing created its group and added the peer before the first
  connection, and at `Online` the pending add ran before the own name, so the name waited for an entry nobody writes.
  `went_online` now writes the own name first (`the_opener_stores_its_own_name_when_it_adds_a_device_before_it_was_online`).
  A group created before that change keeps its missing name ("A device", and "A device this device" after a restart);
  a creator with no list entry could write it after a resume (the genesis author), which needs the page to pass the
  device name on a resume.
- **The group alert leaves for about 0.28 s after a voluntary Sign out and returns** (seen once, +1636 to +1918 ms): a screen reader may announce it twice. The cause is not found in code (the access state is cleared by the revive and set again by the next refusal); a steady alert needs the revive to keep the last access state until the new one is known.
- **A signed-in desktop can see the group's sign-in alert for about 0.4 s** (UX fourth pass, one run of three): when a dial without a ticket is refused before the Server row turns Connected, the session answer ends the hiding while the group still holds the refusal, until the ticket dial is admitted; a screen reader announces the alert once. Fix: keep the alert hidden while the desktop is signed in and the group is `login-required`, until the next dial result.
- **The ticket dial after a late session answer waits for the group's own reconnect delay** (UX fourth pass: 2.2 s and 5 s after `/api/me`): when the session turns signed in and the group was not refused, nothing dials at once.
- **When a voluntary Sign out returns an unlinked desktop group to "Login required" is not fixed**: seen 0.4 s and 1.6 s after Sign out (second and third UX pass) and not within 15 s (fourth pass); `ux-notes.md` 16.6 says so. Decide with "Sign out everywhere does not close the account's ticketed relay connections".

## b4a: what the UX fixes leave (`yccg-cloud` b4a UX fixes, 2026-12-16)

- **A backup read's socket without a close frame** (UX review b4a Major 5): 84 of about 100 wrong-code reads in
  Chromium sent no close frame and stayed open until the proxy cut them. Reading the code found no path that skips
  the close; `runPort` now closes the socket before it calls the port and survives a port that throws. Repeat the 100
  wrong codes in a browser and count the open sockets; if they stay, the server should also drop a backup connection
  some seconds after its answer.
- **Backspace right after a hyphen of the code field** deletes nothing visible: the regroup puts the hyphen back
  (`recovery_code_text::regroup`). A deletion of only a separator should delete the character before it.
- **"Sign in and delete" ignores a press that follows the last typed character within 400 ms** (UX third pass, N5):
  the typed-name confirm's guard (`TYPED_GUARD_MS`, ux-notes 15.8) counts from the moment the field matched and gives
  no sign that it swallowed the press; a quick typist may press twice. A short busy look on the swallowed press, or a
  guard that starts at the last keystroke only for Enter, would answer it; not changed in the b4a fixes.
- **b4a: secret identity entropy and a public identity share one parameter name and one JavaScript type at the wasm boundary** (architect follow-up 2, 2026-12-16): a code restore once passed the secret where the public key was meant (found by the UX run before any release, fixed in `RecoveryRestoreGlue::new`). Rename to `identity_entropy` and `peer_identity` and give the page branded TypeScript types; a Rust newtype cannot cross wasm-bindgen.
- **b4a: what the fourth UX pass leaves** (`yccg-cloud` b4a UX fixes, fourth pass, 2026-12-16, run `b4/ux4`):
  (m8) a cut-off restore shows "<name> was added to your devices." for ~1.5 s on the restoring browser once the network is
  back (BR6, an existing device): the cut keeps `learned` false only until the first `Online`, and the second catch-up
  after the cut finds the earlier members again; (m10) "Not connected" ~0.2 s after a passkey restore and a pairing join
  (N6's quiet rule covers the code restore only); (m11) the Recovery code row in Participants carries the maker's "AD"
  avatar.
- **Observed in the b4a fourth pass, probably not from this story**: offline browsers stay drawn "Browser, Online" on others
  for minutes (BR1 network off; A closed shown "navi Online" on BR2); after the desktop's restart every browser, also Pixel
  BR1 (named Ada), is its own "A device, Admin, 1 device" in Participants; Leave on the last device ends with the alert "You
  were removed from this workspace." at +4.1 s.
- **b4a: another maker sees a recovery code as one more unnamed admin** (UX fifth pass M8, 2026-12-16, run `b4/ux5`; decided so in the architect's b4 pass): in a shared workspace where the code's owner is an admin, the other maker's devices show the code as "A device · Admin, offline" and count it ("Shared, 4 people" instead of 3) while the code exists; the owner's own devices read "Recovery code" and do not count it, because only they can read the owner's sealed devices list. A marker every member of the room can read needs a keyring entry field (format and relay admission change), to decide together with the narrower role of the entry "The recovery member is a group admin". Same family, seen in b4b UX pass 5 (minor 3, 2026-12-17): a desktop whose workspaces hold only my own devices reads "Shared, 3 people", then "Shared, 4 people" after browsers restored by a recovery code, while the File tab says "Synced, 4 devices": a restored browser that has no name yet shows as a person ("A device · Admin · 1 device"), and the notice "A device is now an admin" appears. The header subject is `share_subject(shared, counted)` (`sync_view.rs`, devices without codes); it should use the `syncedHeader` rule when every participant is one of my own devices. Not a b4b story; no code yet.
- **b4a: small notice limits of the fifth UX pass**: after a long offline time a browser reads "Not connected" for about 11 s until the device group's back-off dials (the "added" notices follow then); two devices with the same default name give two identical "Chrome on Linux was added" lines.

## The setup assistant has gaps in its first version (`3q0n` slice 1b)

- **Homing numbers are not in the reviewed table.** `$24`, `$25` and `$27` (250 / 500 / 1000 mm/min seek, 10 / 25 / 100 feed, 1 / 2 / 5 mm pull-off) are the architect's cautious **(Proposal)** around GRBL's defaults, one set for every class; the customer reviews them with the table (S5) before slice 1b is accepted.
- **Rows the table lacks** (laser rack and ball screw, a moving bed on a mill, an unknown kinematics on a laser) take the nearest lower class; see `specs/3q0n-machine-setup-and-jog/plan.md`, decision 2.
- **Locked rows** ("locked, not changed", S1b-C11) are built with slice 2.
- **CoreXY firmware** cannot be told from plain GRBL (the connector reports `GRBL` for both), so the CoreXY note is shown for every CoreXY answer.
- **No Read in the Set up tab.** The summary compares with the last read of the Settings tab; before a read it shows "—" and Write says "Not read yet".
- **Picture cards** of UX 2.2 are text cards without the line drawings.
**Resolution:** slice 2 (locks), a controller identify that names grblHAL, and the customer's review of the numbers.


## Locks have gaps in their first version (`3q0n` slice 2)

- **A reset of one machine** (S2-C10, second half: it removes only its locks) does not exist; locks are kept per machine since `specs/0177`, and a machine that is removed takes its own with it.
- **Foreground mode** holds locks in memory only; they end with the program.
- **The test-run level and calibration** do not exist yet; they will send `WriteSettings` and meet the same check in the hub (S2-C3, S2-C12 name them), their own tests come with slices 4b and 11.
- **"Local" is the peer address**, loopback or the host's own address, and the client kind is `Hello.software`; a tunnel on the host or a program that says `curvyoctl` passes (ADR xw54, documented in `docs/guides/connector-settings.md`). A local Unix socket would be stronger and is not built.
- **Lock a row the table does not list:** `lock <key>` accepts any `$` key, even one the controller never printed; `locks` shows it, "n of m" counts it in n only.
- **An older app** cannot read `GetConfig` from a connector that has locks (`deny_unknown_fields`, format 5), as with format 4's add-ons.
**Resolution:** `specs/0177` (per machine), slices 4b and 11 (their writers).

## Program lines have gaps in their first version (`3q0n` slice 3)

- **Header and footer only.** Decimal digits, arc accuracy and a separate start-up line stay the fixed rules of each dialect (ADR hg07 decision 5); a start-up line is the first header line. Added when the customer asks.
- **The lines follow the page's copy.** A page keeps the lines it was made with until its "Update machine" offer is taken, as with every other machine field.
- **No analysis of what the lines do.** A typed `G91`, `G20` or a motion in a header can spoil a job; the field only warns (modal words, line length, ASCII, unknown `{name}`), and the output check does not read the lines.
- **Names are a closed list.** Laser `{s_max}`; CNC `{tool}` and `{rpm}` of the first run (the start speed). Per-run or per-operation values in a footer need a later story.
- **A built-in machine shows the lines read-only.** Its record cannot be edited; duplicate it to type lines.
- **Lines the connector refuses.** A `$` command and `!`, `~`, `?` in a line are only warned about; an exported file with such a line, run through another sender, is outside the connector's owner and lock rules.
- **Cut notice in the CNC edit.** The panel limits a paste itself (`machine_program_limit_json`); the CNC record edit does not return the "At most 50 lines." notice that a laser edit returns.

## Jog tab: typed jog and the Machine pane (`3q0n` slice 4, ADR 3yy1, 2026-12-14)

(1) The pad's enabling per state stays `lib/machineControls.ts` `jogCause`, which the old footer
pad used and `0118`/`0161` test; ADR 3yy1 and S4-C12 name the editor-wasm session
(`session/machine_pane/jog.rs`) for "the pad's enabling per role and state". The session has the
role (a member gets no Jog tab), the Z column and the typed values; moving the state table there
needs the tests of `0118` criteria 8 to 14 to move with it. (2) The Operations Jog button's key
press does not put the focus on the cross's current arrow (UX 0.6, 6.1): `SymbolButton` gives its
press no event, so the focus stays on the toolbar button. (3) Step and Speed on an older connector
are greyed by a disabled `fieldset` with the cause as `title` and a line; the bar rule (a greyed
field that stays a Tab stop) needs a `disabled` look on `EntryField`. (4) A typed jog is tried
once on an older connector: the first press is answered `UnknownType` and sends nothing, then the
two fields are greyed (the strip works as before); the connector's version is not asked first.

## Points on the Jog tab (`3q0n` slice 4c, ADR sznq, 2026-12-14)

(1) **Lock keys are `SettingKey`s, not a `LockKey` type** (ADR sznq decision 3): `SettingKey` parses
`G28`, `G30`, `G54` to `G59`, `G92` and `active-system` too, and `check_rows` refuses a point key in a
`WriteSettings`; a second key type would have touched every lock call site for no new rule. (2) **Zero
X Y and Zero Z do not look at locks:** the connector writes the active system after its own `$G`
read, so a lock on `G54` blocks Set work zero here but not the pad's Zero; the spec leaves this open.
(3) **The legs are `$J=G90 G53 G21 ...`**, not the spec's `$J=G53 ...`: `G90` keeps a machine that
was left in `G91` from reading the absolute target as relative. (4) **The grid is not one Tab stop with
arrow keys** (UX 7.12): every action cell is a Tab stop; Up, Down, Left, Right, Home, End, F2 on a
row and the Enter on an armed row are not built (double-click renames). The typed numbers are plain
fields, not `EntryField`. (5) **"Outside the travel" greys nothing:** the session refuses the press
with the words in the failure line, since the travel of the last Settings read may be older than the
move. (6) **The Settings read, not `$#`, supplies the rates and the travel** the legs use; with no
Settings read the legs go at 3,000 mm/min (the controller caps them) and the travel is not checked
by the session (the connector checks it homed). (7) **Own points are not synced by the record's own
merge:** they are a key of the machine profile record (format 14 laser, 17 CNC) and travel with
it, so two machines that changed them offline keep the newer record whole. (8) **A path needs the
head's machine position**: without a status that carries `MPos` or a seen `WCO` the connector answers
"The head's position is not known yet" and sends nothing. (9) `curvyoctl points go` computes with the
rates of `$110` to `$112` and no top of the Z travel (`top: None`), so a Change height above Z = 0
reaches the connector's check instead of being capped by `curvyoctl`.
(10) **Point locks are listed with the `$` locks but not counted:** `curvyoctl settings locks` prints a
line per lock, point keys included, and "n of m locked" counts the `$` keys only; the Settings tab's
"n locked at the connector" does the same. (11) **Modules over 500 lines grew:** `message.rs` (773 to
811), `hub.rs` (644 to 657) and `grbl/jog.rs` (526 to 538) were over the limit before slice 4c; the
points code itself is in new files. (12) **`Zero refused` words are a status detail:** a Zero X Y or
Zero Z without a `$G` answer says "Active system not known." in the status (until the next state
change) and on the terminal; the pad shows it through the state line only.

## Test run in the assistant (`3q0n` slice 4b, ADR k08s, 2026-12-14)

(1) **S4b-C12 is not covered: the machine simulator is not integrated.** `curvyo/machine-simulations`
(SIM-M1 to M4: a lost-steps model, a mirrored axis, a loud/rough indicator) is not wired into this
repo, and no dependency was added. What is covered instead: the connector side on the virtual GRBL
(`curvyo-connector-io/tests/test_run_3q0n_s4b.rs`: the pattern's `$J=` bytes, `M5` first, one cancel on
Stop, nothing pending), the state machine and the session with scripted answers (the Return check "No"
acts as Slower and ends at the previous level, a scripted Keep, the direction check proposing `$3`).
The end-to-end run with the simulator's `lost_steps` event is open until the simulator is integrated.
(2) **The dots after Keep are a display baseline, not an edit:** the rows a run kept differ from the
values before it (`baseline` of the Settings model), Write sends nothing for them, and a revert makes
the old value an ordinary changed row. The baseline is session state and goes with a new run, a
Stop, a restore or a change of the answers.
(3) **The signature of `levels` differs from ADR k08s:** it takes the machine's kind and answers, not
one `ClassRow`, because the class differs per axis (drive, frame, moving bed); `Confirm` carries a
tick state (`Confirm(CheckLine, bool)`) because a checkbox clears. A new run is refused while the
controller still holds a level the run wrote (Restore previous values first).
(4) **The jog cancel is repeated** until GRBL stands (ADR 3yy1), so a Stop on a long pattern sends
`0x85` more than once; S4b-C13 asks for no pending motion, which the test checks, not for exactly one byte.
(5) **A path started right after the test moved the simulator's head** was ended by the jog's end
check ("Jog stopped by the controller") because the controller had not sampled the new place yet; the
helper now waits for a report at the head's place first. In the app the head never moves without a
report, so this is a test artefact, not a controller fault.

## Slice 5 of `3q0n`: the gamepad path is unverified (2026-12-14)

The keyboard part of the Devices group is complete. The gamepad part (`frontend/src/lib/jogDeviceDriver.ts`,
`curvyo-connector-core` `jog_gamepad`) is built against the standard `navigator.getGamepads()` snapshot and
tested only with injected snapshots. It has **not** been run with a real gamepad, and the spike that ADR w7dv and
the spec require (does the Gamepad API work in the Tauri web view, WebKitGTK on Linux with `libmanette`?) has
**not** been done: no gamepad was attached. Until a spike shows it, "gamepad works on Linux" is a claim without a
check. If the API is missing, the Devices row says "No gamepad support in this window" and slice 6 is the route.
Also open: the idle and blur disarm of a gamepad were only tested with the injected clock and events, never with a
frame loop in a real window; `StepNext` cycles the strip without a visible cue other than the strip itself.

## Slice 6 of `3q0n`: the jog device at the connector (2026-12-14)

(1) **The aarch64 QEMU guest of S6-C9 is not built.** `.github/workflows/ci.yml` has the nightly job
`connector-pi (nightly)`, which cross-builds `curvyo-connector-server` and its hooks for
`aarch64-unknown-linux-gnu` (rustup target, `gcc-aarch64-linux-gnu`, no workspace dependency); that cross
build has **not** been run here, and `nusb`'s and the other crates' behaviour on aarch64 is untested.
Missing and unverified, with nothing invented: a pinned Debian arm64 cloud image (URL and SHA-256), booting it
under `qemu-system-aarch64 -M virt` with KVM-less emulation in the job's time, installing the unit with the
`DeviceAllow=char-input r` drop-in, running `scripts/uinput_replay.py` inside the guest as root, and a TCP
route from the guest to the virtual GRBL on the host. Until it exists, "rights, device path and start-up on the Pi
image" are claims without a check.
(2) **The uinput test has never run.** `/dev/uinput` is not writable on the development machine, so
`input_hook_uinput_nightly.rs` skips itself with a message there and `scripts/uinput_replay.py` has been checked
only for syntax and its ioctl numbers by hand. The nightly step that opens `/dev/uinput` and `event*` to the
runner user (`ci.yml`) is a guess about GitHub's runner image; the test skips, not fails, where it does not work
(the brief overrides ADR 2sak, which says fail).
(3) **The hook has not run on a real dial, gamepad or Pi.** The FIFO test proves the decoding, the mapping, the
arm and the cancel on the host's layout; the 32-bit record (16 bytes) is table-tested only, never read from a
real 32-bit device. `ENODEV` on unplug is assumed to arrive as a failed `read_exact`; the FIFO test's end of
file stands in for it.
(4) **A hook call that times out takes its process group with it** (`hooks::kill_group`, with a test), and the
`slow` fixture ends when its folder is gone; before, the `/bin/sh` scripts of `hooks_qg91.rs` and
`hub_addons_qg91.rs` outlived the test process when it ended during a call. Nothing else in the repository was
checked for leaked children.
(5) **The hook's connection is looked at every 100 ms** (a socket read blocks up to 50 ms when idle), so a dial
turned faster than that waits for the next look to learn it was armed; events are handled at once. Held jogs are
kept alive every 100 ms against the dead man's 300 ms.
(6) **A hook that fails to start** (not installed any more, no token minted) waits 1, 2, 4 ... 60 s and says
nothing in the journal; only the missing `jog-armed` effect shows it.
(7) **`jog arm` works with no `[[inputs]]` configured** (the arm is connector state; the Jog tab then says
"Armed (hook)" and nothing can use it). Harmless, not gated.
(8) **`clients.json` gains an optional `hook` field without a format bump.** A connector from before this slice
reads such a file as damaged (unknown field), not as "written by a newer version"; downgrading with a hook
configured needs `curvyoctl hook remove` first. A role change of the hook's client is a hand edit of
`clients.json` (no command exists), and a live hook session keeps its old role until it reconnects.
(9) **The aarch64 cross build** has not been tried (the target is not installed here). `serialport` is built
without its default features, so no arm64 `libudev` should be needed, but that is read from `Cargo.toml`, not run.
(10) **The arm ends** also for a waiting start, Home, frame or point at the machine (`AwaitingLocalStart`) and for
any controller state word (Door, Check, Sleep, Hold), not only at a job start, Hold and Alarm; the tool change's
hold keeps it (the app's devices jog there too).

## Machine setup and jog, slice 7: tool change, manual scenarios and the guide (`specs/3q0n`)

(1) **Not covered: simulator not integrated (S7-C22).** The SIM part (SIM-T1 and SIM-T3 repeating
scenarios B to D on grblHAL) waits for the ADR `simulator-integration`; slice 7 is verified on the
virtual GRBL alone (`curvyo-connector-io/tests/tool_change_3q0n_s7.rs`).
(2) **Set up steps (S7-C24, S7-C25, `ux-notes.md` 11.10) built without the jog pad.** Tool change, Change position and
Plate, Sensor or Plate on the workpiece are in the Set up tab after Test runs, written once into the machine record
(the open pages follow through the Machines tab's update, Proposal). Not built inside the steps: the `JogPad` and the
footer Stop (the Jog tab moves the head; the answers are kept per profile while the app runs, and Set from here takes
the head's reported machine position), the first line "Not read yet." with its Read button, the "Home first" cause of
Set from here. The probe feed is 10 to 500 mm/min (the unit of `0161`), not the
1 to 1,000 of the notes.
(3) **Not built: the canvas markers (11.11) and the guide's facts line (11.3).** The change, plate and sensor
positions are not drawn on the canvas. The Play bar and 3D footer tool line (S7-C18, from `tool_order::tool_line`),
the Machines tab line, the Output check and the live regions (`ToolChangeAnnouncer.tsx`, mounted beside the guide in
the Operations tab and not in `App.tsx`: the status is read there) are built.
(4) **A restart into a planned job** carries the plan and needs a homed machine; it is refused with words for a line
inside a change. A job with a tool length sensor was refused as well ("start the job over") until slice 3 of
`specs/x0k2-continue-job`: the connector now stores the length with the stop and writes it back at Start (adrs X7). S7-C6's "snap back to the first line of the change" is not built (a plan has no first line).
The restart's own line rule already refuses every line after a `G53` ("Cannot rebuild the state before line n: G53"),
so a restart after the first change is not offered whatever the plan.
(6) **Probe failure unlocks at once.** On `ALARM:4`/`5` or an `error:` on a measuring line the connector parks the
stream and sends `$X` itself (ADR bnmk decision 6 says Retry sends it), so that Jog and Home work in the failure;
Retry sends `$X` again, then `G53 G0 Z<safe>` and the measuring lines.
(7) **GRBL's `ok` after an alarm 4 or 5 is assumed** (`mc_probe_cycle` returns and `gc_execute_line` answers
`ok`), and the virtual GRBL now does so; a controller that sends none leaves the failed probe line in flight and
Retry is not taken until a reset. Not verified on a real controller.
(8) **A probe line goes alone** (`gcode_line::is_system` also matches `G38.2`): nothing is sent behind it until its
answer, so an alarm cannot leave lines for GRBL to answer `error:9`. The head stops before and after a probe.
(9) **`A:` reading.** An absent `A:` counts as "off" only in a report that carries the override block (`Ov:`);
reports without either say nothing, and You rows are offered unless a report showed the spindle on.
(10) **The travel check** takes `$130` to `$132` from the controller's read settings (`Session::read_travel`) and GRBL's
negative space `[-size, 0]` before a read. The homing direction (`$23`) is not used: GRBL's machine space is negative
whichever way it homes, and no setting reports a build that forces positive space (ADR 5r7c risk); such a machine
sees a valid description refused until that is read.

## Machine setup and jog, slice 9: ATC and the visible sequence (`specs/3q0n`, ADR qyhc)

(1) **Not covered: needs simulator issue #55 (SIM-T4) and the ADR `simulator-integration`.** S9-C9
to S9-C13 and S9-C19's SIM-A1 clause. Every grblHAL changer fact is an assumption: `$341` to `$344`,
a plugin or `tc.macro`, the state while the macro runs, `T` in `$G`, `TLO` in `$#`, the failure
codes and texts. They live in one place, `curvyo-connector-core/src/change_guide/changer_failure.rs`
(ASSUMPTION header), covered only by unit tests of our own parsing. The `$G` and `$#` read after an
`M6` line's `ok` is not built. The virtual GRBL got no ATC behaviour: GRBL 1.1 documents `M8` and
`M9` as accepted (`M7` only in builds with `ENABLE_M7`; the virtual GRBL accepts it, and the tests use
`M8`) and `M6` as `error:20`, and that is all the tests lean on.

(2) **The controller's macro has no hold of ours.** It sends no plan, so the connector shows no
guide for it; the Tool change pane lists its configured steps with the chip "Controller" and marks
none of them done (S9-C16). A job that fails at an `M6` line ends there as every error does; lines
GRBL's buffer already held may have run before the error came back (S9-C8, existing streaming).

(3) **Not built, after the Set up steps, Raise safe Z, the Play bar's changer legs and "Stopped at leg N".**
The route's waypoints have no editor: S9-C22 leaves the route and Save as machine to 1n95 slice F, so a changer
written from the steps keeps the route it had (none for a new one). The Machines tab shows no row for a stored
changer. "I don't know" on the macro choice is absent by design; "Needs grblHAL" is a tooltip and a refused pick, not
a greyed option (the `ToggleGroup` has no per-item disabled state). The pane's Play is a timer of 0.7 s per step,
started when the Toolpath view's or the 3D panel's Play stops at a change: the Play clock has no sub-steps for the
change's legs, because the job's time holds no change moves (S9-C17). "Raise safe Z" is session state: it is kept
by page and change index until the app closes, is not part of the project, and a job edit that moves the changes
leaves a raise on the index it had (a higher safe Z, never an unsafe one). The stock is the one obstacle with a
known top (work Z zero is its top, from `Status.work_offset`); with no offset Z the stock is no obstacle.

(4) **Fixtures have no height until slice 15.** Every leg that crosses a fixture's grown keep-out is
flagged "its height is not known" and no raise is offered. Leg marks between holds (waypoints, the
sensor leg) turn done when the probe touched, not per waypoint: the connector's rows hold at holds.

(5) **Only a tool-change line goes alone; other refusable setup lines do not (slice 9, fix of S9-C8).** The
connector streams `M6`/`T<n>` alone, so a refused change moves nothing. The same is not done for the lines the
writer emits before cuts and which a controller may refuse with `error:`: the header `G21 G90 G17 G94`
(units and distance mode), `M3 S<rpm>` (on a grblHAL without a spindle output, or a rejected `S`), and the
`G90` after the probe line. An `error:` on one of them today starts the stop (`!`, then reset at `Hold:0`) with
up to 127 bytes of cuts already queued behind it, which can move in the wrong units or plunge with the spindle
off (the exact case: `M3 S12000` refused, `G1 Z-3` queued behind it). `G43`/`G43.1` and `G54` to `G59` are
not in a streamed job (the guide's `G43.1` is a `ChangeLine` at a hold; the writer emits no work offset
word). The fix is the same mechanism (`is_tool_change` widened to a "refusable setup line" predicate and
`end_refused_change` for any of them), at the cost of one pipeline stall per spindle start; it is left out
until a controller that refuses `M3`/`G21` is a target.

## Machine setup and jog, slice 12: laser power tests (`specs/3q0n`, ADR p4a3)

(1) **The fire step is not verified on hardware or the simulator.** The lines are `G1 M3 S<n>`, `G4 P<s>`,
`M5 S0` (GRBL 1.1's documented laser mode, plan.md "Spike"); whether a dwell keeps the beam on is open, and
if it does not, nothing burns (the safe failure). S12-C5 stays "not verified on hardware"; S12-C13 (`[sim #56]`,
the simulator's scripted curve and meter) is not covered because the simulator is not integrated.

(2) **The app cannot see the status's age, the door pin or `$32`.** `Status` carries no `Pn:`, no `$32` and no
age, and the ADR does not allow a new field for it, so the Power step's gate takes only what the status does
carry (the state, the `Door` word, whether a status arrived). The connector refuses the rest at the wire
(`fire_wire_refusal`: no status within 2 s, `Pn:D`, laser mode off, `S` above `$30`) and the step shows the
connector's sentence in its failure line. A ramp's Start in the Operations tab is gated the same way
(`rampStartRefusal`: no status, `Door`, `Alarm`); a ramp started from another client, or the
`curvyoctl`, is an ordinary job to the connector, which does not know it holds a ramp.

(3) **A head has no power limit.** UX 16.1 clamps a ramp to "the profile's maximum power or the head's limit
(qg91)", but a head holds a feed limit and watts only, so the clamp is the profile's 100 % (`RAMP_LIMIT_PCT`).
The "head's limit" sentence exists in `clamp_ramp` and is reachable when a head gains a power cap.

(4) **The two picks cannot be told "not asked" from "None".** `power_floor` and `power_saturation` are optional
numbers in the record, so a profile with no pick shows "None" and "All darker" as chosen. A ramp's squares
and the picks are stored on the press only; a ramp edited after the picks does not clear them.

(5) **"Newest ramp" is the last in document order.** A placed test grid has a test record only with a material,
so the ramp line names the last ramp grid on a page of the profile, not the one with the latest date.

(6) **Place a ramp changes the tool's remembered recipe.** The Test grid tool keeps the last recipe per machine
(`test-grid-choice.json`), so the next ordinary grid starts as that ramp until Rows is set to a parameter.

### Raise over fixtures: a diagonal rapid that climbs to the hop height (3q0n slice 15)

`raise_over::hop_height` only hops when the hop is above both ends of a rapid. A diagonal rapid that
starts low inside a fixture's footprint and ends at the retract height is therefore not raised (tester's
ignored test `s15_c7_a_diagonal_rapid_climbing_to_the_retract_is_raised_over_the_clamp_first`). The jobs
`build_job` writes retract vertically first, so no written job has this shape today; it matters as soon as
a writer emits such a rapid.


### Smoothieware and Duet settings: every firmware word is unverified (3q0n slices 10b and 10c)

(1) **The console words are the documentation as remembered.** `smoothie/console.rs` (`cat`, `config-set sd`, `config-get sd`, the `ok` that ends an answer, `M112`) and
`duet/http.rs` (`GET /rr_gcode?gcode=M112`) are assumptions, listed once at the top of each; only our own parsing is tested, against recording doubles. The
`[sim #58]` criteria (S10b-C5 live half, S10b-C6, S10c-C6 live half, S10c-C7) wait for the machine simulator; nothing is claimed for them.

(2) **A standalone Duet is not reachable.** `config.g` is read and replaced as a file on the connector's host (an SBC's virtual SD, a mounted card). A board whose
`config.g` is reachable only through its HTTP file interface needs a transport behind `FileSystem`, after the simulator shows it. Includes (`M98`, `M501`) are
read beside `config.g` by plain relative name only.

(3) **No facts are read.** `FACTS_FIRMWARE` lists the `M114`/`M119` and `M409` fields; nothing parses them, so a write is refused only by the hub's own state, not by "a program
runs" or "the machine is on". A row's effective value under an override is in its detail line, not in the value cell.

(4) **Fixtures are written, not copied.** The Smoothieware and Duet fixtures are written for Curvyo in the documented syntax (vendor samples are not copied); their syntax
statements were not re-read from the documentation pages while building.

(5) **The Duet link is a persistent socket to an HTTP server.** Expect idle closes, "Lost the controller" warnings and a reconnect every retry interval; a Stop sent while the
socket is down is dropped. `config.g` is read back after the rename and compared (S10c-C4), but the rename itself is the connector's own host file, not the board's SD.

(6) **S10c-C2 shows the other file's value in the detail line only**, not in the value cell (the cell stays `config.g`'s value, which the diff and the hash compare against).

## b4b: what Start over and the old cloud space leave (`yccg-cloud` PR b4b, ADR k68q and zway notes 2026-12-16)

- **Two browsers in state S can both continue.** When the old space is set aside and no browser has founded the new group yet,
  every signed-in browser of the account that holds no group offers "Start with an empty cloud space". Both may found a group; the
  second `Link{group}` is refused `linked-account` and that browser keeps a group the account does not use (b2a's Link row shows
  and says why). Nothing is lost, the person removes the extra group's device. The loser's Link row says so (`LINK_REFUSED_FOUNDING_LOST`). Resolution: an account-wide claim of the
  continuation (a relay frame), only if it is ever met.
- **The smallest quota an admin can set is below the Start over headroom.** `QUOTA_MIN` is 1,000,000 bytes and
  `START_OVER_HEADROOM` is 1 MiB (1,048,576 bytes), so an account with that quota always gets `full` and cannot start over, whatever it
  stores. The text names Delete old cloud space and the cloud admin. Resolution: a larger `QUOTA_MIN`, or a headroom that is a
  fraction of the quota.
- **A device of the old group keeps acting for the account until the old space is deleted.** A stolen old device can sync the old
  rooms and create rooms charged to the account; a room or a backup it adds with its own sign-in (a ticket) after a Start over is
  linked current, because the relay cannot tell which group a ticketed connection belongs to. Delete old cloud space ends it.
- **Rooms never linked to an account are not in the old space.** Rooms made before a sign-in on a cloud without a login and missed by
  the link cascade are unreachable after a Start over and counted to nobody, as before; the admin deletes them with `delete-room`.
- **The founding cannot say "full".** The browser cannot tell a genesis the quota refused from any other refusal and shows "the
  cloud could not save it" (there is no `NotStarted::Full` until the founding can tell); the headroom check at the start makes it rare.
  After a founding that connected but whose `Link` was refused the Account block shows b2a's Link row without a line of its own
  (the refusal word is the link hook's, which did not ask).
- **`replace_private` cannot tell "not written" from "written, directory not synced"** (architect b4b F1). It renames the file and
  then syncs the directory, and a failure of that last sync returns an error after the new file is in place. Every undo-on-failure
  path (`links_failed`, Start over's marks, b2a's link write, the room deletion of ADR k68q) then undoes in memory a change that may
  already be on disk; after a restart the file wins. Either state is consistent and loses nothing. Resolution: a distinct error
  after the rename, which the callers treat as written.
- **Restore my devices in state S puts the browser into the old group** (architect b4b F2; decided in the UX fixes round 1,
  ux-notes 17.9). The browser joins the old group and now reads "Linked" with no Link row (`old.groups` of `GET /api/account`);
  the continuation hides (`inGroup`), so the only way to an empty start is Leave my devices, then state S's button. No hint on the
  surface says so (no hint labels). Resolution, if people get lost: offer the continuation to a browser of an old group and make
  it leave that group first.
- **`curvyo-sync-server/src/hub.rs` is 527 lines** (limit about 500, CLAUDE.md section 5; it was 516 before b4b, which
  added the old-space routing). Resolution: move the account messages into `hub_links.rs` or a new
  `hub_account.rs`.
- **`curvyo-sync-core/tests/relay_gate.rs` is 1,287 lines** (1,178 before b4b, which added the old-space cases); split it by topic (gate, link, owner) when it is next touched.
- **A browser keeps its workspace files only in its storage after the group alert** (UX review b4b M4, older than b4b, b2b). After
  OK on "The cloud space of your devices was deleted." a browser's File tab shows no workspace, while IndexedDB still holds the
  documents. The alert no longer promises local files in a browser; there is no way to reach or download them. Resolution: a
  "Download my workspaces" path from the browser's storage, or keeping the workspace listed as local.
- **After a failed founding the browser shows itself as a device of an unlinked group** (UX review b4b minor 7). The retry waits again
  for that group, so Restore my devices is gone and the old code cannot be tried without a reload. Resolution: drop the group at the
  failure when it was never linked, or keep Restore in the form beside the retry.
- **The Delete confirm in an old-group browser does not say that this browser's own devices may be in it** (minor 8, design question).
  The server cannot tell, the client could (`old.groups` holds its group). Resolution: a sentence of its own in
  `delete_old_space_confirm_with_lists` when the browser's group is old.
- **Other open browsers keep a stale Account block after a Delete old cloud space** (minor 9). A browser of the deleted old group re-reads
  at its group alert (third pass, minor 3); a browser in no group keeps the "Old cloud space" row until a press (409 `none`, which re-reads) or a reload. Resolution: a re-read on a timer or a push; not worth a poll for a rare act.
- **Sentences that promise local files can show in a browser** (UX review b4b second pass, N1). Fixed: the per-room alert. Left: the
  Delete from server confirm ("Every device keeps its copy as local files."), "Your account was deleted. Every device keeps its work as
  local files." and the account deletion's confirm. Resolution: browser forms with the `desktop` switch, as `deleted_alert_for`.
- **A stale Link with a current group says "Ask your cloud admin." next to an Old cloud space row** (minor 5). Only reachable with an
  account answer without `old.groups` (a rewritten answer). Resolution: the refusal reads `LINK_REFUSED_OLD_SPACE` whenever the account
  names old groups.
- **Raw exception text on the canvas with a failed key write** (minor 8, older than b4b): `useCollaboration.ts` shows "The device keys are
  not available: <exception>" beside the correct line. Resolution: map the error to a fixed text.
- **Background rooms' notices replace each other on the canvas** (UX review b4b third pass, minor 4). Two rooms deleted in the same tick
  call `showNotice` twice and the canvas has one slot, so only the last shows ("Plotter was deleted on the server." but not Laser's).
  `showQueuedNotice` queues statuses but has no alert kind. Resolution: queue alert notices too.
- **Tooltip of the device list size says "them" for one item** (UX review b4b third pass, minor 5). Resolution: a singular form in
  the Rust text.
- **The losing browser's group room stays a current room of the account** (UX review b4b fourth pass, minor 2). The founding that
  lost the race made a group room with the browser's ticket, so the room is linked to the account `room-linked kind=room`; after
  Leave my devices nobody can open it, the first Delete old cloud space leaves it (it is current), and after the next Start over it
  is part of the old space, described as "1 workspace" although it is a device list. Leave cannot unlink it: the relay has no unlink,
  and its `DeleteRoom` on Leave of a last device would change what Leave does for every group (a customer decision). Resolution: a
  founding refused `linked-account` marks its room old (or links it `group`), so the old space names it truly and deletes it.
  c1b's `delete_room` on the group session is the shorter resolution (Start in this browser uses it); it changes 17.7's
  accepted end state of a lost Start over, so it is not taken there.
- **An empty group room can stay after a cut or lost founding** (`yccg-cloud` PR c1b, Start in this browser, criterion 133 e). The
  browser deletes its empty group room when it lost the race. Five cuts leave a room on the server, linked to the account as a
  current room (`kind=room`), counted to its storage, and opened by nobody: the page closes after the room was made and before
  the keys are stored; a founding that failed after the room was made (no answer in 30 s, or its keys could not be stored) is given up (Restore my devices, Join, or the page closes); the `DeleteRoom` of a
  loser does not arrive within 5 s; the page closes during it; the relay's `linked-account` comes later than the 30 s the page
  waits for it (`FOUND_MS`), so no `DeleteRoom` is sent. After the first three the screen is right (the act is offered again, or
  Restore my devices). After the fourth (at the next visit) and the fifth (at once, the Link row says that the server did not answer
  in time) the browser is in its own unlinked group, and Leave my devices is the way on.
  The room holds only a keyring and an empty devices list. It goes
  with the account's deletion, the admin's `delete-room`, or a Start over followed by Delete old cloud space. Resolution: with
  the entry above, or a server rule that drops a ticketed room that was never linked as a group and never written after its first day.
- **A restore that added the browser but could not open the group leaves the added member** (UX review b4b fourth pass, M1). When
  the join after the restore fails (no answer in 30 s, a refusal, a failed local write) the form says "Not joined: this browser could not
  open your devices here, and the device list may already name it. Restore again with the same code." (`recovery_code_text::JOIN_FAILED`; a
  passkey restore `key_backup_text::JOIN_FAILED`). What remains: the browser's member in the group keyring and its device row
  ("Browser, Not seen yet" on the other devices), counted as a participant of every workspace the restore added it to, and the code's
  row reads "Used ... for <browser>". It cannot be undone from the browser: the recovery keys are dropped at the end of the restore,
  and the browser itself is not online in the group. Restoring again with the same code adds nothing and joins the same member;
  another device can Remove the row. Resolution: keep the recovery identity until the join is confirmed and let it remove the member
  on failure (a longer key lifetime, security document 5.5).
- **The devices of a deleted group keep showing each other "Online"** (UX review b4b sixth pass, low). After the group room is
  deleted, the other devices' rows keep their last seen state ("Online") until a reload; the deleted alert is the only sign. The
  state is not reset when the room is deleted. Resolution: show "Not seen yet" or nothing for every row of a deleted group.
- **A second tab can open Join… although it cannot pair** (UX review b4b ninth pass, minor 1). In a tab that does not hold the
  `curvyo-device` lock, Join… still opens and Connect is not greyed; pressing Connect does nothing and shows no line (no data
  changes, the pairing code is not used). `JoinerBlock` in `PairingBlocks.tsx` never reads `devices.tabReason`. Resolution: grey
  Join… and Connect there with "This device is open in another tab." as tooltip and accessible description.
- **A tab that becomes the device takes the focus** (UX review b4b ninth pass, minor 2). When the holder of the lock closes and a
  waiting tab becomes the device, focus jumps to its own device row without a user action. Resolution: move no focus on that change.
- **A second tab looks like an unpaired browser** (UX review b4b ninth pass, minor 3; older than b4b). Under Add device it shows
  "Pair this device from a desktop device first."; "This device is open in another tab." is only in the Restore tooltip.
  Resolution: one state of its own for a tab without the lock, with its reason on every greyed entry.
- **A sign-in that ran out during Start in this browser is not said at its button** (UX review c1b pass 1, N3). When the server restarted
  while the person was at the provider, "Sign-in did not complete. Try again." stands under Sign out everywhere: the cloud no longer
  knows the act and answers `#signin=incomplete`. Resolution: the page remembers which act it started and shows the line there.
- **The smallest quota reads as full with nothing stored** (UX review c1b pass 1, N4). An account with a quota of 1 MB, below the 1 MiB
  a start needs, reads "Your account's storage on this cloud is full". The way out it names is right. Resolution: words of
  their own for a quota that is too small, or a larger smallest quota.
- **The loser of a race shows "Starting..." for 3 to 7 s after its return** (UX review c1b pass 1, N5). The end state is right.
  Resolution: read the account before the genesis, so that a race that is already lost is seen at once.
- **A cloud workspace opened in a second browser is an empty page without a status for 4 to 6 s** (UX review c1b pass 1, N6; since c1).
  Then the drawing arrives. Resolution: a loading state for the first arrival, with c2's open of one document.
- **Cancel in the unsaved-changes check may lose the focus in the typed confirms** (`yccg-cloud` PR b4b; suspected from the code, not
  reproduced). Start over (`StartOverForm.tsx`) and Delete old cloud space (`OldSpaceRow.tsx`) focus their action through a ref of the
  form that was left for the File tab's question, as Start in this browser did before c1b's fix round 2 (UX review c1b, S3). Resolution:
  the same wish as `useStartHere`'s `toAction`, met by the form that is mounted anew.
- **A tab that was navigated away and back may stay greyed after the device tab closed** (`yccg-cloud` PR c1b; seen in 2 Chromium runs
  for up to 60 s, free within 4 s in another; cause not proven). "This device is open in another tab." stands though no other tab is open.
  Suspected: a page kept in the browser's back/forward cache still holds or waits for the `curvyo-device` lock. Resolution: reproduce it,
  then give the lock up on `pagehide` and ask for it again on `pageshow`.
- **A line of a founding can show to the next person** (architect re-review c1b, N1). When the person changes while a founding runs, the
  page lets its group go and the founding ends with "the cloud could not save it" under the button the next person sees. Nothing
  is founded for them. Resolution: clear the line when the hold ends for another person.

## c1: what the cloud list leaves (`yccg-cloud` PR c1, ux-notes 18, ADR 17n3 and 0040 notes 2026-12-17)

- **A new workspace that failed after its genesis leaves an orphan room.** A browser's New workspace
  whose tab closed or crashed after the relay took the genesis and before the browser stored the
  workspace leaves a room with its keyring and, when stored, the sealed first snapshot, linked to
  and counted to the account, listed nowhere, deleted with the account or its old space. Cancel
  deletes an admitted room (at the next start when the relay's answer did not come), a crash cannot.
  Resolution: a list of unlisted rooms for the owner. (A held record the devices list lacks, the
  other half of answer A4, is finished at the next start by `lib/heldSweep.ts`.)
- **The share verdict reads "stored" from the `Pong` alone.** `curvyo-sync-core/src/client/share_verdict.rs`
  takes the verdict `Ping`'s `Pong` without a `Nack` before it as "stored", but the relay can take a
  snapshot without storing it and without a `Nack`: one that covers less than the stored one
  (`relay/room_snapshot.rs`) or one staged while another connection of the room stages
  (`Staged::Ignored`, e.g. a half-open older connection of the same browser after a retry). For a
  fresh room both are improbable. Resolution: confirm by the next `Usage` growing, or a relay answer
  that names the stored snapshot (a protocol change).
- **A workspace made in a browser alone has no copy outside that browser's keys.** Known gap of the
  security document §9; the keys step offers a recovery code once. Resolution: none planned; a desktop
  of the group that syncs it or a recovery code ends it.
- **A desktop row that is "Not on this computer" sits in its group's cloud.** A workspace the desktop holds is a row of the cloud its own
  `share.json` names (criterion 66); one the devices list names but the desktop does not hold has no
  marker here, and the devices list carries no server, so its row is in the group's section.
  Resolution: a server per workspace in the devices list (a format feature). The 7.2 lines of every
  room this device runs are listed since UX pass 1 (the facts carry them).
- **Documents a share took from a folder have no registers until their first save.** Share writes no
  `modified`, `bytes` and `pages` for a document it reads from disk (the time of its last save is not
  the share's), so such a workspace shows its count and no time or size until every document was saved
  by a c1 build (answer A1's rule); New workspace's "Untitled" and Save to cloud's document have them;
  an older build that saves leaves them stale.
- **A push stored with its `Ack` lost can be stored once more after a compaction (c1, 2026-12-17).** The
  reconnect asks from before the unanswered push and takes the push's own record as its answer
  (`specs/yccg-cloud/adrs.md` note "c1: stored means acknowledged"); when the room compacted that record
  into a snapshot before the reconnect, the catch-up brings the snapshot instead and the push goes out
  again: one extra copy per such push, never a loop. The same holds after a reload for a push whose
  record the room compacted before the holder's catch-up. Next step: none planned (rare: a snapshot
  between a cut and the reconnect).
- **A workspace outside the device group's list ends its link at Close workspace (c1, 2026-12-17).**
  `releaseToBackground` moves only a synced workspace's link to a background runner (`0095` criterion
  21: closing a shared workspace disconnects its room); pushes still queued in a person-shared
  workspace's link are not sent until it is opened again, when the holder's sweep sends them.
- **A refused push goes out up to a minute after the quota was raised (c1 fix round 4, UX pass 4 1d).**
  The client sends a push held by `Nack{full}` with the first `Usage` that shows room
  (`curvyo-sync-core/src/client/answers.rs` `on_usage`), or after `FULL_RETRY_MS` (60 s). The relay
  sends a connection a `Usage` only when its numbers changed and at most once per `USAGE_INTERVAL_MS`
  (60 s) since the last one (`relay/usage.rs` `usage_changes`), so after a raise the wait is bounded by
  60 s, measured 58 s. Next step: the relay tells every connection of the room at once when the
  operator changes a quota (a relay change, architect). **Closed (c2 stage 3, c1 review item 7):** a
  changed room, total or owner quota is told every protocol 4 connection at the relay's next tick,
  inside the minute (`relay/usage.rs` `usage_changes`, test `a_quota_change_is_told_every_connection_at_the_next_tick`);
  a push held by `Nack{full}` goes out with that `Usage` when it fits.
- **A record stored behind a refused push leaves the open document "waiting" until it is reopened (c1
  review S4).** `held_after` does not advance past a record built on a push the relay refused with
  `Nack{store|rate}` and stored a later one of; `flush` holds only behind a full refusal. Next step:
  hold `flush` behind any refused push of the document.
- **The sweep reads every document file at each start and a file it cannot send counts as swept (c1
  review S7).** `at_version` forks a whole snapshot per document; not yet measured on the largest
  fixture. A file refused as too large is reported swept without the writer's notice and then counts
  as settled. Next step: measure; give it the notice and keep it out of "Synced".
- **Open source from a tab without the device lock is not greyed (c1 fix round 4, R3).** The cloud rows
  of group workspaces are greyed with the other-tab reason in such a tab; the library's Open source
  (`lib/libraryOpenSource.ts`) still opens a stored workspace there. Next step: the same reason on it.
- **Edits made during "Making workspace..." after the answer Discard are dropped at the open (c1 fix
  round 4, Proposal).** The unsaved-changes question is asked once per switch
  (`lib/workspaceSwitch.ts`); after the answer Save the project is saved once more before it is let
  go, after Discard the later edits go with it. A New workspace or Save to cloud started while another
  switch runs is refused (Save to cloud says so; New workspace keeps its form).
- **No "View only" row in c1.** The keyring has two roles and no viewer (0097, Frage 147), so Save to
  cloud's pick greys "Not on this computer", "Receiving" and "On this device only" (a share that
  ended), never "View only".
- **Discard cannot take back edits the room already took (c1 fix round 5, UX pass 5 N22, Proposal).**
  An open workspace document sends each edit to its room at once; the question's Discard drops only
  what never went out. What went out is written into the document's file when it is left (like a
  received record) when every edit since the last save went out; when one had not, none is kept there,
  the file's mark keeps the marker's cursor before the sent ones and the room is read again, so they
  come back as the room's records (c1 fix round 8, R1). Either way this device ends showing what the
  others show. Since c1 fix round 10 (Frage ft2d C) a cloud document asks only while it has unsent
  edits, and its Discard drops exactly those: edits made offline or while the room refuses writes
  wait in the document and are never pushed after a Discard (`session/workspace_discard_tests.rs`);
  a push that was on its way when the connection dropped, or the one the full room refused, stays the
  room's. The hold starts only when the link knows it is down: a closed socket at once, a silent loss
  (no socket close) only after the missing pongs, up to `OFFLINE_AFTER_MS` (4 s) after the last
  message heard (`session/sync_events.rs`, `SessionEvent::Offline`). Every edit made in that window
  is already in the outbox and is sent when the link is back, Discard or not (architect review 4,
  accepted for c1). Since c1 fix round 11 records applied after a Discard do not end it (R8), and a
  Discard whose action did not leave the document (a cancelled file chooser) opens the document again
  from its file, so the canvas shows what the room has (N42, **Proposal**).
- **A tab closed with edits the room took and no save is not verified (c1 fix round 5).** The leave
  above runs when the link moves to another session; a reload or a crash does not move it. Whether the
  next start brings those own records back into the file was not tested. Next step: a glue test of a
  reload after an unsaved own edit. Narrowed (c1 fix round 6, N22): Discard followed by a reload before
  the writer wrote the sent edits is tested (`session/workspace_left_tests.rs`): the mark waits for the
  file and keeps the marker's cursor before the own record, so the catch-up brings it back.
- **A devices list that lost a change before c1 fix round 6 stays blocked for that device (UX pass 6,
  N26).** A list change written to `devices.loro` but never acknowledged (a summary held by the 15 s
  window at a reload or tab close) was counted as sent by the resumed session; every later list change of
  that device builds on it and waits on every other device, for good. Round 6 sends from the stored
  `synced_version` at each start, so no new gap arises; a group that already has one is not repaired
  (its `synced_version` already covers the lost change). Workaround: remove the device and pair it
  again, or Start over. Next step: none planned (test groups only).
- **A file that lacks a record before its marker's cursor is not found at open (c1 fix round 7).**
  In the round 6 kit run W1's P3 file lacked its own seq 40 while the cursor was past it: the path was
  the open document's own acknowledgement released by a save that did not hold it (architect review 3,
  R1, closed in c1 fix round 8 with the hand-over race of UX pass 7 N22). Round 7 keeps every record
  that builds on a missing one waiting ("Syncing") and fetches the room again, so later edits of others
  reveal and repair such a gap if the record is still in the room (a snapshot built without it would
  prune it; round 8 builds none past a mark or an unapplied record, R2); a gap no later record builds on
  and that arose before round 8 stays unseen. A check at open needs the room's version of each
  document: a `version` summary register in the list (a list feature, ADR dqvc) or the per-stream
  heads of c2 (`Hello.streams`, `Fetch`). Since c1 fix round 12 (N47) a file is checked when it is
  opened and swept (`Session::covered_lacking`): it must hold every update written into it on this link
  (known in memory only) and its own acknowledged version, else the room is read again. After a restart
  a file that was written over whole (its own acknowledged version is as old as its content: the damage
  of N39 and N47 before round 12, or a restored backup) looks like any older file and is still not
  found; the next edit of another device that builds on the missing one repairs it. Also open: why the resync at W1's open of P3 did not bring
  seq 40 back (glue tests of the same shape do). Limit (architect review 5,
  S14): the room is read again at most once per head (`inbound.rs` `refetch`), so a file written over
  from outside after that read stays without its record until the next run or record. Next step: the `version` register with c2.
- **New workspace's time with many workspaces is not explained (c1 fix round 8, UX pass 7 N34).** Pass 7
  measured 2.7 s with 11 workspaces rising to 12.6 s with 28 and 19.6 s on a freshly restored browser,
  under the kit's load. Round 8 measured 4.6 s with 37 workspaces on an idle kit, under the CPU profiler:
  0.8 s of script (mostly the keyring's X25519), the rest waiting; no step grows with the number of
  workspaces there. Next step: profile it again under load (30 background runners, saves every 4 s).
- **An arrival's claim waits without a word (c1 fix round 8, R3b; round 12).** An open that hands over an
  arriving workspace waits for its join and merges into files that were here, as long as the workspace
  stays open (15 s at most before round 12, after which the join went on in the editor without
  merging); meanwhile the header shows nothing. Next step: c2's one accounting path for snapshot
  merges (plan, c2 list item 5) and a word for the header.
- **The library list resumes as if every saved change went out (c1 fix round 6, N26).**
  `DeviceGroupGlue::resume` takes `library.loro`'s version as exported: a library change saved while
  offline or unanswered at a stop never goes out and blocks that device's later library changes on the
  others, as N26 did for the devices list. `group.json` has no field for the library's acknowledged
  version (a format change). Next step: such a field, or a resend of the library from the room's view.
- **A marker taken while the open workspace is let go is dropped (c1 fix round 5, N20).** The page's
  queued writes carry the open workspace's ticket (`lib/openTarget.ts`); a marker, index or written file
  whose ticket no longer holds is not written. The link moves to the background runner, which writes the
  marker at its next change, so the stored cursor can lag by the records of that moment and the next
  start asks for them again (idempotent).
- **A foreign marker is repaired by arriving again (c1 fix round 5, N20).** A browser workspace whose
  marker names another room (written by the fault fixed in round 5) loses its marker and index at the
  next start or open and joins its own room again as the member it is: the room's snapshot is
  downloaded once more and the documents it holds meet their records there. Nothing tells the person
  that it happened.
- **A tab without the device lock draws the group as last saved (c1 fix round 5, R3).** It reads the
  saved group every 10 s and never connects, so its rows show the device tab's last written summaries
  and no state of their own; every row and New workspace are greyed with the other-tab reason.
- **A desktop workspace whose folder is gone cannot be fetched again (c1 UX pass 8, N37).** A cloud row
  whose synced folder was deleted or moved on this computer opens with "This folder was not found."
  and stays so: nothing offers to fetch the workspace from the cloud into a new folder, and the
  group still counts the device as holding it. Workaround: remove the workspace's folder entry by
  switching it off and on again in My devices, or pair the device again. Next step: offer the arrival
  again for a row whose folder is missing (UX notes for the words, then `useSyncedWorkspaces.arrive`).
- **Some edges of the unsent rule are not waited for (c1 fix round 10, Proposal).** A trigger waits up
  to the 1 s grace for an edit in flight (`lib/unsentEdits.ts`), except Delete of the open document from
  the tree (it reads the cues at once) and the desktop window close, whose host is told only the
  cues: an edit younger than 1 s at Quit can be lost to the room. The browser's `beforeunload` counts
  it. Next step: route both through `project.settleUnsent`.
- **A plain document opened inside a synced folder still has a second writer (c1 fix round 11,
  architect review 4; narrowed in round 12, N47).** Since round 12 one registry says who holds a
  workspace (`lib/workspaceHolder.ts`) and every open of a folder goes through it. The desktop's
  Open... or a dropped `.curvyo` file inside a synced folder still opens as a plain document (`0095`
  criterion 3) while the runner goes on writing that file. A Save joins the file first
  (`Session::workspace_join_file`), so no record is lost, but a runner's write that started before
  the Save and ends after it can put the file back without the maker's last edit (a window of the
  writer's one pass, below a second), and the edit goes to the room only at the workspace's next
  sweep. Next step (c2): such an open takes the workspace's link, or the runner compares the file
  with the one it read before it writes.
- **A writer does not notice that the room lacks one of its own edits (c1 fix round 11, UX pass 9
  N45).** Before round 11 a record applied while an edit was held counted the edit as sent (R7): the
  room never got it, every later record of that device builds on it, and the other devices stay
  "Syncing" for good while the writer reads "Synced" (its pushes are all acknowledged). Round 11
  closes that cause; a room already in that state is not repaired (its documents need a re-share).
  Nothing checks that the room's history of a document has no gap of the writer's own operations.
- **"Sync these" while its folder is being opened gives the workspace two writers (architect review 5,
  S13).** The share gets a new id, the editor holds the folder under the old one, and both write it;
  saves join their file, so no record is lost. Next step (c2): the switch-on asks who holds the folder.
- **A refused save gives no reason (architect review 5, S15).** A workspace document that cannot join its
  file says "This project couldn't be saved." and does not name Save as, which works. Next step: words.
- **A failed merge of an arrival into a file that was here is not tried again (c1 fix round 13).** Connect
  merges the room's container into the file through the writer (`backgroundWorkspace.collectWrites`); it
  counts as received before, so when the host cannot write the merged file, only the next record that
  builds on it (or a new arrival) brings the room's content into it; until then the workspace reads "Synced"
  although the file lacks it. The room keeps the content. Next step: c2's one accounting path.
- **A synced folder that was moved and then copied keeps its id in both copies (architect review 6, M1).** The
  link's cursor can pass from one to the other. Next step: c2, the marker names its folder.
- **A due snapshot that cannot be built is tried again on every writer tick (architect review 6, M2).** Each try
  reads every file; in a full room with a document holding unsent edits this lasts until that document is
  closed. Next step: a pause between tries.
- **A snapshot packed with unsent edits leaves out pictures no longer shown (architect review 6, M3).** A device
  that joins later and restores an older version misses them.
- **A file write slower than 5 s can meet the next write of the same document (architect review 6, M4).** An
  independent record can then be missing from the file until this run reads the room again. Next step: one
  write per document at a time.
- **The editor's writer reports records as written when there is no session (architect review 6, M5).** It cannot
  happen while the canvas uses WebGL (`useWorkspaceWriter.ts`); a WebGPU backend would open it. Next step:
  answer `later` for a missing session.
- **The first offline edit of a page can show "Recovery copy not written" (UX pass 11, N49; code of 0136).** The
  recovery worker is loaded at the first unsaved change, which for a cloud document is usually an offline one, so
  its script or module cannot be fetched. Only the crash copy is missing. `RecoveryWorkerLink.start()` keeps a
  rejected promise, so it can stay so until a reload. Next step: reset the promise when it rejects and start the
  worker while the page is online.
- **A scroll of the panel within about 0.6 s of a row press jumps back (UX pass 11, N50).** `lib/keepPlace.ts` still
  holds the row's place; a row out of view that is pressed in that moment is missed and another workspace can open.
  Next step: end `keepPlace` at the first scroll of the user.

## c2/c3: what stage 4 and 5 leave (`yccg-cloud` c2/c3, architect review 2, 2026-12-23)

- **No thumbnail at a close's write (criterion 51 f).** Only Save makes a document's thumbnail and puts its blob; the
  write of an unsaved document at its close (51 f) writes the file without one, so its row keeps the older picture
  (or none) until the next Save. Next step: make the thumbnail at the close's write from the open canvas.
- **Desktop: a Recent entry stays when `openStored` fails.** A Recent row whose document cannot be opened on the
  desktop (its file gone from the folder, a workspace no longer here) is not removed from Recent
  (`hooks/cloudRecentView.ts`: nothing happens on a failed opening); the row stays until Remove or Clear list. Next step: remove the entry, or show the row
  as missing, when the opening fails.
- **A refused whole snapshot is silent and permanent (architect review 3 should 2).** A device builds a whole snapshot
  only when every listed file is readable (`lib/snapshotFiles.ts`; `hooks/useWorkspaceWriter.ts`,
  `lib/backgroundWorkspace.ts`). A listed file that never comes (a deleted document whose kept copy is gone on a
  desktop, a browser that fell back below protocol 5 and evicted later) means no snapshot of that device ever, a re-read of
  every file each 60 s (`SNAPSHOT_RETRY_MS`), and a room that grows toward its quota with nothing on the surface. Safe:
  nothing is lost, only no snapshot is made. Next step: name the missing file once (a `console.warn` or the Sync log),
  or let a deleted document's missing file count as empty in the snapshot.
- **"Receiving..." stays about 1.5 s after Cancel (UX review of c2/c3, S3).** After Cancel on a receiving workspace
  row in the browser, the row shows "Receiving..." with Duplicate and Delete for about 1.5 s
  (`components/panel/WorkspaceTree.tsx`): the shared tree's state follows the next tick, not the opening's end. Safe:
  the row then shows its time and nothing is stored. Next step: refresh the shared tree when an opening ends.
- **No focus after an opening from a workspace row or from Recent (UX review of c2/c3, S4 and S5).** The focus is
  put back only after a dialog (`replaceThen`); an opening started from a workspace row or a Recent row leaves it where
  the browser puts it. Next step: an "opened" callback from `openRow` that moves the focus to the canvas or the row.
- **Keep's counters for a workspace that is not kept (UX review of c2/c3, S6).** The counters do not count up while
  Keep fetches, and a workspace that is not kept and holds nothing here can still show "Syncing n of m"
  (`curvyo-editor-wasm/src/session/workspace_channel.rs`). Next step: decide what Keep counts and when "Synced"
  holds for a subset link, then count from the fetched streams.
- **No byte progress inside one record (UX review of c2/c3, S1).** "Receiving n of m MB" moves only per record; a
  1.9 MB record arrives as one WebSocket message, so the line stays at "Receiving 0 of 1.9 MB" until it is in. The
  browser's WebSocket reports no progress inside a message. Next step: none in the browser API; splitting large
  records would need a format feature.
- **Desktop Recent shows thumbnails only for the open workspace (UX review of c2/c3, S7).** The browser reads the
  stored thumbnail records of every workspace for Recent (`hooks/useRecentThumbnails.ts`); the desktop knows only the
  open workspace's, so other rows show the document icon. Next step: read the thumbnails of the desktop's other
  workspace folders.
- **A document cancelled about 1.5 s after the press can still arrive.** In Chromium, with a throttled link, a
  document cancelled about 1.5 s after its opening was pressed was stored about 10 s later; cancelled after 3 s it was
  not (implementer check of c2/c3). Not investigated: a fetch answered before the reconnect may still be delivered.
  Safe: the document is complete, only kept against the user's Cancel. Next step: reproduce in the editor-wasm test net
  and drop records of a cancelled stream.

## What x0k2 slices 2 to 8 and cac8 slice 3 leave (`specs/x0k2-continue-job`, `specs/cac8-machine-follows-the-controller`, architect 2026-12-24)

Slice 6 wrote these rows on 2026-12-23. They moved here from the end of the file on 2026-12-24. The row on the turn
direction word is gone: the closing round reads the word through the page's origin corner (adrs notes of 2026-12-24).
- **The travel check sees an `R` arc only at its end points** (x0k2 slice 6). A turned arc may leave the travel between
  them without a refusal. Next step: add the arc's extremes from `R` to `turn::reach`.
- **Bare `f64` in the turn module's public signatures** (`Turn::vector`, `Rigid::point`, `TextMap::point`, `Turn::new`;
  also `entry_plan`, `workpiece`, `MarkSpan.centres`). The map works on work and machine XY pairs of both frames. Next step:
  newtype the two frames when a second user needs them.
- **The head ring while a frame runs is not drawn through the inverse map (X37, 2026-12-24).** This is display only, and no
  line is sent. During a turned continue, the Frame row traces the page's unturned box, and the ring follows `headPlace`. Next
  step: frame the moved remainder (its reach), then draw the ring through `throughInverse` as the Jog tab does.
- **Sizes over CLAUDE.md §5 kept on this branch (2026-12-24).** Each one is justified in the PR.
  - `machine/list.rs` (540 lines) is the list's message arms plus the held-job promotion.
  - `admin_log.rs` (537) is one writer of one line format.
  - `JobList.tsx` (532) grew by 6 lines.
  - Next step: a `refactorer` chore moves `list.rs`'s waiting-transfer functions (`submit_waiting` to `abandon`) into
    `list_transfer.rs`, and the `continue-job` words of `admin_log.rs` (`confirmed_words`, `mm`) into
    `admin_log/continue_words.rs`.

## `snow` leaves the Noise handshake state in memory (`yccg-cloud` stage d2a, 2026-12-23)

`snow` 0.10.3 (C15) has no `Drop` impl and does not use `zeroize`. `curvyo-crypto-core/src/noise/`
wraps the boxed X25519 and ChaCha20-Poly1305 holders so their keys are overwritten on drop, and
`sha2`'s `zeroize` feature wipes the hash states, but the handshake's chaining key, hash and cipher
key copy (`SymmetricStateData`) and the stack copies inside `snow` stay in freed memory until reused.
A reader of the process memory at that moment already holds the live transport keys, so the gap is
narrow; security document §9.

**Resolution:** propose `Drop` with `zeroize` for `SymmetricState`, `CipherState` and the stack
buffers upstream (snow), and drop the wrappers once a release does it.

## d1: what the hardened LAN connector leaves (`yccg-cloud` stage d1, 2026-12-23)

Resolved in stages d2 and d3 (pruned 2026-12-24, architect review N8): the app stores a renewed
token (`curvyo-app/src/connector_token.rs`), Rotate credentials and the log-heads check are in the
app (`curvyo-app/src/connector_rotate.rs`, `frontend/src/lib/connectorLogHeads.ts`), the end
reasons are logged (`curvyo-connector-core/tests/end_reasons_yccg_d1.rs`), and the LAN matrix is
`curvyo-connector-io/tests/job_completes.rs`. Left:
- **The 10 s cut of an unauthenticated connection** is tested in `slots.rs` units only, not over a
  socket (it would be a 10 s test, nightly).

## d: what the cloud connector leaves (security document §9) (`yccg-cloud` slice d, architect review 1, 2026-12-24)

- **Rotation's cloud half waits for an owner device.** Rotate credentials started on the LAN or
  with `curvyoctl rotate` changes the cloud identity only when an owner's app next opens a channel
  (adrs.md §d.2.9); until then the old identity stays a member of the machine room.
  **Resolution:** none planned; `curvyoctl rotate` says so.
- **A withholding cloud with a stolen owner device** keeps a removed member's channel while no
  honest owner device connects (adrs.md §d.2.7, ADR m3wr decision 5). **Resolution:** inherent to a
  connector that learns removals only from its room; an owner device on the LAN ends it.
- **Tokens expire by the host's clock** (a clock set ahead expires them early, one behind the issue
  date extends them; adrs.md §d.2.9). **Resolution:** the guide's clock note; no fix planned.
- **A channel peer's device name is self-declared** (`Hello.client_name`); the fingerprint group is
  not. **Resolution:** none; the fingerprint is the check.
- **A removed device's LAN pairing ends only when it sent `Auth.member`** (adrs.md §d.2.6).
  **Resolution:** Rotate credentials ends every pairing.
- **`enrol --replace` with the old cloud unreachable** leaves the old group's row "Offline", not
  "Enrolled elsewhere". **Resolution:** none planned.
- **Jog stays pressable while a job runs and while the connection is lost** (UX review S5): as
  `0118` built it, opening the Jog tab moves nothing, so the button is never greyed; the pad's
  steps are refused by the connector during a job. **Resolution:** none planned unless the UX
  review asks for the greyed look again.
- **Carried machine-room heads start from the device's copy of the devices list.** The heads a
  group device accepted of a machine room's member list are carried in the sealed devices list
  (`machine_heads`, one slot per device), so a new device starts from the newest heads any group
  device wrote. The floor is the heads in the device's own copy: heads another device accepted but
  has not synced, or group-room records the cloud withholds from a new device, are not checked, and
  before its copy holds any slot of the room only the pinned genesis is (security document §9,
  adrs.md §d.7 A1 note "carried heads", point 7). A cloud restored from an older backup leaves the
  room unverifiable for every group device (way out: Remove and enrol again); a group device can
  write any heads into its slot and so deny the room to the group. **Resolution:** none planned.
- **Whoever holds the enrolment code first enrols the connector** into a room of his choosing within
  the slot's 5 minutes; the connector shows the words but does not wait for its owner's
  confirmation (`curvyo-connector-io/src/cloud/enrol.rs`). **Resolution:** a confirmation on the
  connector side (`curvyoctl` prompt) is a product decision for a later story.

## What bkdk slice 1 leaves (`specs/bkdk-canonical-machine-interface`, 2026-12-25)

- **Canonical text cost, measured in the debug profile only (bkdk S1-C19, 2026-12-24).** On `cnc_grbl_adaptive` the text is
  128,205 bytes against 128,270 (ratio 1.00); thread CPU time: build 1.0 ms, write 2.7 ms, parse 14 ms, translate 3.8 ms
  (the dialect write 3.4 ms). On `raster_grey_m4` 5,728 bytes against 6,350 (0.90); parse 0.46 ms. The parse is over the
  spike's 10 ms guess; no release-profile number exists yet (the release run did not build `curvyo-editor-wasm`'s tests).
  Next step: measure with `--release` on the two crates only; if parse stays over 10 ms, parse words without the per-line
  `Vec` and `String` the lexer allocates.
- **Generic arc chords from the canonical text differ by up to 1 micrometre (bkdk S1-C6, 2026-12-24).** The canonical form
  holds an arc's centre on the whole-micrometre grid, the Generic writer chords the generator's unrounded centre. The round
  trip accepts that on `G1` lines of Generic only (`tests/support/round_trip.rs`); every other dialect is byte-equal. Next
  step: let the Generic writer chord from the grid values, which rewrites the `cnc_generic_*` goldens (a format decision).
- **The CNC writer assumes the head starts at 0, 0, 0 (found by the bkdk step-3 architect review, 2026-12-24).** `gcode/mod.rs`
  starts `at: [Some(0); 3]`, so a first move to 0 on an axis writes no word for it (`cnc_grbl_face_work_area.nc:7`: `G0 Y150`
  with no `X0`). A foreign canonical text reaches this: `G0 X0 Y5` as a first move is written `G0 Y5`. Next step: a `fix/` PR
  that writes the first move's axes in full, which changes the goldens that start that way. Trigger: before the connector
  sends a foreign canonical job to a machine. **2026-12-25 (architect, bkdk `adrs.md` C24):** it blocks the bkdk slice PR
  and is fixed on that branch (S1-C43), not in a `fix/` PR, because the writer moved there. This entry goes with that commit.
- **Continue on GRBL may go back over a tool change it already passed (found by the bkdk architect review, 2026-12-25).**
  `restart::restart_line` (`curvyo-connector-core/src/restart/mod.rs:26`) goes back `blocks` motion lines from the
  acknowledged line and stops only at `run_from`. GRBL drains its planner before it answers an `M0` or a spindle
  word (grblHAL an `M6` too), so every line before an acknowledged change has run. Without a job map, a stop at lines 29 to 37 of
  `hello_mill.mill-grbl.gcode` proposes lines 9 to 15, tool 1's pocket, with tool 2 in the spindle. Next step: a
  `fix/` PR on main. It floors the restart line at the line after the last change word (`M0`, `M1`, `M6`, `T`) at or
  before the acknowledged line, as `entry_plan::last_change_before` reads it, with a test on that golden.
- **A LinuxCNC program aborted at its own screen ends as Done (bkdk slice 1, ADR 3vpj decision 9, 2026-12-25).** IDLE with no
  error, E-stop off and the machine on cannot tell a finished program from an abort. Continue is then not offered. Next
  step: Done only when the last sampled line reached the job's last motion line, else interrupted; check it on the
  simulator.
- **An older app can send GRBL dialect text to a LinuxCNC connector (bkdk slice 1, ADR 3vpj decision 1, 2026-12-25).**
  Until slice 1 LinuxCNC refused every job. Now it takes `gcode` jobs, and an app without `dialect_keys` keeps Send
  enabled for a GRBL page there. Dialect text is the client's (C5), and the connector cannot tell its dialect. Accepted.
  The PR's demo list names it.
- **A canonical drill operation names only its first hole in the job map (bkdk slice 1b step 5).** LinuxCNC merges the holes
  of an operation into one `G83` line, so only the first hole's block starts an output line (`canonical_pass_starts`).
  Next step: one entry per hole once the connector's map accepts a block that shares an output line.
- **Send's started line count and a greyed marks job (bkdk slice 1b step 5).** `SendStarted.lines` counts the canonical
  lines of a canonical job, not the lines streamed, and Send job... reports the file's own line count. A moved laser
  machine on a controller with no `$30` is greyed (4a) also for a marks job, which is right: with C25 (r4q1, no fallback) a marks job
  goes canonical too and needs the maximum. Only the line count remains. Next step: the connector reports the streamed
  count in `Ready`.
- **`send_measured` and `send_tracked_measured` take a shape tuple with the tools (bkdk slice 1b step 5).** The tuple
  `(JobShape, Option<u32>, &[JobTool])` replaces two arguments to stay under the argument limit. Next step: a `SendRequest`
  struct once a third caller needs it.
- **Older entry points kept for tests (bkdk slice 1b step 5).** `job_messages` (connector-core), `job_texts` (editor-wasm) and
  `canonical_job` (cnc-core) have only test callers next to their `_with_tools` or `_mapped` versions (`from_spindle_job` was
  folded into its `_mapped` version); `from_spindle_job_mapped` returns a bare tuple. Fold them into one version each, with the C24 debts before
  `v0.1.0`.
- **The guide lines ("Paused at line n") are kept without comparing the formats version (bkdk slice 1b, architect should 9,
  closing round 4).** The page keeps the lines of its own dialect text as what the connector streams when its copy equals the
  connector's section (`config_holds_copy`), but not when the machine's `formats.version` in `Machines` differs from this build's
  formats version (a connector built from another cut of `machine-formats-core` can translate the same section to other
  lines). `MachineSummary.formats` stops in `curvyo-connector-io`'s `Connection`: the LAN host (`curvyo-app`), the link store
  (`connectorLink.ts`), `machine_config_take` and the cloud transport each need the version passed along (about 100 lines in
  four places, over the 60 the architect allowed). Until then a connector of another formats version can show guide lines that
  are off by the lines its other cut writes. Trigger: the first release that ships a connector and an app with different
  formats versions, which a tag bump of `machine-formats-core` (ADR g155 decision 8) can make.
- **Bare millimetres in `CanonicalMarks` (bkdk slice 1b, architect 2026-12-26).** `curvyo-laser-core`'s
  `CanonicalMarks.centres: [[f64; 2]; 2]` holds bare mm (CLAUDE.md section 5); the formats crate's `MarkSpan.centres` is
  `[[Mm; 2]; 2]` since C32 (b3). The type is not published. Next step: `Mm` from `machine_formats_core::units` here, when
  `CanonicalMarks` is next touched.

## Nightly: tests skipped on macOS, and two browser tests that assume a fast runner (2026-12-26)

Found in the nightly run of 2026-12-26 on ubuntu, macOS and the browser job (Windows ran no test: first the runner failed,
then a test did not compile).

- **`hook_arm_3q0n_s6` runs on Linux only**: its rig finds the hook's programs in `/proc`.
- **Windows: the tests ran for the first time on 2026-12-27 (41 of 27,128 failed) and are not confirmed green.** Fixed
  from the log, without a Windows machine: a read that waits longer than the poll time no longer fails a TLS or WebSocket
  handshake of the connector, its client and its cloud link (`curvyo-connector-io/src/poll_stream.rs`: Windows reports an
  idle read as `TimedOut`, `tungstenite` continues only after `WouldBlock`); the keyword generator writes LF on every
  system; the rest were test assumptions (paths in TOML basic strings, `/` in expected paths, `/dev` port names, reading
  the lock file the running connector holds). Still open on Windows:
  - `d1_secret_files_are_0600_and_hold_no_token` is `#[cfg(unix)]`, so nothing checks there that the secret files hold no
    token.
  - `d1_100_idle_sockets_from_one_address_leave_room_for_the_owner` is ignored: a `listen` on `[::]` takes IPv6 only on
    Windows (the system's default), so a connector set to `[::]` is not reachable over IPv4 there. Next step: decide
    whether the connector sets the socket to both families, then drop the `ignore`.
  - Time budgets are not checked on Windows: the nightly leaves out the `budget` binaries there (`ci.yml`) and
    `acceptance_0115_random_tester::random_spiros...` is ignored. The budget clock is thread CPU time on Unix and wall
    time elsewhere (`tests/cpu_time`); the run of 2026-12-29 missed two debug budgets by under 1 % (241.9 ms of 240 ms,
    20.1 ms of 20 ms). Windows reports a thread's CPU time in steps of about 16 ms, too coarse for these budgets.
  - `shutdown_0169::a_member_a_stranger_and_maintenance_mode_cannot_shut_down` failed in the runs of 2026-12-27 and
    2026-12-29 at opening a connection (`os error 10054`, the connector closed it during the handshake) and passed in
    the second run of 2026-12-29, the first with a green Windows leg. Nothing was changed for it but the helper, which
    now reports the calling line, so it is taken as flaky with an unknown cause. Next step: read that line when it
    fails again.
  - `shutdown_0169` failed the same way on Windows in the runs of 2026-12-30 (52860075724).
  - `send_file_bkdk_s1b::s1b_c12_a_job_sent_after_a_second_store_streams_the_second_header` failed once on Linux on
    2026-12-31 while another build ran on the machine: the fake controller saw `$I` twice before `$$`. Five reruns
    passed, and the connector code is unchanged since #780. Taken as a timing flake under load. Next step: find which
    wait in the send path lets a second `$I` through.
- **Two single failures of the same run, fixed in the tests:** on macOS `locks_3q0n_s2::s2_c12` read a status request's
  `?` byte as part of the next line (the TCP double now takes it out, as a controller does); on Ubuntu
  `acceptance_yccg_a0_probe_tester::c128` read a file the running server had replaced since the listing.
- **`acceptance_3q0n_s7_tester::s7_c09_a_probe_already_closed_alarm_4_never_resumes_and_stop_ends_the_job` failed once on the
  pull-request gate** (2026-12-26): the written lines ended with an extra `M5`, `M9` when the assertion read them. It passes
  locally; cause not found.
- **Two release budgets failed once in the branch's nightly** (`curvyo-editor-wasm` `raster_budget::` and
  `raster_session_budget::`, 2026-12-26), green in the nightly of `main` the same day; the branch changes tests only. Not
  read further.
- **Two browser tests measure 400 ms across steps of their own**: `acceptance_0025_slice3_tester` ("the pill waits for 400 ms
  of work") takes its start time after the typing returned, and `acceptance_0045_restyle_tester_browser` ("a press inside
  400 ms does not delete") needs two clicks inside 400 ms. Both failed on a slow runner (231 of 233); in the branch's run a third, `0088 B1 B2 B3 B5`, failed instead. Next step: take the
  times in the page, not in the test driver.

## What bkdk slice 2 leaves (`specs/bkdk-canonical-machine-interface`, ADR 57jb, 2026-12-27)

- **Pin words per board are not verified.** grblHAL lists `M62` to `M68` "if driver or plugins support them"; the
  dialect column `pin_outputs` is true for `mill-grblhal` and `laser-grblhal` on the wiki's word, and a board without the
  driver answers an error mid-job. The `Q` range 0 to 100 for a pin is assumed, not read from the board. Resolution: a
  board report (or a `$` setting) the connector reads, when a customer machine has one.
- **What a pin does on alarm or reset is the controller's.** The connector sets safe values for hooks only. Resolution:
  none planned; a pin's safe state is the board's configuration.
- **LinuxCNC takes no outputs.** Its "wait until motion is complete" for a hook is not verified, and `M62` to `M65` are
  native there but not mapped. Resolution: a LinuxCNC machine that needs a relay brings its wait and its pin column.
- **A restart after any pin word is refused** (the modal reader's word refusal, `M67` of the air included, as before
  slice 2). Resolution: the modal reader learns the pin words, or bkdk's canonical interpreter replaces `modal`.
- **The io hub's add-on part reads the machine config** (`hub/addons/outputs.rs` takes the safe values from
  `inner.machine.machine_config()`, the stored config the hub's machine holds): two parts of the hub that were apart now share it. Accepted: since `specs/0177`
  a hub is one machine, so both are that machine's.
- **`Switch` carries bare percent.** `Switch::Pin.level`, `Switch::Hook.value` and `BlockChange::Flow(u8)` (`laser/program.rs`) are `u8` and `HookUse.output` is `OutputNo`
  but a `Switch::Pin` analog word has no required level in the type (`lines()` reads a missing `Q` as 0; the resolver always gives
  one). Resolution: a `Percent` type with the analog pin word holding it: owed by `curvyo/machine-formats` (the "Percent stays `u8`" row of its debt list does not yet carry the missing-`Q` and required-level part; a docs PR there adds it, then this row goes; a 0.x minor release there, then a tag bump here).

- **The Outputs group is a thin view (bkdk slice 2, P7).** It has the rows, the On/Off strip and the level field, the add and edit line
  and the inline delete, the group's failure lines and the causes of `ux-notes.md` 7.4. It does not yet have: `EntryField` and
  `ToggleGroup` for the line's fields (plain inputs and button strips instead), the keyboard order and the focus moves of 7.10, the
  press's busy cell until the push (the cell is busy until the command answers), "Unknown" as a state word beyond `aria-description`,
  the invalid-field look for each path of 7.5 (one failure line under the line instead), the greyed cell for a hook another row
  drives with "Drives Air pump" and for a Pin on a controller without the words, the member line. Next step: one UX review pass.
  Also not drawn (slice 3: the same for Smoothieware and Duet, `ux-notes.md` 8.3 and 8.7, "Output 1: ... takes no outputs yet" on Send, Export and the Outputs group; the connector refuses at the press by name): the LinuxCNC cause of `ux-notes.md` 7.2 and 7.4 ("LinuxCNC takes no outputs yet" on Add output and on the hand
  controls): on a moved LinuxCNC machine an owner can add outputs that every job refuses (S2-C7). Resolution: draw the cause in
  `config_link/outputs.rs` with the greyed texts. The Kind and Target cells are button strips, not `ToggleGroup`s.
- **Send is not greyed for an output's causes (S2-C6, `ux-notes.md` 7.9).** "Output 1: add-on air is not available (...)" and
  "Output 1 is a pin and this controller has no M67" come from the connector's refusal at Send, not before the press. Next step: the
  session reads `Addons` for the machine's air output the way it reads them for the marker.
- **No new Output check line for a pin the dialect has no word for, or for a hook change where the machine cannot stop (S2-C7 export).** Export of
  a Curvyo job never carries them (its air is only where the laser is off); only a hand-written config could. The refusal stands at Send.
- **The hand switch's hook failure is told from the next `Addons` push, not from the command's answer (S2-C12).** The command answers
  `sent` once the connector took the message; the cause of a failed call shows under the row from the add-on's `cause`.

## What bkdk slice 3 leaves (`specs/bkdk-canonical-machine-interface`, ADR fmbs, 2026-12-27)

- **Every Smoothie and Duet word is unverified against firmware.** The doubles (`virtual_smoothie`, `virtual_duet`) are
  written from the vendor pages that ADR fmbs cites. The RRF G-code dictionary could not be fetched, so `M32`, `M24`,
  `M25`, `M0`, `M226`, `M453` and the movement queue length stand as remembered. Resolution: a simulator in
  `curvyo/machine-simulations` (issues 64 and 65) or a customer board, then the ADR's marks are settled.
- **Smoothie Pause waits for the queue.** V1 has no feed hold, so a Pause takes effect only after up to 32 queued moves.
  A Stop while moving loses the position, so Continue after it is refused. Resolution: use `!` and `~` when the
  board reports V2 (`version`), once a V2 board is checked.
- **The Duet's executing line is estimated.** `job.filePosition` is the reader's byte. The restart goes back
  `Planner { blocks: 20 }` (the DDA ring of 32-bit boards), a figure the docs could not confirm. Resolution: read the queue length (`M595`) from the board,
  or the executing line if the object model has one.
- **`stop_only()` now also names controllers that take jobs.** The method name says less than it does: it marks a file-source
  controller kept across a lost link and refused by the gate. Resolution: a rename by the refactorer, after bkdk.
- **No Duet password.** A board with a password set answers "The Duet asks for a password, which Curvyo does not send
  yet". Resolution: a `connector.toml` key, together with SBC mode and USB serial, when a customer asks.
- **Sizes over the CLAUDE.md §5 guides, kept for now.** Files: `curvyo-connector-io/src/duet/run.rs` (512 lines, its end and Stop phases are in
  `run/end.rs`), `curvyo-editor-wasm/src/session/output/send.rs` (612, slice 4 added the laser key matrix and the dialect refusal), `curvyo-connector-core/src/machine/event.rs` (501, one
  enum of the machine's events, which grew by the two events of the UX 8.5 fix round) and, over 500 before this slice and grown by it,
  `curvyo-connector-core/src/machine/mod.rs` (582) and
  `curvyo-editor-wasm/src/session/machines/fields.rs` (756, the one table of the machine's fields; slice 4 added the dialect pick rows and the Max power grey). Functions: `virtual_duet/http.rs`
  `receive` (63 lines) and `respond` (about 61: one `match` on the request line) and `smoothie/mod.rs` `command` (65, one `match` on the
  command). Each is one table or one state machine; splitting would scatter it. Resolution: split with the next change in that file.
- **A Duet error line is not the file's line, and its progress jumps at a start.** An `Error:` reply ends the job at the line the
  reader had reached, not the line that failed (the double reads the file ahead: 38 of 38 at once for a short file); the
  object model has no executing line. Resolution: with the real board's behaviour known.
- **A busy Duet greys nothing.** Start on a Duet that runs a file started at its panel is refused at the press ("The Duet is
  busy: processing"), not greyed beforehand (`ux-notes.md` 8.4): the link reports no board state outside a Curvyo job.
  Resolution: poll `state.status` while idle and report it as the controller state.
- **Add output and the hand controls are not greyed on a Smoothieware or Duet machine** ("... takes no outputs yet", UX 8.7);
  Send and Export are not greyed with "Output 1: ... takes no outputs yet" either. The connector refuses by name at the press.
  Resolution: draw the cause in `config_link/outputs.rs`, with the LinuxCNC one.
- **The key-to-controller table has three copies.** `curvyo-editor-wasm/src/session/output/send.rs` (`CONTROLLERS` and the cause
  functions) and `frontend/src/lib/machineControls.ts` repeat what `curvyo_connector_core::canonical::{dialect_keys, row}` knows;
  an unknown name gets the GRBL or Duet words. The GRBL-family key test in `send.rs` is derived from `dialect_keys` (bkdk slice 4 fix round).
  Resolution: build the table from the core's, with `format!` for the words; the causes then become `String`s.
- **A configured Smoothie or Duet connector pairs through `curvyoctl` only,** which needs the operating system's credential store;
  a computer without one (a bare VM) cannot pair it. Resolution: a `--pair` that works on a configured state folder.
- **LinuxCNC ignores a plate or sensor change description (bkdk slice 3, `canonical/family.rs`, `refuses_measuring_change: false`).**
  Smoothieware and the Duet refuse a job whose config describes a measuring tool change (Touch plate, sensor) with its Set up label
  (no silent fallback for a moved machine, Frage r4q1); LinuxCNC still writes the dialect's own change and ignores the description, as
  its Export does. It predates slice 3 and the field comment says so. Resolution: refuse it on LinuxCNC as well, with its own
  words, in a change that also settles its Export.

## What bkdk slice 4 leaves (`specs/bkdk-canonical-machine-interface`, ADR zy8h, 2026-12-27)

- **Every Smoothieware, FluidNC and Marlin laser word is unverified against firmware.** The rows are written from the vendor
  pages ADR zy8h cites; the FluidNC wiki refused the connection on 2026-12-27, so every FluidNC row is GRBL's by S4-C3's rule,
  and the FluidNC banner reading as the GRBL family, its `$30` and its `$32` rest on third-party pages. The virtual GRBL stands
  in for FluidNC and `virtual_smoothie` for Smoothieware; neither is firmware. Resolution: a FluidNC or Smoothie simulator in
  `curvyo/machine-simulations` or a customer board, then the ADR's marks are settled.
- **The fixed `S` scales are assumptions.** Smoothieware is written for `laser_module_maximum_s_value` 1.0 and Marlin for
  `CUTTER_POWER_UNIT` PWM 0 to 255; a board set to 100, 255, `PERCENT` or `RPM` burns at another power. Neither maximum is read
  from the board, and Max power is ignored for both. Resolution: read the value from the board (Smoothie `config-get`) when a
  link exists, or a profile field when a customer machine needs one.
- **Marlin's air words need `AIR_ASSIST` and its laser needs `LASER_FEATURE`.** A board built without them answers "Unknown
  command" and goes on: the job runs without air. Marlin's `G0` may run at the last `F` (G0 = G1 unless built otherwise).
  Resolution: none while Marlin is export only; a Marlin link reads the build's capabilities.
- **Smoothieware does not home from a job and has no air word.** Homing jobs and air assist are refused on `laser-smoothie`
  (`G28` homes or parks by `grbl_mode`; switch modules take configured commands). Resolution: a config field for the board's
  mode and its air switch command, when a customer has a Smoothie laser.
- **Smoothieware's power is dynamic only.** `laser_module_proportional_power` is the firmware's default; `M221 P1` switches it
  off "temporarily" and is not written. A constant-power job is refused. Resolution: with a board, test `M221 P1` and lift the
  refusal.
- **No laser Continue job on Smoothieware.** "Not for laser jobs yet" (`FamilyRow.laser_continue`). Resolution: a laser entry
  in the Smoothie dialect (`specs/x0k2`'s laser entry, with the row's power words).
- **Left by the build of slice 4 (2026-12-27).** The Continue cause "Not for FluidNC yet" of ux-notes 9.6 is not built (FluidNC runs
  as GRBL). The save dialog's type line, a browser check of the pick and of Marlin's missing footer, and the Smoothie laser
  footer's absence of Focus and Set origin were not looked at (tester checklist 9.10). The pick order is `Dialect::ALL`
  (GRBL, grblHAL, Smoothieware, FluidNC, Marlin). Resolution: the tester's checklist with a browser. The pick's second line (11 px, truncated at about 212 px) may cut "Untested on hardware · no constant power" before the conflict word (the tooltip and the accessible name carry the full text): look at it in steps 1 and 4 of the checklist.
- **Slice 4 fix round 2 (architect, 2026-12-27).** (a) Closed in the final round: `machine_formats_core::laser::write` and
  `curvyo_laser_core::job::{write, write_with_air, write_with_marks}` return a `Result` (`CannotWrite`, the dialect's name and
  the lacks) and never turn constant power into dynamic or drop a home or air word; Export and Send still refuse first, by name.
  (b) Past 500 lines in slice 4 with no split: `curvyo-editor-wasm/src/session/output/view_json.rs`
  (504), `curvyo-laser-core/src/lib.rs` (502, the re-export list), `curvyo-laser-core/src/machine_profile.rs` (934 to 963, the three dialects of record 17), `curvyo-editor-wasm/src/session/machines/mod.rs` (525 to 533, the Output format pick's hidden sections), `curvyo-connector-core/src/machine/restart.rs` (503, from 484:
  the laser Continue gate `laser_not_continuable`). Resolution:
  a `refactorer` pass the next time each is touched. (c) `curvyo-connector-core/src/virtual_smoothie/mod.rs` `Burn.target:
  [f64; 3]` is bare millimetres in a `-core` crate, as `Executed.target` is, and `Burn.power` and `Executed.power` are bare `f64` fractions: same row as the point newtype above (a `Millimetres` and a power-fraction newtype when that row is paid).

## What bkdk slice 5 leaves (`specs/bkdk-canonical-machine-interface`, ADR myjw, 2026-12-27)

- **No GP-GL fake cutter.** HPGL has the `hpgl_fake` example and CutcutGo the virtual GRBL, but a GP-GL send is shown only by
  `curvyo-connector-io` `gpgl/controller.rs`'s tests and by Export's bytes. Resolution: a GP-GL fake next to `hpgl_fake` (or in
  `curvyo/machine-simulations`) when a customer GP-GL cutter needs an end-to-end check.
- **The formats crate's own debts live in its repository (the cut, 2026-12-27).** *Percent stays `u8`*, the public-API
  follow-ups, the doc comments that cite Curvyo and the 16 functions over 60 lines are in `docs/technical-debt.md` of
  https://github.com/curvyo/machine-formats; a fix there is a release and a tag bump here (ADR g155 decision 8).
- **Each plotter export copies the job's points once** (the conversion to `PlotterJob`). Accepted while
  `family_effect_budgets` and `plotter_send_budget` pass. Resolution if one fails: the conversion borrows the pieces.

## What bkdk slice 2b leaves (`specs/bkdk-canonical-machine-interface`, ADR 0hq1, 2026-12-27)

- **The laser move walk mirrors `from_laser_program`'s emission.** `curvyo-laser-core/src/job_write_outputs.rs`
  `move_starts` knows what each move becomes in the body: one instruction, a `RasterLine` or one `Feed` per run, and
  nothing for a block-less burn. A change of that rule in the crate shows only in the S2b-C3 goldens. Owed by
  `curvyo/machine-formats`: `from_laser_program_mapped`, with per-move starts as `from_spindle_job_mapped` has. That is
  an additive fn in a 0.1.x tag; then the walk goes here. The CNC side mirrors the crate writer's rule for moves that write
  nothing the same way (`curvyo-cnc-core/src/gcode/canonical_outputs.rs` `dropped()`), owed by the same `curvyo/machine-formats`
  change (`from_spindle_job_mapped` with the dropped moves marked); the tag pin and the S2b-C3 goldens catch a drift at a bump.
- **Export of a job with an operation output needs the connector.** The output list lives only in the connector's
  config, which the session holds in memory (Frage hcqq B); the page copy has the air's entry only (C28 decision 8).
  Offline, such a job's export is refused by name. Resolution: none planned while hcqq B stands.
- **A pin by hand in a feed hold waits for the controller to take its lines.** While a sent job line is unanswered, a
  hand pin word answers `Busy`. In a long job the planner is full, so this is the usual case outside a tool-change
  hold. Resolution: none in the GRBL protocol (`M64` is no real-time command); a board report of free planner blocks
  would only say when.
- **The virtual GRBL's grblHAL words are not firmware.** `--grblhal` takes `M62` to `M68` as the grblHAL wiki describes
  them. Whether a real board applies `M64` in a hold, and what it does with the pins at a reset, stays Not verified.
- **Send translates a job with an output twice**: once in the session as the check (0hq1 decision 4), once at the
  connector. For a large raster job that is a second full translation on the press. Resolution: measure it in the CPU
  time suite when a job with an output enters it; drop the check for a connector that refuses by operation itself.
- **A restore failure is told from a hook that failed in the job by this app's own presses (bkdk slice 2b, Q8; fix round 1).**
  The connector's `addon_failure` carries no word for "the Resume could not set an output back": a pin's id ("output 3")
  is always a restore, a hook's id is one only after this app pressed a hand switch in the hold and then Resume
  (`LinkEntry.handSwitched`, `MachineControls`). Another app's Resume that fails to restore shows the in-job wording
  ("Paused: relay hook failed"). The line names the output's config name from the Outputs view (ux-notes 11.6).
  Resolution: an additive `Status.addon_failure.restore` flag with a golden, when a second app needs it.
- **The "Update the connector for outputs" sign for pins and holds is not built (bkdk slice 2b, Q8).** `Addons.pins` is left
  out when empty, so its presence cannot say that a connector reads the slice 2b readout (ux-notes 11.5 item 2). An older
  connector answers a pin or a held hook with `NotForController` or `Busy`, shown as "Not switched: <its words>". Resolution:
  a feature sign in `Welcome` (additive) when an older connector is still in use.
- **The tool-change hold of S2b-C15 (d) is proven at a plain `M0` hold (bkdk slice 2b, Q8).** The end-to-end test holds at an
  `M0` of the job, which the hub treats as a program stop; a hold under a changer plan with two tools has its own tests
  (`acceptance_3q0n_s9_tester.rs`) but none that also switches an output by hand. Resolution: one test when a board needs it.
- **Sizes slice 2b left over 500 lines or 60 lines (architect review, 2026-12-27).** Modules: `curvyo-editor-wasm/src/session/machines/config_link/outputs.rs`
  (581), `curvyo-editor-wasm/src/session/operations/settings_view.rs` (633, was 622), `curvyo-connector-core/src/message/mod.rs` (936, was 885; 890 before cac8 slice 4),
  `curvyo-editor-wasm/src/session/machines/config_link/mod.rs` (521, was 518), `curvyo-editor-wasm/src/session/output/view_json.rs` (516, was 506),
  `curvyo-editor-wasm/src/session/output/operation_outputs.rs` (502),
  `curvyo-connector-core/src/machine/event.rs` (519), `curvyo-connector-io/src/grbl/replies.rs` (504, was 476), `curvyo-connector-core/src/virtual_grbl/parse.rs` (652, was 578). Functions: `cnc/view_json.rs`
  `cnc_view` (117), `output/view_json.rs` `output_group_view` (100, was 76 on main), `config_link/outputs.rs` `machine_outputs` (about 110) and `row_of` (about 92), `cnc/export.rs` `cnc_written` (about
  80, down from 111 by moving the outputs block to `cnc_with_outputs`),
  `connector_stand_in.rs` `connector_takes_with` (80), `grbl/replies.rs` `on_answer` (74, was 71), `virtual_grbl/parse.rs` `parse_line_for` (91) and `read_block` (83). `switch_output` and `translate_outputs` were split in the fix rounds.
  Resolution: split each with the next change in that file (the rule of the row above); no behaviour change.

- **Sizes cac8 slice 4 grew (architect review, 2026-12-27).** The tool table adds one message family, its hub arm, its
  `curvyoctl` verb and its admin-log lines to modules that were already over 500 lines: `curvyo-connector-io/src/admin_log.rs`
  (677 to 702, 784 since `0177` with its three machine lines), `curvyo-connector-ctl/src/args.rs` (620 to 637), `curvyo-app/src/connector.rs` (1193 to 1201; `0177` split both, to `args/` and `connector_pairing.rs` with
  `connector_watch.rs`), `frontend/src/hooks/useWorkbenches.ts` (554 to 568) and `frontend/src/lib/connectorLink.ts` (670 to 682). The slice's
  own code is split for size (`record_calls.rs`, `tool_table/{edit,numbers,view}.rs`, the four ToolsTab files).
  Counts of the other modules the slice touched, each one more arm, call or wiring line in a flat table: `curvyo-editor-wasm/src/session/machines/config_link/mod.rs`
  (521 to 522; the row above), `curvyo-editor-wasm/src/session/machines/mod.rs` (537; the row above gives 533), `curvyo-app/src/main.rs`
  (552, the `connector_tool_table_command` registration; no older row) and `curvyo-editor-wasm/src/session/mod.rs` (2629 to 2634; the older rows give its history).
  `0177` tasks 3.6 and 3.7 moved these again: `connectorLink.ts` 598 (split with task 3.7b), `connectorTransport.ts` 621,
  `connectorText.ts` 792, `useWorkbenches.ts` 591, `curvyo-connector-io/src/client.rs` 623 (its machine part is `client/machines.rs`).
  Resolution: the refactorer chores named for each file above; no behaviour change.

- **grblHAL's Tool state is tested on the bench's double only (0161 CN41, 2026-12-27).** A grblHAL job's `T<n> M6` now shows as the
  tool-change hold (Paused, "Tool change: T<n>"); Resume sends `~`, Stop resets at once. Seen as a stall in the simulator pass
  (matrix D1: `Controller state: Tool`, Running for 150 s). Facts taken from the grblHAL wiki and that pass, not from a board:
  grblHAL ignores `!` in the Tool state; `~` ends it; `$341` modes with a touch-off or probe move on their own and are not covered;
  whether a jog is taken in the Tool state is not known, so the controller offers none there. The `M6` the n-th hold belongs to is the
  n-th `M6` line of the prepared job (a restart from a line counts from its entry lines, which write no `M6`).
  Resolution: run the job against the machine-simulations grblHAL mill row once more; a board report of the Tool state.

- **The virtual Duet pauses far slower than RepRapFirmware, so Stop looks unconfirmed (matrix D3, 2026-12-27).** The connector is right:
  RRF's `M0` cancels only a paused print ("Pause the print before attempting to cancel it", `GCodes2.cpp` case 0), so Stop writes
  `M25`, waits for `paused`, then `M0` (`duet/run/end.rs`), and polls `state.status` meanwhile; it gives up after `STOP_WAIT` (20 s).
  RRF's `M25` (`DoAsynchronousPause`, `Move::PausePrint`) skips the moves still queued and stands after the running move decelerates.
  The double (`virtual_duet/job.rs`) shows `paused` only once its whole 15-block planner has run out: the simulator mill job ran about
  3 s per move (97 moves in 304 s), so a full queue takes about 45 s, over the 20 s. The Stop then ended `NoController` and the double
  kept moving to the end of its queue. Derived from that log and the source, not re-measured. On a real Duet the pause is a
  deceleration, so the 20 s is not reached; if it were (a board that never shows `paused`), no `M0` goes out and the board stands
  paused, not moving. No production change.
  Resolution: let the double's `M25` drop the queued blocks as RRF does (core crate, with its own tests), then re-run D3.

- **A session's socket has no write timeout (0177 architect review, 2026-12-31; older than the story).** A client that never
  reads fills its TCP window; the connection's thread then blocks in the write, keeps its slot, and a revoke of its token
  cannot close it before the client goes. It holds no lock of a machine, so jobs run on. Trigger: the first report of a
  connector that has no free slot. Resolution: a write timeout on the LAN socket that ends the session, with a test whose
  client does not read.

- **Sizes 0140 grew (architect reviews of 3a and of the branch, 2026-12-31).** The looped frame adds two messages, three events, one
  command and the frame capability to modules that were already over 500 lines (the rows above give their history):
  `curvyo-connector-core/src/message/mod.rs` (939, was 915), `curvyo-connector-io/src/session.rs` (816, was 798),
  `curvyo-connector-io/src/hub.rs` (764, was 736; the frame holder's claim under the message's lock) and
  `curvyo-connector-core/src/machine/event.rs` (546, was 526). Slices 1, 2, 4 and 5 crossed 500 in
  `curvyo-editor-wasm/src/wasm_output.rs` (531, was 456) and `curvyo-laser-core/src/job_moves.rs` (502, was 500), and grew
  modules already over it: editor-wasm `session/key_table.rs` (795, was 713), `session/keys.rs` (1601, was 1582),
  `session/output/view_json.rs` (539, was 516), `session/machine_pane/points.rs` (551, was 537), `session/machines/fields.rs`
  (766, was 756), `session/machines/values.rs` (546, was 540), `session/manufacturing/machine.rs` (618, was 617); ui-core
  `nudge.rs` (645, was 596), `history_names.rs` (855, was 833), `step_scope.rs` (632, was 614); connector-core `machine/mod.rs`
  (602, was 589); connector-io `client.rs` (605, was 599), `gpgl/controller.rs` (518, was 517); document-core `history/rows.rs`
  (590, was 572), `lib.rs` (702, was 694), `manufacturing.rs` (808, was 800); laser-core `grid_layout.rs` (668, was 650),
  `machine_profile.rs` (975, was 963), `lib.rs` (517, was 504), `job_gate.rs` (512, was 508), `machine_profiles.rs` (581, was 579);
  app `connector.rs` (1209, was 1205), `main.rs` (559, was 553). The slice's own
  rules are in new modules (`machine/frame_loop.rs`, `grbl/frame_lap.rs`, `hub/frame_loop.rs`, `curvyo-app/src/connector_frame_loop.rs`);
  `fake_controller.rs` went back under 500 (407) by moving its tests to `fake_controller/tests.rs`. The merge with `0177` split
  `hub.rs`, `session.rs` and the app's `connector.rs`, so their counts above no longer hold.
  Resolution: split each with the next change in that file; no behaviour change.

- **A loop's replacement may run a few laps late on a real GRBL (0140 criterion 4, architect review of 3a, 2026-12-31).** The GRBL
  driver appends the next lap as soon as the last line of a lap is written (`grbl/frame_lap.rs`), so GRBL's planner (about 15
  moves) and its 128-byte input buffer can hold up to about three rectangle laps ahead; a replacement then starts after those,
  not at the end of the lap that runs. The simulator plans nothing ahead, so it cannot show this, and no board was measured.
  Resolution: measure on a real GRBL; if too slow, hold the next lap back by the planner's free blocks (`Bf:` in the status
  report) so at most one lap waits.
