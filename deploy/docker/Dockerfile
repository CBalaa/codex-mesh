# Codex Mesh Hub container image.
#
# Hub is authenticated infrastructure only: no Codex install, no model login,
# no inference. The Hub process itself is compiled here and never replaced.
#
# The Hub binary refuses to bind anything but loopback, so this image keeps
# Hub on 127.0.0.1:9010 inside the container and terminates TLS with Caddy in
# a second container (see docker-compose.yml). Only the Caddy container
# publishes a port.
ARG RUST_IMAGE=rust:1.95.0-bookworm
ARG RUNTIME_IMAGE=debian:bookworm-slim

FROM ${RUST_IMAGE} AS build
WORKDIR /src
# Dependency manifests first so the dependency layer is cached across source edits.
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
# node.rs embeds this policy file with include_str!; it is a build input, not documentation.
COPY docs/MESH_POLICY.md ./docs/MESH_POLICY.md
RUN cargo build --release --locked --bin codex-mesh

FROM ${RUNTIME_IMAGE}
# ca-certificates is required for outbound HTTPS; the Hub needs no other runtime package.
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/*
# The Hub refuses credential files that group/others can read, so it runs as a
# fixed unprivileged user that owns /var/lib/codex-mesh (0700).
RUN groupadd --gid 10001 mesh \
 && useradd --uid 10001 --gid 10001 --no-create-home --shell /usr/sbin/nologin mesh \
 && install -d -m 0700 -o mesh -g mesh /var/lib/codex-mesh
COPY --from=build /src/target/release/codex-mesh /usr/local/bin/codex-mesh
# Creates an empty private credentials document on first start; Hub itself is unchanged.
COPY deploy/docker/entrypoint.sh /usr/local/bin/mesh-entrypoint
RUN chmod 0755 /usr/local/bin/mesh-entrypoint
USER 10001:10001
WORKDIR /var/lib/codex-mesh
# Loopback only. Reachable from the sibling proxy container through the shared
# network namespace (network_mode: service:hub), never from a published port.
EXPOSE 9010
ENTRYPOINT ["/usr/local/bin/mesh-entrypoint"]
CMD ["hub", "--bind", "127.0.0.1:9010", "--database", "/var/lib/codex-mesh/hub.sqlite", "--credentials", "/var/lib/codex-mesh/credentials.json"]
