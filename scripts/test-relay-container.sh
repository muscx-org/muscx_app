#!/usr/bin/env bash
# Run against a locally built image; requires Docker, curl, openssl and Cargo.
set -euo pipefail

image="${1:?Usage: bash scripts/test-relay-container.sh IMAGE}"
name="muscx-relay-test-$$-$(openssl rand -hex 6)"
export MUSCX_RELAY_TOKEN
MUSCX_RELAY_TOKEN="$(openssl rand -hex 24)"
if [[ "${GITHUB_ACTIONS:-}" == true ]]; then
  printf '::add-mask::%s\n' "$MUSCX_RELAY_TOKEN"
fi

cleanup() {
  docker logs "$name" || true
  docker rm --force "$name" >/dev/null || true
}
trap cleanup EXIT

docker run --detach --name "$name" \
  --read-only --cap-drop ALL --security-opt no-new-privileges \
  --publish 127.0.0.1::8787 --env MUSCX_RELAY_TOKEN \
  --health-interval 1s --health-start-period 0s \
  "$image"

address="$(docker port "$name" 8787/tcp)"
base="http://$address"
curl --fail --silent --show-error --retry 20 --retry-connrefused \
  --retry-delay 1 --max-time 5 "$base/health"
test "$(docker exec "$name" id -u)" = 10001

for query in '' '&token=incorrect'; do
  # The room is valid; absence or mismatch of the token must return 401 before
  # the request reaches the WebSocket upgrade validation.
  status="$(curl --silent --show-error --output /dev/null --write-out '%{http_code}' \
    --max-time 5 "$base/ws?room=ci$query")"
  test "$status" = 401
done

MUSCX_RELAY_TEST_URL="ws://$address/ws?room=ci&token=$MUSCX_RELAY_TOKEN" \
  cargo test -p muscx-relay --locked \
  websocket_handoff_round_trip_preserves_queue_and_commits_one_owner -- --test-threads=1

for _ in {1..20}; do
  status="$(docker inspect "$name" --format '{{.State.Health.Status}}')"
  if [[ "$status" == healthy ]]; then
    echo 'Verified container health, non-root execution, token enforcement and two-device claim/handoff.'
    exit 0
  fi
  sleep 1
done
echo 'Container health check did not become healthy.' >&2
exit 1
