# Build performance: measurements, causes, measures

Measured 2026-11-29 on `navi` (6 cores, 15 GB RAM, btrfs with `compress=zstd:1`) at `ef9e3712e`
(`story/stroke-burn`, same tree as `main` after PR #539), rustc 1.99.1, `CARGO_BUILD_JOBS=3`,
nextest `--test-threads 3`. `target/` did not exist at the start, so every step below is a cold
build and its disk use is attributable. Sizes are `du` (apparent); btrfs compression stores about
55 % of that.

**In one sentence:** the build is slow and large because the workspace links 1 125 integration
test binaries (one per file under `tests/`), each a full static copy of its crate's dependency
tree. One test binary per crate fixes most of it (done, §7). blaze (§5) does not run on this machine yet.

## 1. Measured state

### Cold gate (CLAUDE.md §7), in gate order

| Step | Wall time | `target/` after |
|---|---|---|
| `cargo clippy --workspace --all-targets` | 339 s | 4.3 GB |
| test binaries (`cargo nextest run --workspace --no-run`) | 1 086 s | 102.0 GB |
| `cargo doc --workspace --no-deps` | 34 s | 102.7 GB |
| wasm (`cargo build --target wasm32-unknown-unknown --release -p curvyo-editor-wasm`) | 315 s | 103.8 GB |
| `cargo nextest run --workspace` (run only, 19 128 tests) | 394 s | 103.8 GB |
| **Sum** | **36 min** | **104 GB** |

### What the 104 GB are

| Part | Size |
|---|---|
| 1 155 test executables in `target/debug/deps` | 86.7 GB |
| `target/debug/incremental` (one directory per test binary and lib) | 12.9 GB |
| `.rlib` + `.rmeta` of all 765 packages | 2.5 GB |
| `target/wasm32-unknown-unknown` | 1.0 GB |
| `target/doc`, `target/release` (build scripts, proc macros of the wasm build) | 0.5 GB |

Test executables by crate: `curvyo-editor-wasm` 355 files, about 141 MB each;
`curvyo-document-core` 234; `curvyo-ui-core` 154; these three own 743 of the 1 125 test targets
and about 85 % of the bytes. One `curvyo-editor-wasm` test executable (157 MB) is 52 % DWARF
(line tables of the workspace crates plus the full debug info `std` ships with), 21 % symbol
table, 27 % code.

After the rebuild measurements below `target/` stood at 145 GB, without any source change:
`cargo ... -p <crate>` resolves other dependency features than `--workspace` does, so it builds a
second copy of that crate's dependencies, libraries and test binaries. Three `-p` runs added
616 duplicate executables (37 GB) and 20 GB of `incremental/`.

### Rebuild after touching one `src/lib.rs` (warm tree)

`touch` only; a real edit costs more inside the edited crate.

| Command | `curvyo-laser-core` | `curvyo-geometry-core` | `curvyo-document-core` |
|---|---|---|---|
| `cargo check --workspace --all-targets` | 45 s | 56 s | 84 s |
| `cargo clippy --workspace --all-targets` | 48 s | 46 s | 71 s |
| `cargo nextest run -p <crate> --no-run`, first time (builds the `-p` copy) | 93 s | 79 s | 123 s |
| same, second time | 15 s | not measured | not measured |
| `cargo nextest run -p <crate>` (run only) | 5 s | 34 s | 20 s |
| `cargo nextest run --workspace --no-run` (the gate) | 518 s | 566 s | 871 s |
| wasm build (`npm run build:wasm`, also `predev`) | 154 s | 163 s | 190 s |

No-op: check 2 s, clippy 2 s, test build 19 s, wasm 0.5 s. Touching `curvyo-editor-wasm/src/lib.rs`
alone rebuilds its 355 test binaries in 766 s.

So one changed line in `curvyo-document-core` costs about 27 min of gate (71 s clippy + 871 s test
build + 394 s test run + 34 s doc + 190 s wasm + frontend), of which the test binaries are more
than half.

### Other directories

| Directory | Size | Note |
|---|---|---|
| `.projectatlas/` | 2.9 GB | 1.3 GB of it an unmerged SQLite WAL |
| `curvyo-image-core/fuzz/target` | 1.5 GB | fuzz builds |
| `frontend/node_modules`, `frontend/dist` | 0.3 GB | |
| `~/.cargo` (registry 1.5 GB, git 0.2 GB) | 1.8 GB | |
| `~/.rustup/toolchains` | 7.2 GB | nine toolchains; Curvyo needs 1.99.1, Tracyo 1.99.0 |
| `~/tracyo/target` | 16.2 GB | other project |

## 2. Causes

1. **1 125 test binaries.** Cargo makes one executable per file in `tests/`. Each compiles alone
   and links its whole tree statically (`curvyo-editor-wasm`: 365 packages, including `loro`,
   `rten`, `image`, `naga`). In the cold test build they take 2 151 of 3 243 unit-seconds (66 %);
   all 360 dependencies together take 641, the workspace libraries 110. Any library change
   relinks every test binary downstream of it.
2. **`curvyo-document-core` is under everything.** Ten crates depend on it directly, so a change
   there rebuilds 1 000+ test binaries. The graph is otherwise shallow
   (`document → geometry → laser/generators → ui → editor-wasm`).
3. **`-p` and `--workspace` do not share artefacts** (feature unification, see above). The rule
   "during work only the affected crates" doubles the affected crate's artefacts on disk.
4. **The wasm build is always release with fat LTO and one codegen unit** (`[profile.release]`).
   Right for the shipped module, but `npm run dev` runs it too (`predev`): the last crate alone
   takes 100 s after any Rust change.
5. **Each workspace crate is compiled five ways per gate**: clippy metadata, dev library, test
   library, rustdoc, wasm release; dependencies three ways (check, dev at `opt-level = 3`, wasm
   release). This is inherent to the gate, not a defect.

Not causes: the linker (rustc 1.99 already links with LLD on Linux, checked in the `.comment`
section); `vectrace` (10 s in the wasm build); the image and AI crates (`rten` 51 s, `image` 19 s,
cold only); duplicate versions (56 packages in two or three versions, almost all in the Tauri/GTK
tree, cold only); proc macros and build scripts (57 and 142, cold only; one workspace `build.rs`,
`curvyo-app`); debug info of dependencies (already off).

## 3. Experiments (throwaway, tree left clean)

**One test binary per crate.** A generated `tests/zz_merged_experiment.rs` that only lists the
existing files as modules (`#[path = "x.rs"] mod x;`), built, measured, deleted:

| Crate | Separate binaries | One binary |
|---|---|---|
| `curvyo-laser-core`, 62 files: size | 5.1 GB | 88 MB |
| `curvyo-laser-core`: rebuild after touching the lib | 15 s | 2.4 s |
| `curvyo-editor-wasm`, 354 of 355 files: size | about 44 GB | 301 MB |
| `curvyo-editor-wasm`: rebuild after touching the lib (with the unit-test binary) | 766 s | 26 s |
| `curvyo-editor-wasm`: first build of the merged binary | (part of the 1 086 s) | 38 s |

All 659 laser tests passed in the merged binary. One `curvyo-editor-wasm` file did not compile as a
module (`test_grid_materials_view_contract.rs` calls `crate::birch()`); nothing else needed a
change.

**Wasm without LTO** (`CARGO_PROFILE_RELEASE_LTO=off`, 16 codegen units, incremental):

| Touch | release (today) | no LTO |
|---|---|---|
| `curvyo-laser-core` | 154 s | 15 s |
| `curvyo-document-core` | 190 s | 16 s |
| `curvyo-editor-wasm` | 99 s | 8 s |
| module size before `wasm-bindgen` | 33.5 MB | 44.4 MB |

Runtime speed of the no-LTO module was not measured.

## 4. Measures, ranked

| # | Measure | Expected gain | Effort, risk |
|---|---|---|---|
| 1 | One integration-test binary per crate (`tests/all.rs` or `tests/it/main.rs` listing the files as modules), first `curvyo-editor-wasm`, `curvyo-document-core`, `curvyo-ui-core` | Measured on two crates: size and relink time fall by a factor of 30 to 60. Projected: `target/debug` from 100 GB to under 10 GB, cold test build from 18 min to about 5, gate rebuild after a core change from 9-15 min to 1-2 (projection, not measured end to end) | Mechanical, a refactorer task. Binary ids and test paths change, so the nightly list in `.config/nextest.toml`, the test names in the `performance budgets` CI job and `docs/guides/test-suite.md` are rewritten in the same PR. A compile error in one test file then blocks the crate's whole binary. Budget binaries can stay separate so the name filter keeps working |
| 2 | A `wasm-dev` profile (inherits `release`, `lto = "off"`, `codegen-units = 16`, `incremental = true`) used by `predev` only; gate, CI and release keep `release` | 154-190 s → 15 s per Rust change in `npm run dev` (measured) | Small. The dev module is 11 MB larger; its runtime speed is unmeasured |
| 3 | Stop the `-p` duplicates. After #1, work with `cargo nextest run --workspace -E 'package(<crate>)'` (same artefacts as the gate); alternative `cargo-hakari` | Removes the second copy (37 GB after three `-p` runs today) and the first-time rebuild (79-123 s) | The rule is a doc change. `cargo-hakari` adds a workspace-hack crate (ADR, new CI check), not needed if the rule holds |
| 4 | Cleaning routine: `cargo clean` after a toolchain bump and when `target/` passes a limit; `cargo sweep --time 14` for stale hashes | Bounded disk; after #1 a clean build is cheap enough to do often | None |
| 5 | `[profile.dev] debug = false`, `strip = "debuginfo"` | Test executables 52 % smaller (measured with `strip`); link time not measured | Backtraces lose line numbers (the panic location stays). Mostly moot after #1 |
| 6 | Split `curvyo-editor-wasm` and `curvyo-ui-core` (their unit-test builds take 92 s and 91 s cold) | Seconds per edit in those crates | New crates need ADRs; only if still slow after #1 |
| 7 | `sccache` | Little: it caches neither incremental workspace crates nor links; it would save part of the 641 unit-seconds of dependencies on a cold build only | Extra cache on disk |
| 8 | `mold` / `wild` | Little: LLD is already in use, and after #1 there are 24 links instead of 1 125 | Extra tool per machine |
| 9 | Cranelift backend for dev builds | Not available: still a nightly-only preview component; the toolchain is pinned to stable 1.99.1 | - |
| 10 | Cargo `feature-unification = "workspace"` | Would replace #3, but is still unstable (`-Zfeature-unification`) | - |
| 11 | Dependency `opt-level` in dev lower than 3 | Faster cold build of dependencies, slower tests (19 128 tests run in 394 s today) | Keep as is |
| 12 | blaze (indexable-inc), a Rust compiler with function-level rebuilds | Would be the largest gain for the inner loop, but does not run on `navi` today (§5) | Retry costs an install; the gate stays with cargo |
| 13 | Bazel with `rules_rust` (or Buck2) | None over tuned cargo on one machine (§5) | Very high |

## 5. blaze (indexable-inc): not now

The customer meant <https://github.com/indexable-inc/blaze>, not Bazel. Read and tried on
2026-11-29.

**What it is.** A replacement for `cargo build/check/run/test` that compiles Rust itself: its
own front end (rust-analyzer's parser), Cranelift code generation, its own linker, records of
compiled functions kept in a store, so an edit recompiles only the changed functions. No rustc
runs. MIT or Apache-2.0. First commit 2026-10-19, releases every few days, version 0.x.

**What it would address.** Exactly the cost measured here: rustc recompiling whole crates and
the linker relinking test binaries. If it worked on this workspace, rebuilds after an edit would
be seconds, also against the 51-70 s that remain after the one-test-binary change.

**Why not now.**

- It does not run here. The current release (`0.20261127.0`) has no Linux x86-64 build. The last
  one that has (`0.20261122.0`) stops with "the pinned toolchain ... not there" (upstream issue
  2465, open). The release of 2026-10-30, installed by the workaround from that issue, checked
  `curvyo-laser-core` in 84 s (first run), but `blaze test -p curvyo-laser-core` failed twice:
  "the daemon's worker ended (signal: 9)", after 96 s and 55 s. No rebuild time could be measured.
  Its own documentation says Linux x86-64 has a release build that CI does not test, and upstream
  issue 1888 (open) reports that its linker links no executable on Arch Linux, which `navi` runs.
- It builds with its own pinned nightly (`nightly-2026-10-27`), whatever `rust-toolchain.toml`
  says. Curvyo pins stable 1.99.1 so that every machine and CI compile the same.
- It answers `build`, `check`, `run`, `test` and `clean` only: no clippy, no rustdoc, no nextest
  (the nightly list, test groups and timeouts of `.config/nextest.toml`), and wasm32 is "by hand"
  with its own code generator, no LTO, so `curvyo-editor-wasm` for the browser stays with cargo.
  Build scripts that link C (the Tauri/GTK tree of `curvyo-app`) are "not built yet" in v2.
- Its documentation says: "It's young. Keep `cargo check` or your CI as the final word." The
  gate of CLAUDE.md §7 would run unchanged with cargo, so blaze could only be a second, faster
  inner loop beside it, with a second store on disk (default budget 12 GiB).

**When to look again.** When a release has a tested Linux x86-64 build and `blaze test` passes
on one core crate. It needs nothing in the repository (no manifest or CI change), so a retry
costs an install and ten minutes. The trial left nothing behind: binaries, `~/.blaze`, the
project's `.blaze/` and `target/blaze` were removed.

**Bazel** (with `rules_rust`; Buck2 has the same shape) was looked at too, because "blaze" is
also the name of Google's build tool. No: it caches whole rustc and link actions, has no rustc
incremental compilation (`bazelbuild/rules_rust#3925` is open), so it would run the same
compile-and-link work as cargo; its cache pays off with many machines, not one; and it needs
`BUILD` files for 28 crates beside `Cargo.toml`, which Renovate and `cargo deny` still need.

## 6. Disk

Freed on 2026-11-29 after the customer's decision (§7): `target/` of Curvyo (145 GB apparent,
about 59 GB of real disk), `curvyo-image-core/fuzz/target` (1.5 GB), `~/tracyo/target` (16.2 GB)
and the toolchains 1.85.0, 1.88.0, 1.92.0, 1.95, 1.95.0 and `stable`. Kept: 1.99.1 (Curvyo),
1.99.0 (Tracyo) and `nightly` (the fuzz crate). Not touched: `.projectatlas` (a checkpoint or
`projectatlas init` would free its 1.3 GB WAL).

**Cleaning.** `target/` only grows: every toolchain bump and every changed dependency leaves the
old artefacts beside the new ones. Run `cargo clean` after a toolchain bump (the `channel` of
`rust-toolchain.toml` changes) and when `du -sh target` passes 60 GB; the whole gate fills about
21 GB from empty, and the cold test build after it takes six minutes. Nothing removes only the
stale part: `cargo sweep` works by age, not by toolchain or feature set.

## 7. Decisions (customer, 2026-11-29) and the result

| Question | Decision |
|---|---|
| BUILD-TESTBIN, one test binary per crate | A: all crates |
| BUILD-WASMDEV, a wasm profile without LTO for `npm run dev` | No: the wasm build always uses LTO |
| BUILD-CLEAN | B: `target/` of Curvyo and Tracyo, the fuzz `target/`, the old toolchains (done; `nightly` kept, the fuzz crate needs it) |
| BUILD-BAZEL | "blaze" meant <https://github.com/indexable-inc/blaze>: tried, not now (§5) |

Measure #1 is in: every crate has `tests/all.rs`, the files that measure time are in
`tests/budget.rs`, and the ten files the wasm job of CI runs by name stay binaries of their own
(`docs/guides/test-suite.md`, "Test binaries"). 1 125 test targets became 41. Measured the same
way on the same machine:

| | Before | After |
|---|---|---|
| Cold test build | 1 086 s | 359 s |
| `target/` after the cold test build | 102 GB | 13 GB |
| `target/` after the whole gate | 104 GB | 21 GB |
| Gate test build after touching `curvyo-document-core/src/lib.rs` | 871 s | 70 s |
| Gate test build after touching `curvyo-laser-core/src/lib.rs` | 518 s | 51 s |
| Test run, `--test-threads 3` | 394 s, 19 128 tests | 423 s, 19 157 tests |

The 29 more tests are the 23 guards (`every_test_file_is_in_a_test_binary`) and 6 that `main`
gained in between. Measure #3 is the rule in CLAUDE.md §7 and `docs/guides/test-suite.md` (one
crate's tests run with `--workspace -E 'package(<crate>)'`, not `-p`), measure #4 is the cleaning
paragraph of §6; #2 is declined.

## Sources

- blaze: <https://github.com/indexable-inc/blaze> (`README.md`, `docs/usage.md`, `docs/install.md`,
  `docs/support.md`, `docs/platforms.md`), issues 1888 and 2465
- rules_rust documentation: <https://bazelbuild.github.io/rules_rust/>, crate_universe
  <https://bazelbuild.github.io/rules_rust/crate_universe.html>
- rules_rust incremental compilation, open: <https://github.com/bazelbuild/rules_rust/pull/3925>
- Cargo unstable features (`feature-unification`):
  <https://doc.rust-lang.org/stable/cargo/reference/unstable.html>
- Cranelift backend status:
  <https://rust-lang.github.io/goals/2025h2/production-ready-cranelift.html>
