#!/bin/sh
# Codex Mesh Hub container entrypoint.
#
# Hub refuses to start unless the credentials document holds 1..256 grants, so
# an empty file cannot boot it. On first start this script issues one management
# credential with the real CLI, writes the private token file (0600) and enables
# browser node enrollment for it. Later starts reuse the existing document
# untouched: no token is regenerated and no grant is rewritten.
set -eu

state="${MESH_STATE_DIR:-/var/lib/codex-mesh}"
credentials="${state}/credentials.json"
token_file="${state}/manager.token"
name="${MESH_MANAGER_NAME:-web-manager}"

if [ ! -f "${credentials}" ]; then
    if [ -e "${token_file}" ]; then
        echo "mesh-entrypoint: ${credentials} is missing but ${token_file} exists." >&2
        echo "mesh-entrypoint: refusing to issue a new token; restore the document or remove the token file deliberately." >&2
        exit 1
    fi
    # Hub rejects credential files that group/others can read, so the directory
    # is 0700 and the issued token file is 0600.
    chmod 700 "${state}"
    /usr/local/bin/codex-mesh credentials issue \
        --credentials "${credentials}" \
        --token-file "${token_file}" \
        --name "${name}" \
        --role client
    /usr/local/bin/codex-mesh credentials allow-node-enrollment \
        --credentials "${credentials}" \
        --name "${name}"
    echo "mesh-entrypoint: issued management credential '${name}' at ${token_file}." >&2
    echo "mesh-entrypoint: copy that file out of the container over a private channel; never pass token values as arguments." >&2
fi

exec /usr/local/bin/codex-mesh "$@"
