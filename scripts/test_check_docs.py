#!/usr/bin/env python3
"""Self-test of the constants check in `check_docs.py`: a correct row, a wrong text, a missing
constant and a missing file. Run: `python3 -I scripts/test_check_docs.py`."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_docs  # noqa: E402

DOCUMENT = "docs/security/cloud-cryptography-and-data.md"


def run(rows: str, source: str | None) -> list[str]:
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "docs/security").mkdir(parents=True)
        (root / DOCUMENT).write_text(
            f"{check_docs.APPENDIX_HEADING}\n\n| File | Constant | Defined as |\n|---|---|---|\n{rows}\n",
            encoding="utf-8",
        )
        if source is not None:
            (root / "a.rs").write_text(source, encoding="utf-8")
        return check_docs.security_constants(root, DOCUMENT)


class SecurityConstants(unittest.TestCase):
    def test_a_correct_row_passes(self):
        source = "pub const LIMIT: u32 = 4 *\n    1024;\nconst TAG: &[u8; 3] = b\"abc\";\n"
        rows = "| `a.rs` | `LIMIT` | `4 * 1024` |\n| `a.rs` | `TAG` | `b\"abc\"` |"
        self.assertEqual(run(rows, source), [])

    def test_a_string_holding_a_semicolon_is_taken_whole(self):
        source = 'const CSP: &str = "default-src \'self\'; img-src \\"x\\"";\n'
        rows = "| `a.rs` | `CSP` | `\"default-src 'self'; img-src \\\"x\\\"\"` |"
        self.assertEqual(run(rows, source), [])
        findings = run("| `a.rs` | `CSP` | `\"default-src 'self'\"` |", source)
        self.assertEqual(len(findings), 1)

    def test_a_different_text_fails_and_names_the_row(self):
        findings = run("| `a.rs` | `LIMIT` | `5` |", "const LIMIT: u32 = 4;\n")
        self.assertEqual(len(findings), 1)
        self.assertIn("a.rs LIMIT", findings[0])

    def test_a_missing_constant_fails(self):
        findings = run("| `a.rs` | `GONE` | `1` |", "const LIMIT: u32 = 4;\n")
        self.assertIn("no `const GONE`", findings[0])

    def test_a_missing_file_fails(self):
        findings = run("| `b.rs` | `LIMIT` | `4` |", None)
        self.assertIn("file does not exist", findings[0])


class SecurityHeadings(unittest.TestCase):
    def test_the_document_keeps_every_heading(self):
        self.assertEqual(check_docs.security_headings(), [])

    def test_a_lost_heading_fails_and_names_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "docs/security").mkdir(parents=True)
            kept = [h for h in check_docs.SECURITY_HEADINGS if not h.startswith("### E2 ")]
            (root / DOCUMENT).write_text("\n\n".join(kept) + "\n", encoding="utf-8")
            findings = check_docs.security_headings(root, DOCUMENT)
        self.assertEqual(len(findings), 1)
        self.assertIn("### E2 Key wrap", findings[0])


class MachineDatabaseRules(unittest.TestCase):
    def run_rules(self, files: dict[str, str]) -> list[str]:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name, text in files.items():
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text(text, encoding="utf-8")
            return check_docs.machine_database_rules(sorted(files), root)

    def test_the_address_is_allowed_only_in_its_homes(self):
        address = check_docs.DATABASE_ADDRESS
        ok = {"scripts/u.py": address, "docs/a.md": address, "specs/x/s.md": address,
              "curvyo-connector-core/machine-database/PIN": address}
        self.assertEqual(self.run_rules(ok), [])
        for bad in ("src/entries.rs", ".github/workflows/ci.yml", "renovate.json"):
            self.assertEqual(len(self.run_rules({bad: f"see https://{address}"})), 1, bad)

    def test_a_vendor_file_name_is_refused_but_a_lightburn_project_is_not(self):
        self.assertEqual(len(self.run_rules({"x/a.lbdev": ""})), 1)
        self.assertEqual(len(self.run_rules({"x/b.LBZIP": ""})), 1)
        self.assertEqual(len(self.run_rules({"x/c.f3d": ""})), 1)
        self.assertEqual(self.run_rules({"x/d.lbrn2": ""}), [])


if __name__ == "__main__":
    unittest.main()
