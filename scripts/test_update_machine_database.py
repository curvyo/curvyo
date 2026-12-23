#!/usr/bin/env python3
"""Self-test of `update_machine_database.py` without a network: a synthetic release archive is taken,
the copy is checked against it, a hand edit and a missing file are found. Run:
`python3 -I scripts/test_update_machine_database.py`."""

import contextlib
import io
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import update_machine_database as u  # noqa: E402

COMMIT = "a" * 40
MACHINES_PY = '''
VALUE_TABLES = ["machine"]

def expand(entry):
    yield entry["id"], entry["machine"]["name"]["v"], {"machine": {"name": entry["machine"]["name"]}}, []
'''
ENTRY = 'schema = 1\nid = "acme-l10"\n[[sources]]\nid = "s"\ntitle = "Manual"\nurl   = "https://acme.example/l10"\n[machine]\nname = { v = "Acme L10", src = "s", at = "2026-01-01" }\n'


def archive(directory: Path, entry: str = ENTRY) -> Path:
    top = directory / "top"
    (top / "data/machines").mkdir(parents=True)
    (top / "scripts").mkdir()
    (top / "LICENSE").write_text("MIT\n")
    (top / "README.md").write_text("# data\n")
    (top / "scripts/machines.py").write_text(MACHINES_PY)
    (top / "data/machines/acme-l10.toml").write_text(entry)
    out = directory / "release.tar.gz"
    with tarfile.open(out, "w:gz") as tar:
        tar.add(top, arcname="machine-database-" + COMMIT)
    return out


def quiet(call, *args):
    with contextlib.redirect_stdout(io.StringIO()) as out:
        code = call(*args)
    return code, out.getvalue()


class Update(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name) / "repo"
        self.root.mkdir()
        self.archive = archive(Path(self.tmp.name))

    def update(self, ref="main"):
        return quiet(u.update, self.root, ref, self.archive, COMMIT)

    def test_the_hash_covers_path_length_and_bytes_in_path_order(self):
        a = u.sha256_of({"b": b"1", "a": b"2"})
        self.assertEqual(a, u.sha256_of({"a": b"2", "b": b"1"}))
        self.assertNotEqual(a, u.sha256_of({"a": b"2", "b": b"11"}))
        self.assertNotEqual(a, u.sha256_of({"a": b"2", "c": b"1"}))

    def test_an_update_writes_the_copy_the_pin_and_the_generated_files_and_check_passes(self):
        self.assertEqual(self.update()[0], 0)
        pin = u.read_pin((self.root / u.COPY / "PIN").read_text())
        self.assertEqual((pin["tag"], pin["commit"]), ("main", COMMIT))
        entries = (self.root / u.ENTRIES_RS).read_text()
        self.assertIn('("acme-l10.toml", r#"schema = 1', entries)
        self.assertIn('title = "Manual"', entries)
        self.assertNotIn("http", entries)
        self.assertNotIn("include_str", entries)
        self.assertIn("https://acme.example/l10", (self.root / u.COPY / "data/machines/acme-l10.toml").read_text())
        self.assertIn('"id": "acme-l10"', (self.root / u.COMBINATIONS).read_text())
        code, out = quiet(u.check, self.root, self.archive)
        self.assertEqual(code, 0, out)

    def test_urls_are_stripped_and_an_address_elsewhere_is_refused(self):
        self.assertEqual(u.without_urls('a = 1\nurl = "https://x.example"\nb = 2\n'), "a = 1\nb = 2\n")
        with self.assertRaises(SystemExit):
            u.without_urls('note = "see https://x.example"\n')

    def test_the_raw_literal_has_more_hashes_than_any_quote_run_inside(self):
        self.assertEqual(u.raw_literal("a"), 'r#"a"#')
        self.assertEqual(u.raw_literal('a"#b'), 'r##"a"#b"##')

    def test_a_version_tag_is_kept_and_anything_else_is_main(self):
        self.update("v3")
        self.assertEqual(u.read_pin((self.root / u.COPY / "PIN").read_text())["tag"], "v3")

    def test_a_hand_edit_a_missing_and_an_extra_file_are_each_found(self):
        self.update()
        entry = self.root / u.COPY / "data/machines/acme-l10.toml"
        entry.write_text(entry.read_text() + "# edited\n")
        code, out = quiet(u.check, self.root, self.archive)
        self.assertEqual(code, 1)
        self.assertIn("acme-l10.toml: differs", out)
        self.update()
        (self.root / u.COPY / "LICENSE").unlink()
        self.assertIn("LICENSE: missing", quiet(u.check, self.root, self.archive)[1])
        self.update()
        (self.root / u.COPY / "extra.txt").write_text("x")
        self.assertIn("extra.txt: unexpected", quiet(u.check, self.root, self.archive)[1])

    def test_a_changed_machines_script_is_not_run_in_check(self):
        self.update()
        marker = Path(self.tmp.name) / "ran"
        other = Path(self.tmp.name) / "other"
        other.mkdir()
        bad = other / "bad.tar.gz"
        top = other / "top"
        (top / "data/machines").mkdir(parents=True)
        (top / "scripts").mkdir()
        (top / "LICENSE").write_text("MIT\n")
        (top / "README.md").write_text("# data\n")
        (top / "scripts/machines.py").write_text(f"open({str(marker)!r}, 'w').write('x')\n" + MACHINES_PY)
        (top / "data/machines/acme-l10.toml").write_text(ENTRY)
        with tarfile.open(bad, "w:gz") as tar:
            tar.add(top, arcname="machine-database-" + COMMIT)
        with self.assertRaises(SystemExit):
            quiet(u.check, self.root, bad)
        self.assertFalse(marker.exists())

    def test_a_copy_without_a_pin_fails(self):
        self.assertEqual(quiet(u.check, self.root, self.archive)[0], 1)


if __name__ == "__main__":
    unittest.main()
