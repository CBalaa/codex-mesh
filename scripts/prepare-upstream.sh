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
for patch in "${patches[@]}"; do
    if git -C "$source_dir" apply --reverse --check "$patch" 2>/dev/null; then
        printf 'Already applied: %s\n' "${patch##*/}"
    else
        git -C "$source_dir" apply --check "$patch"
        git -C "$source_dir" apply "$patch"
        printf 'Applied: %s\n' "${patch##*/}"
    fi
done
printf 'Prepared %s at %s\n' "$source_dir" "$baseline"
