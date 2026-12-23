# muscx-relay

Lightweight, room-scoped WebSocket coordinator for Spotify Connect–style playback handoff across `muscx` desktop and mobile clients. No OpenSubsonic credentials or stream URLs pass through the relay.

## Run with Docker

```bash
docker build -f crates/muscx-relay/Dockerfile -t muscx-relay .
docker run -d --name muscx-relay \
  -p 127.0.0.1:8787:8787 \
  -e MUSCX_RELAY_BIND=0.0.0.0:8787 \
  -e MUSCX_RELAY_TOKEN="$(openssl rand -hex 24)" \
  muscx-relay
```

Always set `MUSCX_RELAY_TOKEN` on any network-reachable deployment and terminate TLS in front of the container.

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
