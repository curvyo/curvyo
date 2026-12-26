#!/usr/bin/env python3
"""Self-test of the image rules of `.github/workflows/release.yml` (Frage qa5n B, 2026-12-26).

The workflow cannot run here (no registry, no tag), so this reads the file and pins what the
decision says: a pre-release tag `v*-rc.*` pushes the version tag only, marked pre-release, a full
tag pushes only when no release blocker stands, there is never a `latest` tag, and only the
`cloud-image` job may write packages.

Run with `python3 -I scripts/test_release_workflow.py`.
"""

import re
import unittest
from pathlib import Path

TEXT = (Path(__file__).resolve().parent.parent / ".github/workflows/release.yml").read_text(encoding="utf-8")


def job(name: str) -> str:
    """The text of one top-level job (its two-space key to the next one)."""
    match = re.search(rf"^  {re.escape(name)}:\n(.*?)(?=^  \S|\Z)", TEXT, re.S | re.M)
    assert match, name
    return match.group(1)


class ReleaseWorkflow(unittest.TestCase):
    def test_a_pre_release_tag_pushes_the_version_only_and_marks_it(self):
        image = job("cloud-image")
        self.assertIn("[[ \"$REF_NAME\" == v*-rc.* ]]", image)
        self.assertIn('echo "tags=$image:$version" >> "$GITHUB_OUTPUT"', image)
        self.assertIn("org.curvyo.release-channel=pre-release", image)
        self.assertIn("index:org.curvyo.release-channel=pre-release", image)
        self.assertIn("labels: ${{ steps.version.outputs.labels }}", image)
        self.assertIn("annotations: ${{ steps.version.outputs.annotations }}", image)

    def test_a_full_tag_pushes_only_when_no_blocker_stands(self):
        image = job("cloud-image")
        self.assertIn('[ "$EVENT" = "push" ] && [ "$CLEAR" = "true" ]', image)
        self.assertIn("push: ${{ steps.version.outputs.push == 'true' }}", image)

    def test_no_latest_and_no_major_tag(self):
        self.assertNotRegex(job("cloud-image"), r"curvyo-sync-server:latest|\$image:latest|:\$major")

    def test_only_the_image_job_writes_packages(self):
        self.assertEqual(TEXT.count("packages: write"), 1)
        self.assertIn("packages: write", job("cloud-image"))
        self.assertNotIn("write", TEXT.split("jobs:")[0].split("permissions:")[1].splitlines()[1])

    def test_the_pull_request_run_pushes_nothing(self):
        self.assertIn('"$EVENT" = "push"', job("cloud-image"))


if __name__ == "__main__":
    unittest.main()
