# CLAUDE.md

Curvyo: one vector app to draw, prepare and produce work on laser cutters, cutting plotters,
embroidery machines and CNC mills. Keep this file short; details live in `docs/`.

## 1. Language and reporting

- Everything in the repo is English (code, docs, commits, PRs, UI).
- Talk to the customer in German, informal "du".
- **Final reply to the customer: exactly three short lines.**
  1. 🟢/🟡/🔴 what changed and its status. 🟢 only with the exact check that was run; 🟡 not
     tested; 🔴 blocked or a guess.
  2. What the customer has to do ("nichts" if nothing).
  3. What is still left to do ("nichts" if nothing).
  Details go into PR descriptions, specs and plans, not into chat.
- **Questions** only when a decision is the customer's (§3). Format: own block
  `Frage <n> [<id>] (<KURZ-ID>): Titel`, options A/B/C, recommendation, default if unanswered.
  `<n>` counts up per session (1, 2, 3 ...) and is only there so the customer can answer
  ("2: A"); `<id>` is a random 4-character id from `scripts/new_id.py` and is the only name of
  the question in the repo (`Frage <id>` in specs, ADRs, PRs), never a running number.

## 2. Roles

| Who | Does | Does not |
|---|---|---|
| Customer | goals, scope, reads the checkpoint report, releases held PRs, decides `needs-customer` ADRs | code, tickets |
| Lead (main session) | plans, delegates, integrates, opens PRs, reports | product code beyond glue |
| `product-owner` | `specification.md`, backlog, criteria | `src/` |
| `architect` | ADRs, `adrs.md`, crate layout, guards §5 | features |
| `implementer` | `plan.md`, builds one story test-first | scope, criteria |
| `ux-engineer` | design system, UX notes, UI review | domain logic |
| `tester` | acceptance tests from the spec, full gate, PASS/FAIL | production code |
| `refactorer` | behaviour-preserving moves, renames, splits, dead-code removal | features, API or format changes |

Each role is a playbook in `docs/playbooks/<role>.md`; `.claude/agents/<role>.md` only sets model and
effort and points to it. Subagents give briefs and reports of at most ~30 lines plus file paths,
never spawn their own subagents, and never open PRs (the lead does).

## 3. Decide or ask

Decide without asking: anything inside an accepted story and reversible in one PR; naming,
module structure, tests, behaviour-preserving refactors; a permissive dependency that passes
`cargo deny` (justify it in the PR). Mark own choices **(Proposal)**, vetoable at the demo.

Ask the customer: new features or scope changes; ADRs on platform, UI framework, document
model, persistence/sync, plugins, licence, accounts/payment; anything with accounts, paid
content, telemetry or data leaving the machine; removing or changing accepted behaviour; the
one-line meaning of a new operation before it is built. Batch questions; never block on a
question with a safe default.

## 4. Workflow

One folder per feature, `specs/<id>-<slug>/`, `<id>` a random 4-character id from
`scripts/new_id.py`, never the next number (old `NNNN` folders keep their number; convention:
`specs/README.md`). A spec's status is only the `Status:` line in its own `specification.md`
(Draft, Ready, In progress, Done; there is no feature list):
`specification.md` (PO), `adrs.md` (architect), `ux-notes.md` (UX, if UI), `plan.md`
(implementer, tasks name their criteria).

1. **Ready**: spec, adrs and UX notes exist; open questions have defaults.
2. **Build**: `plan.md` first, then branch `story/<slug>`, tests first for core logic.
3. **Verify**: tester writes acceptance tests from the spec before reading the code, runs the
   full gate; UX review for UI; architect review for crates, public APIs, dependencies, format.
4. **PR**: one PR per slice, opened only when the customer can try it end to end. Invisible
   work (model, kernel, plumbing) is commits on the same branch, never its own PR. Spec gets
   `Status: Done (PR #n)` in the same PR
