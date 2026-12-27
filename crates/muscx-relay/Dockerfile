# Multi-stage build for the muscx WebSocket Connect relay.
FROM rust:1.99.1-bookworm AS builder
WORKDIR /src

# Cargo loads every member's targets even when building only the relay.
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates crates

RUN cargo build -p muscx-relay --release --locked --bin muscx-relay

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --no-create-home muscx

COPY --from=builder /src/target/release/muscx-relay /usr/local/bin/muscx-relay
COPY LICENSE /usr/share/licenses/muscx-relay/LICENSE

ENV MUSCX_RELAY_BIND=0.0.0.0:8787
EXPOSE 8787
USER muscx

HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8787/health || exit 1

ENTRYPOINT ["/usr/local/bin/muscx-relay"]
