# Multi-stage build for the muscx WebSocket Connect relay.
FROM rust:bookworm AS builder
WORKDIR /src

# Copy manifests first for better dependency layer caching.
COPY Cargo.toml Cargo.lock ./
COPY crates/muscx-core/Cargo.toml crates/muscx-core/Cargo.toml
COPY crates/muscx-relay/Cargo.toml crates/muscx-relay/Cargo.toml
COPY crates/muscx-desktop/Cargo.toml crates/muscx-desktop/Cargo.toml
COPY crates/muscx-ffi/Cargo.toml crates/muscx-ffi/Cargo.toml

COPY crates/muscx-core crates/muscx-core
COPY crates/muscx-relay crates/muscx-relay

RUN cargo build -p muscx-relay --release --locked --bin muscx-relay

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --no-create-home muscx

COPY --from=builder /src/target/release/muscx-relay /usr/local/bin/muscx-relay

ENV MUSCX_RELAY_BIND=0.0.0.0:8787
EXPOSE 8787
USER muscx

HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8787/health || exit 1

ENTRYPOINT ["/usr/local/bin/muscx-relay"]
