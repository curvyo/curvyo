#!/usr/bin/env python3
"""Fails while an advisory that blocks a release is ignored.

An ignored advisory is a decision for as long as it is a known, bounded risk; some are decisions
only until the next release. `BLOCKERS` names those. The check reads the `[advisories] ignore` list
of `deny.toml` and the `ignore:` value of `.github/workflows/audit.yml` and prints one line per
blocker found:

    release blocked: RUSTSEC-2023-0071 (ADR k68q decision 8: ...)

It exits 1 when there is one and prints `no release blocker` and exits 0 otherwise. The
`cloud-image` job of `.github/workflows/release.yml` runs it first and pushes the image of a full
release only when it passes (ADR k68q decision 8: "no Curvyo release ships while this ignore is
present unless the customer decides otherwise"; specs/yccg-cloud Frage qa5n B: a pre-release tag
`v*-rc.*` is pushed regardless).
Run with `python3 -I scripts/check_release_blockers.py`.
"""

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Advisory id -> why a release must wait while it is ignored.
BLOCKERS = {
    "RUSTSEC-2023-0071": (
        "ADR k68q decision 8: rsa 0.9 via openidconnect 4.1; remove the ignore when "
        "openidconnect resolves to rsa >= 0.10.0, or the customer decides otherwise"
    ),
}


def ignored_in_deny(text: str) -> set[str]:
    """The ids of `[advisories] ignore` in a `deny.toml`: plain strings or `{ id = ... }` tables."""
    entries = tomllib.loads(text).get("advisories", {}).get("ignore", [])
    ids = set()
    for entry in entries:
        if isinstance(entry, str):
            ids.add(entry)
        elif isinstance(entry, dict) and isinstance(entry.get("id"), str):
            ids.add(entry["id"])
    return ids


def ignored_in_audit(text: str) -> set[str]:
    """The ids of every uncommented `ignore:` line of a workflow file (comma separated)."""
    ids = set()
    for line in text.splitlines():
        match = re.match(r"^\s*ignore:\s*(.*?)\s*$", line)
        if match:
            ids.update(i.strip() for i in match.group(1).split(",") if i.strip())
    return ids


def blockers(deny_text: str, audit_text: str) -> list[tuple[str, str, str]]:
    """(id, where, reason) for every blocking advisory that is ignored, in id order."""
    found = []
    for advisory, reason in sorted(BLOCKERS.items()):
        if advisory in ignored_in_deny(deny_text):
            found.append((advisory, "deny.toml", reason))
        if advisory in ignored_in_audit(audit_text):
            found.append((advisory, ".github/workflows/audit.yml", reason))
    return found


def main(root: Path = ROOT) -> int:
    deny = (root / "deny.toml").read_text(encoding="utf-8")
    audit = (root / ".github/workflows/audit.yml").read_text(encoding="utf-8")
    found = blockers(deny, audit)
    for advisory, where, reason in found:
        print(f"release blocked: {advisory} ({reason}), ignored in {where}")
    if not found:
        print("no release blocker")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
