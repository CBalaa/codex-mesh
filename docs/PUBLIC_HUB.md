# Public HTTPS Hub and browser management

This deployment keeps Mesh Hub bound to `127.0.0.1:9010` and places a TLS reverse
proxy in front of it. Hub remains authenticated infrastructure; the web interface
shows only explicitly enrolled Agent metadata and does not run model turns or
read private Codex histories. Ordinary clients use the same HTTPS origin for
setup, WebSocket message transport and management. No SSH tunnel is needed after
public TLS and authentication have actually passed verification.

The template in [deploy/public/Caddyfile.example](../deploy/public/Caddyfile.example)
is preparation, not evidence that a particular domain is deployed or verified.
The ordinary Node setup requires a Hub version matching its packaged binary.
A new Hub binary with browser assets does not change the already published npm
archive; record the exact deployed build/commit separately.

## Domain and host prerequisites

Choose an actual hostname, for example `mesh.example.com`, and point its DNS A
record to the Hub server's public IPv4 address. Publish an AAAA record only if
IPv6 routing and the corresponding firewall policy work. DNS must resolve to
this server from external clients. If another service already owns ports 80 or
443, add the Mesh virtual host to its existing proxy configuration instead of
stopping or replacing that service.

For a containerized Hub on such a multi-site host, keep the existing Caddy
site and its `reverse_proxy 127.0.0.1:9010` unchanged, then use:

```sh
cd deploy/docker
cp .env.example .env
# Set MESH_PUBLIC_URL=https://mesh.example.com in .env.
docker compose -f docker-compose.host-caddy.yml up -d --build
```

This standalone Compose file starts no container Caddy and publishes no host
ports. It uses `network_mode: host` solely so the existing host proxy can reach
the container's loopback-only Hub. This deliberately trades Docker network
namespace isolation for a single existing public entry point; filesystem
isolation, the unprivileged UID, dropped capabilities and the persistent
`hub-state` volume remain. Never stop the host Caddy just to start this file.

Allow inbound TCP 80 and 443 through both the cloud security group and the host
firewall for Caddy's HTTP/TLS challenge and HTTPS. Keep port 9010 private. Install
Caddy from its official distribution using the host administrator's normal
package-management workflow. Binding public ports and changing a system proxy
requires appropriate host privileges; an unprivileged Mesh SSH account cannot
assume those permissions.

Caddy's automatic HTTPS requires control of DNS/ports and a writable persistent
certificate data directory. If using a DNS challenge instead, provision its
provider plugin/credentials separately; do not place DNS API secrets in this
repository. This guide's template uses Caddy's normal HTTP/TLS challenges, not
DNS API access.

## Run the Hub privately

Install the exact verified Hub artifact into a stable version/hash directory.
Use a dedicated managed service and retain the existing private database and
credential-file paths during an upgrade. Before restarting an existing Hub,
check the known enrolled Agents for active tasks and arrange a maintenance gap;
do not restart unrelated services or any user Codex daemon. Preserve the previous
binary, service configuration and a consistent SQLite backup for rollback.
Do not invoke the legacy fleet `--apply` script against a mixed production/test
credential file: it provisions its own credentials.

The effective Hub command remains:

```sh
/path/to/stable/codex-mesh hub --bind 127.0.0.1:9010 \
  --public-url https://mesh.example.com \
  --database /private/mesh-hub/hub.sqlite \
  --credentials /private/mesh-hub/credentials.json
```

The service owner must own private state directories (0700) and credential files
(0600). The Hub host needs no Codex installation or model login. Check the actual
binary version, service state, `/health`, and loopback listener before enabling
the proxy. Upgrading an unrelated installed `codex` is unnecessary.

## Configure Caddy

Copy the example into a reviewed host configuration, replacing
`mesh.example.com` with the real hostname and `admin@example.com` with an ACME
contact address. For a newly installed dedicated Caddy instance, the conventional
configuration path is `/etc/caddy/Caddyfile`. For an existing Caddy instance,
merge this site block into its current configuration while preserving other
sites and the existing global options.

Using the host's authorized administrator account:

```sh
caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile
systemctl reload caddy
```

A newly installed inactive service may need `systemctl enable --now caddy`
instead. Use the service/package's normal operator permissions. Validation must
succeed before reload, and certificate issuance must succeed before declaring
public access ready. Inspect service logs without printing credential contents.

The proxy preserves `/v1/node`, `/v1/client`, `/v1/app`, `/v1/rpc`, and
`/v1/node/check`. Caddy handles WebSocket upgrades without a separate fake
HTTP endpoint. Keep bearer tokens in the Authorization header, never in URLs or
proxy configuration. The template deliberately does not enable access logging;
any future logging must redact secrets and avoid request bodies. Do not add
wildcard CORS or disable TLS certificate validation.

