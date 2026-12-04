#!/usr/bin/env bash
set -euo pipefail

project_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
source_dir=${MESH_UPSTREAM_DIR:-"$project_root/upstream/codex"}
baseline=fcff6f6317b59220fa4a928b10c8f75cc706960d

if [[ ! -d "$source_dir/.git" ]]; then
    git clone --filter=blob:none --branch rust-v0.173.0 --single-branch \
        https://github.com/openai/codex "$source_dir"
fi
actual_commit=$(git -C "$source_dir" rev-parse HEAD)
if [[ "$actual_commit" != "$baseline" ]]; then
    printf 'Expected upstream %s, found %s. Refusing to change an existing checkout.\n' "$baseline" "$actual_commit" >&2
    exit 1
fi
shopt -s nullglob
patches=("$project_root"/patches/*.patch)
if (( ${#patches[@]} == 0 )); then
    printf 'No upstream patches found.\n' >&2
    exit 1
fi
python3 "$project_root/scripts/check-native-patches.py" --upstream "$source_dir" --prepare
printf 'Prepared %s at %s\n' "$source_dir" "$baseline"
