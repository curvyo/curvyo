# Test suite: classes, the pull-request gate, the nightly run

Measured 2026-11-28 on `main` (`5639ed54`): 19 172 Rust tests in 1 132 test binaries, 169 more
marked `#[ignore]` (benchmarks, measurements, fixture regeneration, run by hand). One debug run of
all of them costs 13 400 s of summed test time. 411 tests (2 %) cost 81 % of that.

## Where a test runs

| Run | Command | Runs |
|---|---|---|
| Local gate, pull request, push to `main` | `cargo nextest run --workspace` | the default profile: 18 748 tests, 6 min of test run on 12 cores (20 min before) |
| Nightly (02:30 UTC) and `workflow_dispatch` | `cargo nextest run --workspace --profile nightly` | every test, on ubuntu, windows and macos; windows leaves out the `budget` binaries (their clock is thread CPU time on Unix only, wall time there) |
| Nightly | the `performance budgets (release)` job | the time budgets, in a release build |
| Nightly | the `frontend e2e (nightly)` job | the frontend tests that drive a browser |

The nightly list is the `default-filter` in `.config/nextest.toml`. A failed nightly run is fixed
on `main` the next day; it blocks no pull request.

## Classes

By what a test is for (counts from the source, all crates):

| Class | Tests | Where |
|---|---|---|
| Acceptance, written by the tester from the spec | 7 778 | `tests/acceptance_*_tester*.rs` |
| Unit | 5 335 | `src/` |
| Integration, written with the code | 4 128 | `tests/*.rs` |
| Acceptance, written with the code | 1 560 | `tests/acceptance_*.rs` |
| Budget and CPU time | 311 | `tests/*budget*.rs`, `*cpu_time*`, `*interactivity*`, `*_cost` |
| Golden file | 184 | `tests/*golden*.rs` |
| Property | 42 | `tests/*prop*.rs` and `proptest!` blocks |

By cost, the classes that left the pull-request gate (debug build, summed test time):

| Nightly class | Tests | Time | Why not per pull request |
|---|---|---|---|
| Trace and text reading over whole pictures (0088, 0091, 0117, trace shapes) | 92 | 4 400 s | each test traces the same poster again for one more assertion; the fast tests of the same files stay |
| Pen walks of the Spiro pen (0110, 0115) | 13 | 1 900 s | thousands of pointer steps per test |
| Hostile sizes and limits (49 megapixels, 50 million dots, 5 000 pieces, 501 undo steps) | 23 | 1 490 s | the limit is one constant; the cost is the size |
| Budget binaries in a debug build | 223 | 1 340 s | they check no time in a debug build; the release job does |
| Other single slow tests | 22 | 890 s | 10 s or more each |
| Exhaustive sweeps and properties (every star, every interleaving, every pair of kinds) | 21 | 660 s | the fast cases of the same rule stay |
| Waits on a real serial port or child process (connector 0127, 0142) | 17 | 230 s | wall-clock deadlines, one at a time |

Three test files have no test left in the pull-request gate:
`curvyo-editor-wasm` `acceptance_0091_slice2_off_tester` and `stroke_to_path_parity`,
`curvyo-ui-core` `acceptance_0088_c16_tester`.

## Test binaries

Since 2026-11-29 a crate has one integration-test binary, `all` (`tests/all.rs`), that lists every
file of `tests/` as a module, so a test is named `<file>::<test>`. One file per binary was 1 125
links and 87 GB (`docs/guides/build-performance.md`). Beside it:

- `budget` (`tests/budget.rs`): the files that measure time.
- The files the wasm job of `ci.yml` runs by name (`[[test]]` in the crate's `Cargo.toml`).

Run one crate with `cargo nextest run --workspace -E 'package(<crate>)'` and one file with
`cargo nextest run --workspace -E 'package(<crate>) & test(/^<file>::/)'`. Not `-p <crate>`: it
resolves other dependency features than `--workspace`, so it builds a second copy of the crate's
libraries and test binaries beside the ones the gate uses (`docs/guides/build-performance.md` §1).

## Rules

- A new test that needs 10 s or more in a debug build goes into the nightly list in
  `.config/nextest.toml`, in the same pull request.
- A test that runs 90 s in the default profile is stopped and fails.
- A new file in `tests/` is listed in `tests/all.rs`; the test `every_test_file_is_in_a_test_binary`
  fails for a file that is in no binary.
- A file that measures time has `budget`, `cpu_time`, `_cost`, `interactivity` or `performance`
  in its file name; the nightly filter finds it by that name. It is added to the
  `performance budgets (release)` job as well.
- One test pins `CURRENT_FORMAT_VERSION` (`curvyo-document-core/tests/acceptance_0139_tester.rs`)
  and one pins `RECORD_FORMAT_VERSION` (`curvyo-laser-core/tests/material_records_v5.rs`). A slice
  that needs a version tests that its own field is refused in an older file, not the number.
- A step gate runs the nightly profile of every crate it touched, not only the default profile: a test of
  10 s or more is otherwise first seen in the nightly (`specs/s3ax-same-bytes-everywhere`, the fit guard).
- No platform maths in stored or exported values: every float function on the way to a stored or exported byte is a
  `libm::` call, in the test that builds the input too, so no golden is skipped or loosened for one system (ADR vtqk;
  clippy enforces it, `clippy.toml`).
- "The same bytes on every system" is proven by a hash or a bit-for-bit golden (`to_bits`) that runs natively
  on the three systems and in wasm, never by a comparison within a tolerance (ADR vtqk).

## Removed 2026-11-28

13 tests whose whole body was `assert_eq!(CURRENT_FORMAT_VERSION, 70)` (or the record version),
under names such as `format_is_47` or `the_format_is_50`: every format change edited all of them,
and none could fail for any other reason.
