# Docker Network Node

This guide runs a HOGNET network node with Docker. It is the simplest path for Raspberry Pi 4/5,
ARM64 homelab hosts, and servers where you already operate containers.

Image:

```text
ghcr.io/vivatfreedom/hognet-node
```

Supported platforms:

- `linux/amd64`;
- `linux/arm64`.

Raspberry Pi needs a 64-bit OS. A 32-bit Raspberry Pi OS install is not supported by the first ARM
release.

## Run With Docker

Create persistent storage:

```bash
docker volume create hognet-node-data
```

Run the node:

```bash
docker run -d \
  --name hognet-node \
  --restart unless-stopped \
  -p 127.0.0.1:8984:8984 \
  -v hognet-node-data:/data \
  -e HOGNET_PUBLIC_ENDPOINT=https://node.example.com \
  ghcr.io/vivatfreedom/hognet-node:latest
```

The container listens on `0.0.0.0:8984` internally. The example publishes it only on host loopback,
so an HTTPS reverse proxy on the same host can forward traffic to `127.0.0.1:8984`.

The binary inside the image is currently named `hognet-relay`. The deployed service is documented as
a network node because the process advertises node capabilities.

## Docker Compose

```yaml
services:
  hognet-node:
    image: ghcr.io/vivatfreedom/hognet-node:latest
    container_name: hognet-node
    restart: unless-stopped
    ports:
      - "127.0.0.1:8984:8984"
    environment:
      HOGNET_PUBLIC_ENDPOINT: "https://node.example.com"
      HOGNET_LOG_LEVEL: "info"
      HOGNET_LOG_FORMAT: "text"
    volumes:
      - hognet-node-data:/data

volumes:
  hognet-node-data:
```

Start it:

```bash
docker compose up -d
```

## Reverse Proxy

Put HTTPS in front of the container.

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

## Verify

Check the local container:

```bash
docker logs hognet-node
curl -fsS http://127.0.0.1:8984/health
```

Check the public endpoint:

```bash
curl -fsS https://node.example.com/health
curl -fsS https://node.example.com/node-descriptor
curl -fsS https://node.example.com/stats
```

If `/health` works locally but fails publicly, fix DNS, firewall, certificate, or reverse proxy
configuration before debugging the node.

## Configuration

The entrypoint writes `/etc/hognet-node/config.json` when the file does not exist. The most useful
environment variables are:

| Variable | Default | Meaning |
| --- | --- | --- |
| `HOGNET_PUBLIC_ENDPOINT` | required | Public HTTPS endpoint advertised to clients. |
| `HOGNET_LISTEN` | `0.0.0.0:8984` | Bind address inside the container. |
| `HOGNET_DATABASE_PATH` | `/data/hognet-relay.sqlite3` | SQLite database path. |
| `HOGNET_LOG_LEVEL` | `info` | Tracing level or filter. |
| `HOGNET_LOG_FORMAT` | `text` | `text` or `json`. |
| `HOGNET_RATE_LIMIT_PER_MINUTE` | `0` | Disabled by default behind reverse proxies. |

For private lab deployments, HTTP public endpoints are allowed only when
`HOGNET_ALLOW_HTTP_ENDPOINT=1` is set. Public nodes should advertise HTTPS endpoints.

To manage the config yourself, mount a file:

```bash
docker run -d \
  --name hognet-node \
  --restart unless-stopped \
  -p 127.0.0.1:8984:8984 \
  -v hognet-node-data:/data \
  -v ./config.json:/etc/hognet-node/config.json:ro \
  ghcr.io/vivatfreedom/hognet-node:latest
```

## Backups

The important state is the SQLite database under `/data`. With a named volume:

```bash
docker run --rm \
  -v hognet-node-data:/data:ro \
  -v "$PWD:/backup" \
  alpine:3.22 \
  tar czf /backup/hognet-node-data.tar.gz -C /data .
```

Stop the node first if you need a consistent cold backup:

```bash
docker stop hognet-node
```

Then start it again after the backup:

```bash
docker start hognet-node
```

## Upgrade

Pull and restart:

```bash
docker pull ghcr.io/vivatfreedom/hognet-node:latest
docker stop hognet-node
docker rm hognet-node
docker run -d \
  --name hognet-node \
  --restart unless-stopped \
  -p 127.0.0.1:8984:8984 \
  -v hognet-node-data:/data \
  -e HOGNET_PUBLIC_ENDPOINT=https://node.example.com \
  ghcr.io/vivatfreedom/hognet-node:latest
```

With Docker Compose:

```bash
docker compose pull
docker compose up -d
```