5. **Done**: CI green and review by someone other than the author; rebase-merge. The customer looks at it in the
   checkpoint report, not before the merge.

**PR description** (every PR): "What changes in the demo" first (plain list; "Nothing changes in
the demo." if so), then "Review guide": the 3-8 central Rust files and what to look for, every
dependency change with licence and reason, every docs/spec/ADR change, the `format_version`
change, how to try it. The customer reads the central `.rs`, `Cargo.toml`/`Cargo.lock` and
docs, not the TypeScript.

**Definition of Done:** every criterion covered by a test, gate green, docs updated, no new
`TODO` without an issue link, reviewed and merged.

**Factory** (https://github.com/curvyo/factory): an issue with the label `factory:ready` is built by an unattended
worker on an agent machine, which is the lead for that one issue and follows this file; it never merges its own PR and
never changes `factory:*` labels except to `factory:needs-customer` with its question on the issue. The PR description
additionally has `Closes #<issue>` and a line `How to try it: ...`.

**One checkout, one branch at a time** (no worktrees, nothing outside the project directory).
Agents in the same checkout build or test one at a time; only docs-only agents run in parallel.
Only one agent drives a browser.

**Request economy** (matters on per-request billed models, e.g. GLM via opencode, where `.claude/agents/`
is not used and `AGENTS.md` is this file): few large steps, no `head`/`tail` slicing, run a gate command
once into a file and search that; details in `docs/playbooks/tester.md`. Dispatch prompts name the playbook.

**Model per task** (role default in `.claude/agents/`, the lead overrides per dispatch):
Haiku for `tester`, `refactorer` and mechanical work (clean rebases, dependency/advisory
bumps, status rows, lint fixes in tests, watching CI); Sonnet (medium) for lead, `implementer`,
`product-owner` drafts, browser checks, frontend wiring after finished UX notes; Opus (medium)
for `architect`, `ux-engineer` and core logic (document model, format, geometry, text
engine, sync, when the lead builds it itself)

## 5. Engineering rules

- No trait without a second implementation (or a used test double), no generic without two
  concrete types, no new crate without an ADR, no speculative flags or options.
- One responsibility per module; its doc comment says it in one sentence without "and".
  Functions over ~60 lines or modules over ~500 lines are split or justified in the PR.
- `*-core` crates never depend on UI, platform or I/O crates; they use `#![forbid(unsafe_code)]`;
  `unsafe` elsewhere needs an ADR.
- Errors: `thiserror` in libraries, `anyhow` only in binaries. `unwrap`/`expect` outside
  tests only after `// invariant: ...`.
- Units are newtypes, never bare `f64`; every geometric comparison has an explicit tolerance.
- Every float function (`sin`, `pow`, `hypot` ...) is a direct `libm::` call, tests too; clippy bans the `std` methods (ADR vtqk).
- Every file-format importer/exporter has golden-file tests in `tests/fixtures/`.
- Timing tests measure thread CPU time (e.g. `curvyo-editor-wasm/tests/cpu_time/`), never wall time.

## 6. Architecture

- Core/platform split per `docs/guides/rust-workspace-blueprint.md` §1: domain logic lives in
  `*-core` crates with no filesystem, network, clock, threads or UI; callers pass everything in.
- Every `*-core` crate builds for `wasm32-unknown-unknown` (checked in CI).
- Machines: job and output formats in core, device communication in `-io` crates; one machine
  family at a time, no universal machine abstraction before the second family.
- `vectrace` (trace library, ADR 0048) is an external crate: https://github.com/curvyo/vectrace, a git
  dependency with a release `tag` in the workspace `Cargo.toml`, bumped by Renovate. Fixes go to that repo.
- `machine-formats-core` (machine writers and file formats, ADR g155) is an external crate: https://github.com/curvyo/machine-formats,
  pinned the same way. Dialect and format fixes go to that repo, then a tag, then a bump here.
- `kurbo` and `polycool` (ADR vtqk amendment 3) come from a fork on `libm`: https://github.com/curvyo/kurbo, a `[patch.crates-io]`
  git entry with a release `tag` in the workspace `Cargo.toml`, bumped by hand. It rewrites every inexact float call of
  kurbo 0.13.1 and polycool 0.4.0 to `libm`; fixes go to that repo, then a tag, then a bump here, and
  `curvyo-geometry-core/tests/kurbo_bits_golden.rs` must stay green.
- `loro` and the `loro-*` crates (ADR vtqk decision 16) come from a fork: https://github.com/curvyo/loro, a `[patch.crates-io]` git entry
  per crate with a release `tag` in the workspace `Cargo.toml`, bumped by hand. It writes Loro's hash-order tables in key order and
  carries an `lz4_flex` copy with the same match finder on every target, so `document.loro` and sync exports are the same bytes on every
  system; fixes go to that repo, then a tag, then a bump here, and `curvyo-document-core/tests/loro_bytes_golden.rs` must stay green.
- Project file: `format_version` is frozen; new content is a feature with a level, `docs/guides/format-features.md`
  (ADR dqvc). A story never bumps the number.
- Crate suffixes `-core`, `-app`, `-io`, plus `-wasm` (ADR 0001), `-server` (ADR 0004) and `-ctl` (ADR 0071).
  Layout: ADR 0011; ADR index `docs/adr/index.md` (new ADR files are `docs/adr/<id>-<slug>.md`, `<id>` from
  `scripts/new_id.py`); ADR format and CI structure
  `docs/guides/rust-workspace-blueprint.md`; requirements `docs/requirements.md`;
  UI rules `docs/design-system.md`; known debts `docs/technical-debt.md`.

## 7. Quality gate

Run the full gate once before every push (during work only the affected crates, with
`cargo nextest run --workspace -E 'package(<crate>)'`, never `-p`: `docs/guides/test-suite.md`);
push and open the PR only when green.
Tests of 10 s or more run only at night (`--profile nightly`; list and rules:
`docs/guides/test-suite.md`).

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets --message-format=short -- -D warnings
cargo nextest run --workspace --status-level fail
RUSTDOCFLAGS="-D warnings" cargo doc -q --workspace --no-deps
cd frontend && npm run build:wasm && npx tsc -b --noEmit && npm test && npx oxlint
```

## 8. Git and GitHub

- Never push to `main`, never force-push shared branches.
- **Never open a PR, issue or comment in a repository outside the `curvyo` organisation** (upstreams such as `loro-dev/loro`,
  `linebender/kurbo`): prepare the branch in our fork and the text, the customer posts it himself.
- Branches `story/<slug>`, `fix/<slug>`, `chore/<slug>`; Conventional Commits, scope = crate, signed off (`git commit -s`, DCO, ADR 0006).
- **Every commit is signed off** (DCO, checked in CI): `git commit -s`, and `git rebase --signoff` / `git cherry-pick -s`
  when commits are rebuilt or moved; the line is `Signed-off-by: <git user.name> <git user.email>`. Subagents too.
- 1-5 self-contained commits per PR; rebase-merge (`docs/guides/git-workflow.md`).
- **Every PR description ends with an "Origin" line**: `Origin: <hostname> · <branch> · <date>` (`hostname`; in a
  cloud session its session id), so parallel sessions on the same repo can be told apart. Commits stay as they are.
- `chore/` and `fix/` PRs merge without asking once CI is green. `story/` PRs merge once CI is green and a review by
  someone other than the author passed (in the factory: the `factory/review` status). A PR waits for the customer only
  if it changes a spec's requirements, carries a `needs-customer` ADR or the reviewer marks it security-relevant.
- Code navigation: ProjectAtlas MCP (`projectatlas init` once, `scan` after a pull or switch;
  see `docs/playbooks/atlas.md`).
