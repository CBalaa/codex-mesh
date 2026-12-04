#!/usr/bin/env bash
set -euo pipefail

project_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
source_dir=${MESH_UPSTREAM_DIR:-"$project_root/upstream/codex"}
output_dir=${MESH_NATIVE_OUTPUT_DIR:-"$project_root/artifacts/native"}
build_profile=${MESH_NATIVE_PROFILE:-dev-small}
build_jobs=${MESH_NATIVE_JOBS:-8}
helper_mode=${MESH_NATIVE_HELPER_MODE:-official}
native_cargo_home=${MESH_NATIVE_CARGO_HOME:-"$project_root/.mesh/native-cargo"}
# Upstream resolves large git dependencies. Keep its cache lock independent of Mesh builds.
mkdir -p -- "$native_cargo_home"
export CARGO_HOME="$native_cargo_home"
"$project_root/scripts/prepare-upstream.sh"
rustup run 1.99.1 rustc --version >/dev/null || {
    printf 'Install the pinned toolchain: rustup toolchain install 1.99.1 --profile minimal --component rustfmt --component clippy\n' >&2
    exit 1
}
cd -- "$source_dir/codex-rs"
cargo +1.99.1 build --locked --profile "$build_profile" --jobs "$build_jobs" -p codex-cli --bin codex
runtime_args=()
case "$helper_mode" in
    official) ;;
    source)
        cargo +1.99.1 build --locked --profile "$build_profile" --jobs "$build_jobs" -p codex-code-mode-host --bin codex-code-mode-host
        runtime_args+=(--built-helper "$source_dir/codex-rs/target/$build_profile/codex-code-mode-host")
        ;;
    *) printf 'MESH_NATIVE_HELPER_MODE must be official or source\n' >&2; exit 1 ;;
esac
mkdir -p -- "$output_dir"
install -m 0755 "target/$build_profile/codex" "$output_dir/codex-mesh-native"
install -m 0644 ../LICENSE "$output_dir/LICENSE-CODEX"
install -m 0644 ../NOTICE "$output_dir/NOTICE-CODEX"
git rev-parse HEAD > "$output_dir/UPSTREAM_COMMIT"
sha256sum "$project_root"/patches/*.patch > "$output_dir/PATCHES.sha256"
sha256sum "$output_dir/codex-mesh-native" > "$output_dir/BINARY.sha256"
"$output_dir/codex-mesh-native" --version
if [[ -n "${MESH_OFFICIAL_CODEX_PACKAGE:-}" ]]; then
    runtime_args+=(--official-package "$MESH_OFFICIAL_CODEX_PACKAGE")
fi
python3 "$project_root/scripts/package-native-runtime.py" \
    --native "$output_dir/codex-mesh-native" --output "$output_dir/package" "${runtime_args[@]}"
printf 'Native Mesh runtime: %s/package/bin/codex-mesh-native\n' "$output_dir"
