#!/usr/bin/env python3
"""Self-test of check_release_blockers.py: present, absent, commented, table form.

Run with `python3 -I scripts/test_check_release_blockers.py`.
"""

import io
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_release_blockers as crb  # noqa: E402

ID = "RUSTSEC-2023-0071"


def deny(*entries: str) -> str:
    body = "".join(f"    {e},\n" for e in entries)
    return f"[advisories]\nignore = [\n{body}]\n"


def audit(line: str) -> str:
    return f"steps:\n  - with:\n{line}\n"


NONE = audit("          # nothing is ignored here")


class Blockers(unittest.TestCase):
    def test_a_plain_string_in_deny_blocks(self):
        found = crb.blockers(deny(f'"{ID}", # why', '"RUSTSEC-2026-0620"'), NONE)
        self.assertEqual([(i, w) for i, w, _ in found], [(ID, "deny.toml")])

    def test_a_table_in_deny_blocks(self):
        found = crb.blockers(deny(f'{{ id = "{ID}", reason = "x" }}'), NONE)
        self.assertEqual([(i, w) for i, w, _ in found], [(ID, "deny.toml")])

    def test_absent_or_commented_does_not_block(self):
        self.assertEqual(crb.blockers(deny('"RUSTSEC-2026-0620"'), NONE), [])
        commented = "[advisories]\nignore = [\n    # \"" + ID + "\",\n]\n"
        self.assertEqual(crb.blockers(commented, NONE), [])
        self.assertEqual(crb.blockers("[bans]\n", NONE), [])
        self.assertEqual(crb.blockers(deny(), audit(f"          # ignore: {ID}")), [])

    def test_the_audit_workflow_blocks_too(self):
        found = crb.blockers(deny(), audit(f"          ignore: RUSTSEC-2026-0620,{ID}"))
        self.assertEqual([(i, w) for i, w, _ in found], [(ID, ".github/workflows/audit.yml")])

    def test_both_files_give_two_lines(self):
        found = crb.blockers(deny(f'"{ID}"'), audit(f"          ignore: {ID}"))
        self.assertEqual(len(found), 2)

    def test_main_prints_and_exits(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / ".github/workflows").mkdir(parents=True)
            (root / ".github/workflows/audit.yml").write_text(NONE, encoding="utf-8")
            (root / "deny.toml").write_text(deny(f'"{ID}"'), encoding="utf-8")
            out = io.StringIO()
            with redirect_stdout(out):
                code = crb.main(root)
            self.assertEqual(code, 1)
            self.assertTrue(out.getvalue().startswith(f"release blocked: {ID} ("), out.getvalue())
            (root / "deny.toml").write_text(deny(), encoding="utf-8")
            out = io.StringIO()
            with redirect_stdout(out):
                code = crb.main(root)
            self.assertEqual((code, out.getvalue()), (0, "no release blocker\n"))


if __name__ == "__main__":
    unittest.main()
