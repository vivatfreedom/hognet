# syntax=docker/dockerfile:1.7

FROM rust:1.93-bookworm AS builder

WORKDIR /src

RUN apt-get update \
  && apt-get install -y --no-install-recommends \
    ca-certificates \
    pkg-config \
  && rm -rf /var/lib/apt/lists/*

COPY . .

RUN cargo build -p hognet-relay --release

FROM debian:bookworm-slim

RUN apt-get update \
  && apt-get install -y --no-install-recommends \
    bash \
    ca-certificates \
    curl \
  && rm -rf /var/lib/apt/lists/* \
  && groupadd --system hognet-node \
  && useradd \
    --system \
    --gid hognet-node \
    --home-dir /data \
    --no-create-home \
    --shell /usr/sbin/nologin \
    hognet-node \
  && mkdir -p /etc/hognet-node /data \
  && chown -R hognet-node:hognet-node /etc/hognet-node /data

COPY --from=builder /src/target/release/hognet-relay /usr/local/bin/hognet-relay
COPY docker/node/entrypoint.sh /usr/local/bin/hognet-node-entrypoint

RUN chmod 0755 /usr/local/bin/hognet-relay /usr/local/bin/hognet-node-entrypoint

USER hognet-node
EXPOSE 8984
VOLUME ["/data"]

HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --retries=3 \
  CMD curl -fsS http://127.0.0.1:8984/health >/dev/null || exit 1

ENTRYPOINT ["hognet-node-entrypoint"]
CMD ["hognet-relay", "--config", "/etc/hognet-node/config.json"]
