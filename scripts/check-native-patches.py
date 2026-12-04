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
    parser.add_argument("--prepare", action="store_true", help="Apply remaining patches only when touched files match an exact stack prefix")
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

        def matches_stage():
            for path in sorted(touched):
                result = subprocess.run(["git", "-C", str(args.upstream), "show", ":" + path],
                                        env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
                actual = args.upstream / path
                if result.returncode:
                    if actual.exists():
                        return False
                elif not actual.is_file() or actual.read_bytes() != result.stdout:
                    return False
            return True

        git("read-tree", baseline)
        prefix = 0 if args.prepare and matches_stage() else None
        for index, patch in enumerate(patches, 1):
            git("apply", "--cached", "--check", str(patch))
            git("apply", "--cached", str(patch))
            if args.prepare and matches_stage():
                prefix = index
        if args.prepare:
            if prefix is None:
                raise SystemExit("Touched upstream files match no exact patch-stack prefix; refusing to overwrite edits")
            for patch in patches[prefix:]:
                subprocess.run(["git", "-C", str(args.upstream), "apply", "--check", str(patch)], check=True)
                subprocess.run(["git", "-C", str(args.upstream), "apply", str(patch)], check=True)
                print("Applied: " + patch.name)
            if not matches_stage():
                raise SystemExit("Prepared checkout differs from replayed final patch stack")
            print(f"Prepared complete patch stack: {len(patches)} patches ({prefix} already applied)")
            return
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
