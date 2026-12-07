# Contributing to Curvyo

Contributions are welcome. Curvyo is still far from alpha and moves very fast, so
please talk to us before you start anything large: open an issue and describe what
you want to change, otherwise your work may collide with what is already in flight.

## What helps most

- **People with a CNC mill.** Someone who can run real jobs, report what the machine
  does and help build and test the CNC side is worth more than any patch.
- **Other machines.** Laser cutters, cutting plotters and embroidery machines of any
  brand. Real test runs find what simulators cannot.
- **Bug reports, ideas and documentation.** Say what you make, on which machine, and
  what went wrong or is missing.

## How the project works

Most of the code is written by AI. The requirements, the vision and the tests are
written and decided by hand. A feature starts as a specification with acceptance
criteria in `specs/<id>-<slug>/specification.md`; the criteria are covered by tests,
and a change only counts when the full quality gate is green. You can contribute the
same way: a clear specification or a failing test is as valuable as code.

Read first: [`README.md`](README.md), [`CLAUDE.md`](CLAUDE.md) (the project rules, also
valid for people), [`specs/README.md`](specs/README.md) (all features and their status)
and [`docs/guides/git-workflow.md`](docs/guides/git-workflow.md).

## Making a change

1. Open or pick an issue and agree on the scope.
2. Fork the repository and create a branch: `story/<slug>` for a feature,
   `fix/<slug>` for a bug, `chore/<slug>` for everything else.
3. Everything in the repository is **English** (code, docs, commits, UI).
4. Write tests first for core logic. Follow the engineering rules in
   [`CLAUDE.md`](CLAUDE.md) §5 (no speculative traits or options, units as newtypes,
   `thiserror` in libraries, golden-file tests for file formats).
5. Commits follow Conventional Commits with the crate as scope, for example
   `fix(curvyo-svg-core): keep the stroke of clipped paths`. One pull request has 1 to
   5 self-contained commits. **Sign off every commit** (`git commit -s`), see
   "Developer Certificate of Origin" below.
6. Run the full gate once before you push:

   ```text
   cargo fmt --all --check
   cargo clippy --workspace --all-targets --message-format=short -- -D warnings
   cargo nextest run --workspace --status-level fail
   RUSTDOCFLAGS="-D warnings" cargo doc -q --workspace --no-deps
   cd frontend && npm run build:wasm && npx tsc -b --noEmit && npm test && npx oxlint
   ```

   During work run only the crates you touch:
   `cargo nextest run --workspace -E 'package(<crate>)'`
   ([`docs/guides/test-suite.md`](docs/guides/test-suite.md)).
7. Open a pull request against `main`. `main` changes only through pull requests with
   green CI. The description starts with **"What changes in the demo"**, then a
   **"Review guide"**: the central Rust files and what to look for, every dependency
   change with licence and reason, every docs change, and how to try it.

## New dependencies and large changes

A new dependency must have a permissive licence and pass `cargo deny`; justify it in
the pull request. A new crate, a change of the document format or a new platform or
framework needs an ADR first ([`docs/adr/index.md`](docs/adr/index.md)).

## Developer Certificate of Origin

Every commit carries a `Signed-off-by: Your Name <you@example.com>` line (`git commit -s`).
It states that you wrote the change or have the right to submit it under the project
licence, as in the [Developer Certificate of Origin 1.1](https://developercertificate.org/).
The `dco` check of every pull request fails when a commit has no sign-off with the author's
e-mail; fix it with `git rebase --signoff origin/main` and `git push --force-with-lease`.
You keep the copyright of your contribution; it is licensed to everyone under the project
licence. Commits made before 2026-12-07 are not signed off.

## Licence

Curvyo is licensed under AGPL-3.0-or-later ([`LICENSE`](LICENSE)). By submitting a
contribution you agree that it is licensed under the same terms.
