#!/usr/bin/env python3
"""Package the built native CLI with version-matched official runtime helpers.

Only reads public installation files. Never reads Codex home, credentials or
session history. The helper/resources origin and hashes are recorded explicitly.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess


ROOT = Path(__file__).resolve().parents[1]
VERSION = "0.173.0"


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def discover_package():
    executable = shutil.which("codex")
    if not executable:
        raise RuntimeError("Codex not found; specify --official-package explicitly")
    real = Path(executable).resolve()
    candidates = [real.parent.parent]
    # npm's public launcher resolves through @openai/codex/bin/codex.js.
    if real.name == "codex.js":
        codex_package = real.parent.parent
        for parent in [codex_package, codex_package.parent]:
            candidates.extend(parent.glob("node_modules/@openai/codex-*/vendor/*"))
            candidates.extend(parent.glob("codex-*/vendor/*"))
    for candidate in candidates:
        metadata = candidate / "codex-package.json"
        if metadata.is_file() and json.loads(metadata.read_text()).get("version") == VERSION:
            return candidate
    raise RuntimeError("No version-matched official package found; pass --official-package")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--official-package", type=Path)
    parser.add_argument("--native", type=Path, default=ROOT / "artifacts/native/codex-mesh-native")
    parser.add_argument("--built-helper", type=Path, help="Use source-built code-mode host instead of official package helper")
    parser.add_argument("--output", type=Path, default=ROOT / "artifacts/native/package")
    args = parser.parse_args()
    source = (args.official_package or discover_package()).resolve()
    metadata = json.loads((source / "codex-package.json").read_text())
    if metadata.get("version") != VERSION:
        raise RuntimeError("Official runtime package must match pinned CLI " + VERSION)
    if metadata.get("layoutVersion") != 1:
        raise RuntimeError("Unsupported official runtime package layout")
    target_arch = metadata.get("target", "").split("-", 1)[0]
    if target_arch != platform.machine():
        raise RuntimeError("Runtime architecture differs from this build host")
    official_cli = source / metadata["entrypoint"]
    if subprocess.check_output([str(official_cli), "--version"], text=True).strip() != "codex-cli " + VERSION:
        raise RuntimeError("Official package metadata and native executable versions differ")
    if subprocess.check_output([str(args.native), "--version"], text=True).strip() != "codex-cli " + VERSION:
        raise RuntimeError("Built Mesh native executable does not match pinned version")
    helper = (args.built_helper or source / "bin/codex-code-mode-host").resolve()
    if not helper.is_file():
        raise RuntimeError("Required native code-mode host is missing")
    subprocess.run([str(helper), "--help"], stdout=subprocess.DEVNULL, check=True, timeout=15)

    output = args.output.resolve()
    if output == source or source in output.parents or output in source.parents:
        raise RuntimeError("Output must be separate from the existing official installation")
    (output / "bin").mkdir(parents=True, exist_ok=True)
    shutil.copy2(args.native, output / "bin/codex-mesh-native")
    shutil.copy2(helper, output / "bin/codex-code-mode-host")
    for name in ["codex-resources", "codex-path"]:
        if not (source / name).is_dir():
            raise RuntimeError("Required official runtime directory missing: " + name)
        shutil.copytree(source / name, output / name, dirs_exist_ok=True, symlinks=True)
    (output / "codex-package.json").write_text(json.dumps({
        **metadata, "entrypoint": "bin/codex-mesh-native", "variant": "codex-mesh"
    }, indent=2) + "\n")
    for name in ["LICENSE-CODEX", "NOTICE-CODEX", "UPSTREAM_COMMIT", "PATCHES.sha256"]:
        shutil.copy2(args.native.parent / name, output / name)
    files = [{"path": str(path.relative_to(output)), "sha256": sha256(path), "bytes": path.stat().st_size}
             for path in sorted(output.rglob("*")) if path.is_file() and path.name != "MESH_RUNTIME_PROVENANCE.json"]
    provenance = {"cli_version": VERSION, "cli_source": "pinned upstream + patches",
                  "helper_source": "source-built" if args.built_helper else "version-matched official installed package",
                  "official_package_path": str(source), "official_package_manifest": metadata,
                  "official_cli_sha256": sha256(official_cli), "helper_sha256": sha256(helper),
                  "resource_source": "version-matched official installed package", "files": files}
    (output / "MESH_RUNTIME_PROVENANCE.json").write_text(json.dumps(provenance, indent=2) + "\n")
    archive = output.parent / "codex-mesh-native-runtime.tar.gz"
    subprocess.run(["tar", "-czf", str(archive), "-C", str(output), "."], check=True)
    print(json.dumps({"package": str(output), "archive": str(archive), "archive_sha256": sha256(archive),
                      "files": len(files), "helper_source": provenance["helper_source"],
                      "helper_sha256": provenance["helper_sha256"]}, indent=2))


if __name__ == "__main__":
    main()
