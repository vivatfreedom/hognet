# Network Node Configuration

The node reads a JSON config file. A reverse-proxy deployment usually binds the process to localhost
and publishes HTTPS endpoints in the descriptor.

## Example Public Node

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

## Top-Level Fields

| Field | Example | Meaning |
| --- | --- | --- |
| `listen` | `127.0.0.1:8984` | Local bind address for the node process. Use loopback when an HTTPS reverse proxy runs on the same host. |
| `public_endpoints` | `["https://node.example.com"]` | Public endpoints advertised to clients in the signed descriptor. These must be reachable by clients. |
| `storage.database_path` | `/var/lib/hognet-node/hognet-relay.sqlite3` | SQLite database for node identity, mailbox queues, blob sessions, nonce cache, counters, and settings. |
| `limits` | object | Resource and TTL limits. See below. |
| `logs` | object | Tracing filter and output format. |
| `call_relay` | object | Optional WebRTC media relay / TURN configuration. Disabled by default. |

## Docker Paths

The Docker image uses the same config shape, but different default paths:

```text
Config: /etc/hognet-node/config.json
Data:   /data
DB:     /data/hognet-relay.sqlite3
Listen: 0.0.0.0:8984
```

When the config file is missing, the container entrypoint writes one from environment variables.
Set `HOGNET_PUBLIC_ENDPOINT=https://node.example.com` and mount `/data` as a persistent volume.
See [Docker](docker.md) for the full container flow.

## Endpoint Rules

`public_endpoints` should contain the exact base URLs clients use:

```json
"public_endpoints": [
  "https://node.example.com"
]
```

Use an explicit port if the public HTTPS endpoint does not use port `443`:

```json
"public_endpoints": [
  "https://node.example.com:32953"
]
```

Do not put API paths in `public_endpoints`. Use the base endpoint only.

## Limits

| Field | Default example | Meaning |
| --- | ---: | --- |
| `descriptor_ttl_days` | `30` | Lifetime of the signed node descriptor before clients should refresh it. |
| `message_ttl_hours` | `168` | How long pending mailbox messages can remain before cleanup. |
| `auth_max_ttl_seconds` | `120` | Maximum accepted clock skew / freshness window for signed relay auth headers. |
| `max_body_bytes` | `262144` | Maximum JSON request body size for message and control endpoints. |
| `max_blob_bytes` | `104857600` | Maximum full blob size accepted by blob sessions. |
| `blob_chunk_bytes` | `1048576` | Maximum size of one uploaded blob chunk. Keep reverse proxy body limits above this value. |
| `blob_upload_ttl_seconds` | `86400` | Time an unfinished blob upload session can remain active. |
| `blob_ttl_seconds` | `2592000` | Time completed blob chunks can remain before cleanup. |
| `max_fetch_messages` | `500` | Maximum messages returned by one mailbox fetch. |
| `max_mailbox_messages` | `10000` | Maximum queued messages per mailbox. |
| `cleanup_interval_seconds` | `300` | How often cleanup runs for expired messages, blob sessions, nonces, and counters. |
| `rate_limit_per_minute` | `0` behind proxy | Per-source request limit. Set to `0` behind a reverse proxy unless the node sees real client IPs. |

## Logging

Simple levels:

```json
"logs": {
  "level": "info",
  "format": "text"
}
```

Useful values:

- `info`: normal production logging;
- `debug`: temporary debugging;
- `warn`: quieter production logging;
- `json`: set `logs.format` to `json` when logs are collected by another system.

`logs.level` can also be a tracing filter:

```json
"logs": {
  "level": "hognet_relay=debug,tower_http=info",
  "format": "json"
}
```

## Generated Config Behavior

If `hognet-relay --config path/to/config.json` starts and the file does not exist, the binary writes
a default config. That is useful for local experiments.

For production, write the config explicitly. The generated public config can choose an arbitrary port
and an `http://` endpoint, which is not what you usually want behind HTTPS.

## Reverse Proxy Notes

If the reverse proxy and node run on the same host:

```json
"listen": "127.0.0.1:8984"
```

If you bind directly to the network:

```json
"listen": "0.0.0.0:8984"
```

Direct public HTTP is not recommended for real deployments. Prefer HTTPS at the reverse proxy and
advertise the HTTPS endpoint.

If your reverse proxy allows file uploads, set its request body limit above `blob_chunk_bytes`. The
examples in this documentation use `client_max_body_size 110m` as a simple generous limit for the
default blob configuration.

## Call Relay Block

Disabled:

```json
"call_relay": {
  "enabled": false
}
```

Enable call relay only after reading [Call Relay and TURN](call-relay-turn.md). A bad TURN config is
rejected at startup so the node does not advertise unusable call media fallback.

## Public Endpoints

Currently implemented public API endpoints include:

```http
GET  /health
GET  /stats
GET  /descriptor
GET  /node-descriptor
POST /v1/messages
GET  /v1/mailbox/{user_id}
POST /v1/mailbox/{user_id}/ack
POST /v1/blob-sessions
PUT  /v1/blob-sessions/{transfer_id}/chunks/{blob_id}
GET  /v1/blob-sessions/{transfer_id}/chunks/{blob_id}
POST /v1/blob-sessions/{transfer_id}/complete
POST /v1/blob-sessions/{transfer_id}/ack
POST /v1/blob-sessions/{transfer_id}/cancel
POST /v1/call-relay/credentials
```

Requests that mutate or fetch user data require signed HOGNET auth headers.
