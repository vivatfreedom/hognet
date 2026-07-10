# Node Troubleshooting

Start by splitting the problem into layers:

```text
process -> local HTTP -> reverse proxy/TLS -> public descriptor -> client routing
```

Do not debug client routing until the node is healthy locally and publicly.

## Service Does Not Start

Check status and logs:

```bash
sudo systemctl status hognet-node
sudo journalctl -u hognet-node -n 100 --no-pager
```

Common causes:

- invalid JSON in `/etc/hognet-node/config.json`;
- another process already uses `listen`;
- `call_relay` is enabled but TURN config is invalid;
- the service user cannot write to `/var/lib/hognet-node`.

Validate the config by starting the binary manually:

```bash
sudo -u hognet-node \
  /opt/hognet/bin/hognet-relay --config /etc/hognet-node/config.json
```

Stop it with `Ctrl+C` after reading the error.

## Local Health Works, Public Health Fails

Local:

```bash
curl -fsS http://127.0.0.1:8984/health
```

Public:

```bash
curl -fsS https://node.example.com/health
```

If local works but public fails, the node process is not the problem. Check:

- DNS points to the server;
- TCP `443` is open in cloud and OS firewalls;
- the reverse proxy is running;
- the TLS certificate matches the hostname;
- the reverse proxy target is `127.0.0.1:8984`.

## Descriptor Fetch Fails In Client

Check the descriptor directly:

```bash
curl -fsS https://node.example.com/node-descriptor
```

Then check the legacy descriptor endpoint:

```bash
curl -fsS https://node.example.com/descriptor
```

If both fail publicly but `/health` works, inspect reverse proxy body/header rules. The descriptor
endpoints are simple `GET` endpoints and should not require special handling.

If the endpoint works in curl but the client rejects it:

- confirm the client endpoint is exactly `https://node.example.com`;
- include the port if using a non-standard public port;
- remove trailing paths such as `/node-descriptor`;
- confirm the server clock is sane so descriptor expiration is meaningful.

## Messages Do Not Arrive

Check node status:

```bash
curl -fsS https://node.example.com/stats
```

Useful fields:

- `queued_message_count`;
- `mailbox_count`;
- `accepted_messages`;
- `rejected_messages`;
- `accepted_auth`;
- `rejected_auth`;
- `max_mailbox_messages`;
- `rate_limit_per_minute`.

Common causes:

- sender and receiver do not share a usable node route;
- one client has an old node descriptor;
- signed auth headers are outside `auth_max_ttl_seconds` because a device clock is wrong;
- the reverse proxy blocks request bodies larger than `max_body_bytes`;
- `rate_limit_per_minute` is enabled behind a proxy and all clients appear as the same source IP.

Behind a reverse proxy, keep:

```json
"rate_limit_per_minute": 0
```

until the node can rate-limit by real client IP.

## File Uploads Fail

Check limits:

```bash
curl -fsS https://node.example.com/stats
```

The reverse proxy must allow bodies larger than `blob_chunk_bytes`. With the default config:

```json
"blob_chunk_bytes": 1048576
```

For Nginx, set:

```nginx
client_max_body_size 110m;
```

If large files fail but messages work, the proxy body limit is the first thing to inspect.

## Calls Do Not Connect

First verify the node advertises call relay only if it is configured to do so:

```bash
curl -fsS https://node.example.com/node-descriptor
```

If `call_relay` is absent, calls can still work peer-to-peer, but the node is not providing TURN
fallback.

If `call_relay` is present but calls hang:

- confirm UDP/TCP `3478` are open;
- confirm `external_udp` and `external_tcp` point to the public IP;
- confirm ICE URLs use `turn:node.example.com:3478`, not `turns:`;
- restart clients or refresh node descriptors after config changes;
- collect call diagnostics from both clients and compare selected ICE candidates.

## Useful Commands

```bash
sudo systemctl restart hognet-node
sudo systemctl status hognet-node
sudo journalctl -u hognet-node -f
curl -fsS http://127.0.0.1:8984/health
curl -fsS https://node.example.com/health
curl -fsS https://node.example.com/node-descriptor
curl -fsS https://node.example.com/stats
```
