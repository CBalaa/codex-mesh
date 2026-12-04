# Operator-published artifacts

Mesh exposes a small authenticated file download from a Node when the operator
sets `artifact_export_dir` in that Node's private configuration. The endpoint is
operator-only; model-callable Agent tools cannot read this export.

The configured root must be absolute, an existing real directory, owned by the
Node's service user, and inaccessible to group/other users (typically `0700`).
Every directory component is opened relative to a verified descriptor with
`O_NOFOLLOW`; symlink components cannot redirect the configured export root.
The artifact must be an owned regular file with a private mode (typically `0600`).
Names must be a single basename, at most 255 UTF-8 bytes, not begin with `.`, and
contain no path separator or control character. Each artifact is limited to
128 KiB. Symlink roots/files, sockets/devices/directories, missing files,
permissive ownership/modes and files that grow beyond the limit during reading
are rejected. Unsupported platforms fail closed rather than falling back to
symlink-following path APIs.

On Unix, the reader opens the configured directory with
`O_DIRECTORY | O_NOFOLLOW`, validates its owner and mode through the descriptor,
then opens the requested basename relative to that descriptor using
`openat(..., O_NOFOLLOW | O_NONBLOCK)`. It validates the opened descriptor as a
private regular file before reading no more than 128 KiB + 1 byte. Renaming or
replacing the root pathname after the open cannot redirect the anchored read.

The library interface is:

```rust
pub fn read(root: &Path, name: &str) -> anyhow::Result<serde_json::Value>
```

Successful results contain `{ name, sha256, size_bytes, data_base64 }`. The
existing `codex-mesh artifact` CLI verifies this digest and size before it creates
a mode-0600 output file without overwriting an existing path. Artifact bytes and
credentials never go into Hub storage or model context.

Tests use only private temporary directories and synthetic fixtures. They cover
the returned bytes/hash, unsafe names, root/file symlinks, non-regular files,
permissive modes, nonexistent/oversized files and a directory rename/replacement
between opening the root descriptor and resolving the basename.

`artifact_export_dir` is disabled by default. On the authorized test fleet, the
operator enabled only two dedicated export directories using
`--enable-test-artifact-exports` and published synthetic fixtures there. The real
Hub/Node CLI then verified both downloads, SHA-256 and size, mode `0600`, and
rejection of traversal and overwrite. No model tool can read this operator-only
export. This is not a general filesystem API.
