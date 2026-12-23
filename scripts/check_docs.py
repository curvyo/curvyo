#!/usr/bin/env python3
"""Checks the documentation tree: unique spec and ADR ids (old 4-digit numbers and the 4-character
random ids of `scripts/new_id.py`), unique Frage ids, every ADR file in the ADR index, the first
words of every `Status:` line in `specs/*/specification.md`, relative Markdown links that resolve,
and the constants table of the security document against the code (ADR rz9m decision 9). Run from
the repository root; exits 1 on any finding."""

import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(".")
# Numbers that were already used twice before this check existed (ADR 0013 was written twice).
KNOWN_DUPLICATES = {("docs/adr", "0013")}
# A spec folder or ADR file starts with a 4-character id: an old number (0001 to 0178) or a random
# id from `scripts/new_id.py` (0-9 a-z without i, l, o, u; always at least one letter).
ID = r"[0-9a-hjkmnp-tv-z]{4}"
# A question is defined once, as `**Frage <id> (`; old questions have 3-digit numbers and are not
# checked, new ones have a 4-character id with at least one letter.
FRAGE_DEFINITION = re.compile(r"\*\*Frage (" + ID + r") \(")
# The first words of a `Status:` line (see "Status values" in specs/README.md).
STATUS = re.compile(r"^\**(Draft|Ready|In progress|Done|Slices? \d|Part [A-Z]|Stage \d)\b")
# Specs whose Status line predates the allowed forms; their meaning is the owner's to restate.
LEGACY_STATUS = {"0064", "0118", "0144", "0151", "0169", "0170"}
LINK = re.compile(r"\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
FENCE = re.compile(r"^(```|~~~)")


def duplicate_numbers(directory: Path, pattern: str) -> list[str]:
    seen = defaultdict(list)
    for entry in sorted(directory.iterdir()):
        match = re.match(pattern, entry.name)
        if match:
            seen[match.group(1)].append(entry.name)
    return [
        f"{directory}: number {n} is used by {', '.join(names)}"
        for n, names in seen.items()
        if len(names) > 1 and (str(directory), n) not in KNOWN_DUPLICATES
    ]


def bad_status_lines() -> list[str]:
    problems = []
    for spec in sorted((ROOT / "specs").glob("*/specification.md")):
        if spec.parent.name.split("-", 1)[0] in LEGACY_STATUS:
            continue
        line = next(
            (l for l in spec.read_text(encoding="utf-8").splitlines() if l.startswith("Status:")),
            None,
        )
        if line is None:
            problems.append(f"{spec}: no `Status:` line")
        elif not STATUS.match(line.removeprefix("Status:").strip()):
            problems.append(f"{spec}: Status must start with Draft, Ready, In progress, Done, Slice n, Part A or Stage n")
    return problems


def adrs_missing_from_index() -> list[str]:
    index = (ROOT / "docs/adr/index.md").read_text(encoding="utf-8")
    problems = []
    for adr in sorted((ROOT / "docs/adr").glob("*.md")):
        if not re.match(r"^" + ID + "-", adr.name):
            continue
        if f"]({adr.name})" not in index:
            problems.append(f"docs/adr/index.md has no row linking {adr.name}")
    return problems


def duplicate_frage_ids() -> list[str]:
    seen = defaultdict(set)
    for base in ("docs", "specs"):
        for md in sorted((ROOT / base).rglob("*.md")):
            for match in FRAGE_DEFINITION.finditer(md.read_text(encoding="utf-8")):
                if not match.group(1).isdigit():
                    seen[match.group(1)].add(str(md))
    return [
        f"Frage {frage_id} is defined in {', '.join(sorted(files))}"
        for frage_id, files in seen.items()
        if len(files) > 1
    ]


def broken_links() -> list[str]:
    problems = []
    for base in ("docs", "specs"):
        for md in sorted((ROOT / base).rglob("*.md")):
            in_fence = False
            for number, line in enumerate(md.read_text(encoding="utf-8").splitlines(), 1):
                if FENCE.match(line.strip()):
                    in_fence = not in_fence
                if in_fence:
                    continue
                for target in LINK.findall(line):
                    if re.match(r"^[a-z][a-z0-9+.-]*:", target) or target.startswith("#"):
                        continue
                    path = target.split("#", 1)[0]
                    if path and not (md.parent / path).exists():
                        problems.append(f"{md}:{number}: link target {target} does not exist")
    return problems


# `specs/cac8` slice 3 (ADR qhxy, ADR 5wxg): the machine database's address is named only where the pin is
# kept and where the update runs, and no vendor-file (LightBurn device, Fusion) name is committed.
DATABASE_ADDRESS = "github.com/curvyo/" + "machine-database"
ADDRESS_HOMES = ("scripts/", "docs/", "specs/", "curvyo-connector-core/machine-database/")
VENDOR_FILE = re.compile(r"\.(lbdev|lbzip|f3d|f3z)$", re.IGNORECASE)


def tracked_files(root: Path = ROOT) -> list[str]:
    out = subprocess.run(["git", "ls-files"], cwd=root, capture_output=True, text=True, check=True)
    return out.stdout.splitlines()


def machine_database_rules(files: list[str], root: Path = ROOT) -> list[str]:
    """The database address stays out of code, workflows and settings; no vendor file name is tracked."""
    problems = []
    for name in files:
        if VENDOR_FILE.search(name):
            problems.append(f"{name}: a vendor device or Fusion file must not be committed")
        if name.startswith(ADDRESS_HOMES) or not (root / name).is_file():
            continue
        try:
            text = (root / name).read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        if DATABASE_ADDRESS in text:
            problems.append(f"{name}: names the machine database's address; only the PIN and the update script do")
    return problems


SECURITY_DOCUMENT = "docs/security/cloud-cryptography-and-data.md"
APPENDIX_HEADING = "## Appendix A. Constants checked against the code"
APPENDIX_ROW = re.compile(r"^\|\s*`([^`]+)`\s*\|\s*`([^`]+)`\s*\|\s*`(.*)`\s*\|\s*$")


# Every section heading the document must keep (the start of its line, so a heading's suffix may
# change). A lost heading means lost audited text (architect review 2 of yccg c2, must 1).
SECURITY_HEADINGS = (
    "## 1. How to read this document",
    "## 2. Primitives and parameters",
    "### 2.1 Domain-separation labels",
    "## 3. Keys and secrets",
    "## 4. Wire messages and stored records",
    "### E1 Sealed envelope",
    "### E2 Key wrap",
    "### E3 Keyring entry",
    "### E4 Relay frames",
    "### E5 Pairing messages",
    "### E6 Backup record",
    "### E7 Server files",
    "### E8 Desktop key file",
    "### E9 Browser key record",
    "### E10 Connector records",
    "## 5. Data inventory",
    "### 5.1 Server data directory",
    "### 5.2 Browser storage",
    "### 5.3 Desktop data directory",
    "### 5.4 Connector state directory",
    "### 5.5 Where a recovery code can go outside Curvyo",
    "## 6. What each party can see",
    "## 7. OpenID Connect data flow",
    "### 7.1 Deleting an account",
    "### 7.2 Desktop sign-in",
    "### 7.3 Start over and the old cloud space",
    "### 7.4 Start in this browser",
    "## 8. Threat model",
    "## 9. Known gaps",
    "## 10. Keeping this document true",
    "## 11. Discrepancies",
    "## 12. Transport encryption rule (normative)",
    "### 12.1 The rule",
    "### 12.2 Loopback and the two enforcement points",
    "### 12.3 Exceptions, one by one",
    "### 12.4 Audit of every network path",
    "### 12.5 Kubernetes with a TLS sidecar",
    APPENDIX_HEADING,
)


def security_headings(root: Path = ROOT, document: str = SECURITY_DOCUMENT) -> list[str]:
    """Each heading of `SECURITY_HEADINGS` starts a line of the document exactly once."""
    lines = (root / document).read_text(encoding="utf-8").splitlines()
    problems = []
    for heading in SECURITY_HEADINGS:
        count = sum(
            1
            for line in lines
            if line.startswith(heading) and not line[len(heading) : len(heading) + 1].isalnum()
        )
        if count != 1:
            problems.append(f"{document}: heading `{heading}` found {count} times, expected once")
    return problems


def collapse(text: str) -> str:
    return " ".join(text.split())


def security_constants(root: Path = ROOT, document: str = SECURITY_DOCUMENT) -> list[str]:
    """Each row of Appendix A names a file, a constant and its definition text; the constant must
    exist in the file (`const NAME` in Rust or TypeScript) with the same text right of `=` up to `;`
    (whitespace collapsed; a string literal is taken whole)."""
    lines = (root / document).read_text(encoding="utf-8").splitlines()
    if APPENDIX_HEADING not in lines:
        return [f"{document}: the Appendix A heading is missing"]
    problems = []
    for line in lines[lines.index(APPENDIX_HEADING) + 1 :]:
        row = APPENDIX_ROW.match(line)
        if not row:
            continue
        file, name, text = row.groups()
        path = root / file
        if not path.is_file():
            problems.append(f"Appendix A row {file} {name}: file does not exist")
            continue
        # A string literal is taken whole, so a `;` inside it (a header value) does not end it.
        found = re.search(
            r"\bconst\s+" + re.escape(name) + r'\b[^=]*=\s*("(?:[^"\\]|\\.)*"|.*?);',
            path.read_text(encoding="utf-8"),
            re.DOTALL,
        )
        if not found:
            problems.append(f"Appendix A row {file} {name}: no `const {name}` in the file")
        elif collapse(found.group(1)) != collapse(text):
            problems.append(
                f"Appendix A row {file} {name}: the document says `{collapse(text)}`, "
                f"the code says `{collapse(found.group(1))}`"
            )
    return problems


def main() -> int:
    findings = (
        duplicate_numbers(ROOT / "specs", r"^(" + ID + r")-")
        + duplicate_numbers(ROOT / "docs/adr", r"^(" + ID + r")-")
        + bad_status_lines()
        + duplicate_frage_ids()
        + adrs_missing_from_index()
        + broken_links()
        + security_constants()
        + security_headings()
        + machine_database_rules(tracked_files())
    )
    for finding in findings:
        print(finding)
    print(f"{len(findings)} finding(s)")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