## Browser access and credentials

Open `https://mesh.example.com/` after the dashboard-capable Hub is running.
Use a separately issued **client/management credential**, not a Node credential.
The page may load without a credential; Agent/node data must still be protected
by Hub authentication. Enter the management credential into the dashboard only
on the intended trusted HTTPS origin. After validation, Hub sets a seven-day
opaque HttpOnly, SameSite=Strict, Secure session cookie; the original Token is not
put in a URL, localStorage, the cookie or Git. Reloading restores the session,
while logging out clears it. Sessions are in Hub memory and login is required
again after a Hub restart. The UI lists all pages of registered metadata; an empty
result does not authorize discovering unregistered sessions.

Issue management and per-machine Node credentials on the Hub host:

```sh
/path/to/stable/codex-mesh credentials issue \
  --credentials /private/mesh-hub/credentials.json \
  --token-file /private/mesh-hub/manager.token --name manager --role client
/path/to/stable/codex-mesh credentials issue \
  --credentials /private/mesh-hub/credentials.json \
  --token-file /private/mesh-hub/laptop.token --name laptop --role node
```

Transfer each token only to its intended operator/machine through an
authenticated private channel. Token values never belong in shell arguments,
URLs, logs, screenshots, issue reports or the npm package. Issuance admits new
authentications without restarting a Hub. Manual grant removal blocks new
authentications but does not disconnect an existing connection; the dashboard's
**delete Node** action performs explicit immediate revocation and disconnect.

The remote machine can then use:

```sh
codex-mesh setup --non-interactive --hub https://mesh.example.com \
  --node-token-file /private/laptop.token --allow-dir /absolute/project
codex-mesh doctor
```

Use the ordinary Codex and explicitly ask `$codex-mesh 加入 Mesh` to enroll.
Installation, setup, doctor and opening the dashboard must not enroll a session.

## Verification and rollback

Verify from outside the Hub server, not just through its loopback interface:

```sh
curl --fail --show-error https://mesh.example.com/health
curl --silent --output /dev/null --write-out '%{http_code}\n' \
  https://mesh.example.com/v1/node/check
```

The first request should return Hub health with a trusted hostname-matching TLS
certificate; the unauthenticated second request should return 401. Never use
`curl -k` as acceptance. Also verify HTTP redirects to HTTPS, the web UI loads,
unauthenticated management requests fail, and a valid management credential
lists enrolled Agents without exposing its value in browser URLs/storage.
Use the native `codex-mesh doctor` over HTTPS for authenticated Node admission,
then new explicitly created test sessions for WebSocket join/message/reply/leave
acceptance. Check actual multi-page Agent listing separately. A health response
alone does not prove WebSocket routing, authentication or automatic wake works.

Retain exact DNS/TLS, service version, authentication, browser and Node test
results in TEST_REPORT.md. Record untested scope plainly. If verification fails,
keep using the authenticated SSH route; restore only the Mesh virtual host or
Mesh Hub service from its saved configuration as needed. Do not expose plaintext
9010 publicly as a workaround.

## References

- Caddy reverse proxy (including WebSockets):
  https://caddyserver.com/docs/caddyfile/directives/reverse_proxy
- Caddy automatic HTTPS requirements:
  https://caddyserver.com/docs/automatic-https
- Caddy configuration validation:
  https://caddyserver.com/docs/command-line#caddy-validate

## Browser node authorization (0.4.0)

Reuse the existing management Token and explicitly enable its enrollment right:

```sh
codex-mesh credentials allow-node-enrollment \
  --credentials /private/mesh-hub/credentials.json --name web-manager
```

Set `--public-url https://mesh.example.com` in the Hub service command, keeping
the loopback bind. New clients run interactive `codex-mesh setup`, open the
printed `/activate/<request-id>` link, compare the code and machine information,
and enter this same management Token to approve (or reuse the existing dashboard
session cookie). The machine receives its own independent node credential; the
original management Token is not stored in the browser or sent to that machine.
The existing reverse proxy must preserve `/activate/*` and `/v1/enrollment/*`;
the catch-all Caddy reverse_proxy already does. Keep request bodies and
Authorization headers out of logs. File-based node provisioning remains
available for scripts. This change does not deploy or upgrade the public Hub.


## Multi-account activation (0.6.0 candidate)

The activation link returns to `/login` when no session exists. Users authenticate
with their own username/password; the compatible manager Token remains available
for `owner`. Metadata and decisions bind to that account, and another account
receives an unknown-enrollment response. Registration requires a valid one-time
invitation code; there is no unrestricted public registration or cross-account approval. Existing confirmation codes, claim secrets, HTTPS and
loopback-only Hub requirements remain unchanged.
