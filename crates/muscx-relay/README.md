# muscx-relay

Lightweight, room-scoped WebSocket coordinator for Spotify Connect–style playback handoff across `muscx` desktop and mobile clients. No OpenSubsonic credentials or stream URLs pass through the relay.

## Run with Docker

The published alpha image targets **Linux amd64**:

```bash
docker pull ghcr.io/muscx-org/muscx-relay:alpha
docker run -d --name muscx-relay --restart unless-stopped \
  -p 127.0.0.1:8787:8787 \
  -e MUSCX_RELAY_TOKEN="$(openssl rand -hex 24)" \
  ghcr.io/muscx-org/muscx-relay:alpha
```

Use the same relay token in each client's Connect settings. Set the token to a
value you retain securely, or retrieve the generated value from your container
configuration before configuring clients. Put a TLS reverse proxy in front of
the loopback-bound port for remote access, as shown below.

To build the image yourself, run these commands from the workspace root:

```bash
docker build -f crates/muscx-relay/Dockerfile -t muscx-relay .
docker run -d --name muscx-relay \
  -p 127.0.0.1:8787:8787 \
  -e MUSCX_RELAY_BIND=0.0.0.0:8787 \
  -e MUSCX_RELAY_TOKEN="$(openssl rand -hex 24)" \
  muscx-relay
```

Always set `MUSCX_RELAY_TOKEN` on any network-reachable deployment and terminate TLS in front of the container.

## CI/CD

The `relay-container` job in `.github/workflows/ci.yml` calls the reusable
`Relay Docker image` workflow for pushes to `main` and pull requests. It runs
formatting, strict core/relay Clippy and core/relay tests, then builds the Docker
image with the pinned Rust toolchain and a BuildKit cache. The image runs as UID
10001 with a read-only filesystem, no Linux capabilities and no new privileges
during its acceptance test. Checks cover `/health`, the Docker health check,
missing/wrong token rejection, and an authenticated two-device claim/handoff
that preserves duplicate queue entries and commits one playback owner.

After a successful build on `main`, a separate job with `packages: write`
downloads the exact tested image by artifact ID, verifies its archive checksum,
image ID, source revision, platform and non-root user, then pushes to GitHub
Container Registry using the built-in `GITHUB_TOKEN`:

- `ghcr.io/muscx-org/muscx-relay:alpha` tracks successful `main` builds.
- `ghcr.io/muscx-org/muscx-relay:sha-COMMIT` identifies the source commit.
- The workflow summary records the registry digest for a pinned deployment.

Pull requests validate without publishing or registry credentials. A candidate
superseded by a newer `main` revision is refused before publication. To rebuild
manually, select **Actions → Relay Docker image → Run workflow → main**. No
Docker Hub credentials or additional repository secrets are required.

On the first push, GitHub creates container packages as private. An organization
owner can enable public pulls in **Packages → muscx-relay → Package settings →
Change visibility → Public**. Private pulls require GitHub Packages access.
See [GitHub's Container registry documentation](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry).

The alpha protocol is experimental. Use matching desktop/mobile/relay source
revisions and reconnect clients after an upgrade; no cross-version protocol
compatibility is promised. Use the digest from the workflow summary when a
deployment must stay on an exact image rather than follow `alpha`.

## Reverse proxy (`wss://` via Caddy)

```caddy
relay.example.com {
    reverse_proxy 127.0.0.1:8787
}
```

Clients then connect to:

```text
wss://relay.example.com/ws?room=my-room&token=<MUSCX_RELAY_TOKEN>
```

## Endpoints

- `GET /health` — returns `200 OK` when the relay is running.
- `GET /ws?room=<id>&token=<secret>` — WebSocket handoff room (validates `room` and `MUSCX_RELAY_TOKEN` before upgrading).
