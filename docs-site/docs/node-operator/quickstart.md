# Network Node Quickstart

This quickstart installs a HOGNET network node on a Linux host and runs it as a systemd service.
It assumes the node sits behind an HTTPS reverse proxy.

## Prerequisites

You need:

- a Linux `x86_64` or `arm64`/`aarch64` server with systemd;
- a DNS name pointing to the server, for example `node.example.com`;
- TCP ports `80` and `443` open for TLS termination;
- `curl`, `tar`, and `systemctl`;
- root access through `sudo`.

The installer does not configure DNS or TLS. It installs the node process, writes config, installs a
systemd unit, starts the service, and prints the information needed for your reverse proxy.

!!! note

    Raspberry Pi 4/5 works with the `arm64` release asset when it runs a 64-bit Linux OS. A 32-bit
    Raspberry Pi OS install is not supported by the first ARM release.

## Install

Replace `node.example.com` with your node DNS name:

```bash
curl -fsSL https://raw.githubusercontent.com/vivatfreedom/hognet/main/scripts/install_node_linux.sh \
  | sudo bash -s -- --endpoint https://node.example.com
```

The default install creates:

```text
Service:         hognet-node
Binary:          /opt/hognet/bin/hognet-relay
Release asset:   hognet-relay-<arch>-unknown-linux-gnu.tar.gz
Config:          /etc/hognet-node/config.json
Data directory:  /var/lib/hognet-node
Local listen:    http://127.0.0.1:8984
Public endpoint: https://node.example.com
```

!!! note

    The current binary name is `hognet-relay`. The deployed service is documented as a network node
    because the process now advertises node capabilities.

## Configure Reverse Proxy

The node listens on localhost by default. Put HTTPS in front of it.

### Caddy

```caddy
node.example.com {
  reverse_proxy 127.0.0.1:8984
}
```

Reload Caddy:

```bash
sudo systemctl reload caddy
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

Reload Nginx:

```bash
sudo nginx -t
sudo systemctl reload nginx
```

## Verify

Check the local service:

```bash
sudo systemctl status hognet-node
curl -fsS http://127.0.0.1:8984/health
```

Check the public endpoint through your reverse proxy:

```bash
curl -fsS https://node.example.com/health
curl -fsS https://node.example.com/node-descriptor
curl -fsS https://node.example.com/stats
```

If `/health` works locally but fails publicly, fix DNS, firewall, certificate, or reverse proxy
configuration before debugging the node.

## Add The Node In A Client

In the HOGNET client:

1. Open **Settings**.
2. Open **Network nodes**.
3. Add `https://node.example.com`.
4. Wait for the client to fetch and verify `/node-descriptor`.

After the descriptor is stored by a client, it can spread to trusted contacts through node gossip.
This makes the node discoverable without a central directory while keeping trust decisions local to
each client.

## Upgrade

Run the installer again:

```bash
curl -fsSL https://raw.githubusercontent.com/vivatfreedom/hognet/main/scripts/install_node_linux.sh \
  | sudo bash -s -- --endpoint https://node.example.com
```

Existing `config.json` is preserved by default. Pass `--force-config` only if you want the installer
to rewrite it after creating a timestamped backup.

Install a specific release:

```bash
curl -fsSL https://raw.githubusercontent.com/vivatfreedom/hognet/main/scripts/install_node_linux.sh \
  | sudo bash -s -- --endpoint https://node.example.com --version vX.Y.Z
```

## Local Binary Install

When working from a checkout, install a locally built binary:

```bash
cargo build -p hognet-relay --release
sudo scripts/install_node_linux.sh \
  --binary target/release/hognet-relay \
  --endpoint https://node.example.com
```

This is useful before public release assets exist or when testing a branch on your own server.

## Docker Alternative

If you already run containers or want the shortest ARM64 path on a Raspberry Pi, use the
[Docker guide](docker.md). The image is published for `linux/amd64` and `linux/arm64`.
