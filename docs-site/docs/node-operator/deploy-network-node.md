# Deploy a Network Node

This guide describes a manual Linux deployment behind an HTTPS reverse proxy. Use it when you do not
want the quick installer, need to inspect each step, or are adapting the node to a custom host.

For the short path, use the [quickstart](quickstart.md). For container deployments, use the
[Docker guide](docker.md).

## Target Layout

The manual layout matches the installer:

```text
/opt/hognet/bin/hognet-relay        node binary
/etc/hognet-node/config.json        node config
/etc/hognet-node/env                optional environment file
/var/lib/hognet-node/               SQLite database and runtime data
/etc/systemd/system/hognet-node.service
```

The node listens on `127.0.0.1:8984`. A reverse proxy serves
`https://node.example.com` and forwards traffic to the local node.

## Prerequisites

On the server:

```bash
sudo apt-get update
sudo apt-get install -y curl ca-certificates
```

For an HTTPS reverse proxy, install either Caddy or Nginx. Examples are below.

If you use `ufw`, open firewall ports:

```bash
sudo ufw allow 80/tcp
sudo ufw allow 443/tcp
```

If you enable embedded TURN for calls later, also open:

```bash
sudo ufw allow 3478/udp
sudo ufw allow 3478/tcp
```

## Build

From the repository root, build and test the node binary:

```bash
cargo test -p hognet-relay
cargo build -p hognet-relay --release
```

The binary is:

```text
target/release/hognet-relay
```

For release deployments, prefer the release asset for your server architecture:

```text
hognet-relay-x86_64-unknown-linux-gnu.tar.gz
hognet-relay-aarch64-unknown-linux-gnu.tar.gz
```

## Install Directories

Create a system user and directories:

```bash
getent group hognet-node >/dev/null || sudo groupadd --system hognet-node
id -u hognet-node >/dev/null 2>&1 || sudo useradd \
    --system \
    --gid hognet-node \
    --home /var/lib/hognet-node \
    --create-home \
    --shell /usr/sbin/nologin \
    hognet-node

sudo install -d -o root -g root -m 0755 /opt/hognet/bin
sudo install -d -o root -g hognet-node -m 0750 /etc/hognet-node
sudo install -d -o hognet-node -g hognet-node -m 0750 /var/lib/hognet-node
```

Install the binary:

```bash
sudo install -o root -g root -m 0755 target/release/hognet-relay /opt/hognet/bin/hognet-relay
```

## Config

Create `/etc/hognet-node/config.json`:

```json
{
  "listen": "127.0.0.1:8984",
  "public_endpoints": [
    "https://node.example.com"
  ],
  "storage": {
    "database_path": "/var/lib/hognet-node/hognet-relay.sqlite3"
  },
  "limits": {
    "descriptor_ttl_days": 30,
    "message_ttl_hours": 168,
    "auth_max_ttl_seconds": 120,
    "max_body_bytes": 262144,
    "max_blob_bytes": 104857600,
    "blob_chunk_bytes": 1048576,
    "blob_upload_ttl_seconds": 86400,
    "blob_ttl_seconds": 2592000,
    "max_fetch_messages": 500,
    "max_mailbox_messages": 10000,
    "cleanup_interval_seconds": 300,
    "rate_limit_per_minute": 0
  },
  "logs": {
    "level": "info",
    "format": "text"
  },
  "call_relay": {
    "enabled": false
  }
}
```

Set permissions:

```bash
sudo chown root:hognet-node /etc/hognet-node/config.json
sudo chmod 0640 /etc/hognet-node/config.json
```

`rate_limit_per_minute` is set to `0` here because the node sees the reverse proxy IP, not the real
client IP. Enable the node's internal rate limit only when the process sees real client source IPs.

## Systemd Unit

Create `/etc/systemd/system/hognet-node.service`:

```ini
[Unit]
Description=HOGNET Network Node
Documentation=https://github.com/vivatfreedom/hognet
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=hognet-node
Group=hognet-node
WorkingDirectory=/var/lib/hognet-node
EnvironmentFile=-/etc/hognet-node/env
ExecStart=/opt/hognet/bin/hognet-relay --config /etc/hognet-node/config.json
Restart=always
RestartSec=3

NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/var/lib/hognet-node

[Install]
WantedBy=multi-user.target
```

Start it:

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now hognet-node
sudo systemctl status hognet-node
```

## Reverse Proxy

### Caddy

```caddy
node.example.com {
  reverse_proxy 127.0.0.1:8984
}
```

### Nginx

```nginx
server {
  listen 80;
  server_name node.example.com;
  return 301 https://$host$request_uri;
}

server {
  listen 443 ssl http2;
  server_name node.example.com;

  ssl_certificate /etc/letsencrypt/live/node.example.com/fullchain.pem;
  ssl_certificate_key /etc/letsencrypt/live/node.example.com/privkey.pem;

  client_max_body_size 110m;

  location / {
    proxy_pass http://127.0.0.1:8984;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_set_header X-Forwarded-Proto $scheme;
  }
}
```

The node does not currently use forwarded headers for rate limiting. This is why the sample config
keeps `rate_limit_per_minute` at `0` behind a reverse proxy.

#### SSE Push Stream Notes

Clients use `GET /v1/mailbox/{user_id}/stream` (Server-Sent Events) for instant wake-ups when new
messages arrive. The node returns `Cache-Control: no-cache` and `X-Accel-Buffering: no`, and sends
keep-alive comments every 25 seconds. Nginx honors `X-Accel-Buffering: no` automatically; if your
proxy strips or overrides it, add a dedicated location with `proxy_buffering off;` and a longer
`proxy_read_timeout`.

## Health Check

After the reverse proxy is configured:

```bash
curl http://127.0.0.1:8984/health
curl https://node.example.com/health
curl https://node.example.com/node-descriptor
curl https://node.example.com/stats
```

Expected:

- `/health` returns a successful response if the process is alive;
- `/node-descriptor` returns a signed descriptor clients can verify;
- `/stats` returns counters and configured limits.

## Upgrade

Replace the binary, then restart:

```bash
sudo install -o root -g root -m 0755 target/release/hognet-relay /opt/hognet/bin/hognet-relay
sudo systemctl restart hognet-node
sudo systemctl status hognet-node
```

The SQLite database and config are not changed by replacing the binary.

## Roll Back

Install the previous binary and restart:

```bash
sudo install -o root -g root -m 0755 ./hognet-relay.previous /opt/hognet/bin/hognet-relay
sudo systemctl restart hognet-node
```

If the service does not start, inspect logs:

```bash
sudo journalctl -u hognet-node -n 100 --no-pager
```
