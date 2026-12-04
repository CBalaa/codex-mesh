#!/usr/bin/env python3
"""Replay native patches from the pinned tree using a temporary Git index.

Checks exact touched-file bytes and coverage without resetting the upstream
checkout, changing its real index, or launching another build.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--upstream", type=Path, default=ROOT / "upstream/codex")
    parser.add_argument("--evidence", type=Path, default=ROOT / ".mesh/native-patch-replay.json")
    args = parser.parse_args()
    baseline = json.loads((ROOT / "docs/UPSTREAM_BASELINE.json").read_text())["commit"]
    patches = sorted((ROOT / "patches").glob("*.patch"))
    if not patches:
        raise SystemExit("No native patches found")
    touched = set()
    for patch in patches:
        for line in patch.read_text().splitlines():
            if line.startswith("diff --git "):
                touched.add(line.split(" b/", 1)[1])
    with tempfile.TemporaryDirectory(prefix="codex-mesh-patch-index-") as temporary:
        env = os.environ.copy()
        env["GIT_INDEX_FILE"] = str(Path(temporary) / "index")

        def git(*arguments):
            return subprocess.check_output(["git", "-C", str(args.upstream), *arguments], env=env)

        git("read-tree", baseline)
        for patch in patches:
            git("apply", "--cached", "--check", str(patch))
            git("apply", "--cached", str(patch))
        for path in sorted(touched):
            expected = git("show", ":" + path)
            actual = (args.upstream / path).read_bytes()
            if expected != actual:
                raise SystemExit("Replayed patch differs from checkout: " + path)
    changed = set(subprocess.check_output([
        "git", "-C", str(args.upstream), "diff", "--name-only", baseline
    ], text=True).splitlines())
    uncovered = changed - touched
    if uncovered:
        raise SystemExit("Modified upstream files absent from patches: " + ", ".join(sorted(uncovered)))
    evidence = {"baseline": baseline, "checks": {"fresh_patch_application": True,
                "touched_files_match_checkout": True, "all_upstream_edits_covered": True},
                "files_verified": len(touched), "patches": [
                    {"name": patch.name, "sha256": hashlib.sha256(patch.read_bytes()).hexdigest()}
                    for patch in patches]}
    args.evidence.parent.mkdir(parents=True, exist_ok=True)
    args.evidence.write_text(json.dumps(evidence, indent=2) + "\n")
    print(json.dumps(evidence, indent=2))


if __name__ == "__main__":
    main()
