# Call Relay and TURN

Call relay support is optional. It is only needed for WebRTC media fallback when peers cannot connect
directly.

Normal text messaging, mailbox sync, and file transfer do not require TURN.

## When To Enable It

Enable call relay on a node when:

- you want voice calls to work across restrictive NATs;
- the node has a stable public IP address;
- you can open UDP/TCP `3478`;
- you accept the bandwidth cost of relayed media.

Do not enable it just to make text messages work. It does not affect normal mailbox delivery.

## Network Requirements

Open these ports on the node host:

```bash
sudo ufw allow 3478/udp
sudo ufw allow 3478/tcp
```

If the node is behind cloud firewall rules, open the same ports there as well.

The HTTPS node endpoint still uses the reverse proxy:

```text
https://node.example.com -> reverse proxy -> 127.0.0.1:8984
```

TURN media traffic goes directly to the TURN listener:

```text
client media -> node.example.com:3478/udp or tcp
```

## Embedded TURN Mode

Embedded mode runs a TURN listener inside the node process. This is the simplest setup for one
public node.

Example:

```json
{
  "call_relay": {
    "enabled": true,
    "mode": "embedded",
    "realm": "node.example.com",
    "credential_ttl_seconds": 600,
    "embedded": {
      "listen_udp": "0.0.0.0:3478",
      "listen_tcp": "0.0.0.0:3478",
      "external_udp": "<public-ip>:3478",
      "external_tcp": "<public-ip>:3478",
      "ice_servers": [
        {
          "kind": "turn",
          "urls": [
            "turn:node.example.com:3478?transport=udp",
            "turn:node.example.com:3478?transport=tcp"
          ]
        }
      ],
      "max_allocations": 1000,
      "max_allocations_per_user": 4,
      "max_allocations_per_source_ip": 64,
      "max_bandwidth_bps_per_allocation": 256000,
      "allocation_idle_timeout_seconds": 60,
      "max_relayed_call_seconds": 7200
    }
  }
}
```

If the embedded listener binds `0.0.0.0`, configure `external_udp` and `external_tcp`.

Use the public IP address in `external_udp` and `external_tcp`, not `127.0.0.1`.

Use the public DNS name in ICE URLs:

```json
"urls": [
  "turn:node.example.com:3478?transport=udp",
  "turn:node.example.com:3478?transport=tcp"
]
```

The node validates this block on startup. If it cannot advertise at least one usable `turn:` URL, it
will refuse the config instead of silently advertising broken call relay.

## Sidecar TURN Mode

Use sidecar mode when coturn or another TURN server already runs separately:

```json
{
  "call_relay": {
    "enabled": true,
    "mode": "sidecar",
    "realm": "node.example.com",
    "credential_ttl_seconds": 600,
    "sidecar": {
      "ice_servers": [
        {
          "kind": "turn",
          "urls": [
            "turn:turn.example.com:3478?transport=udp",
            "turn:turn.example.com:3478?transport=tcp"
          ]
        }
      ],
      "auth": "shared_secret",
      "shared_secret_env": "HOGNET_TURN_SECRET"
    }
  }
}
```

Do not store the shared secret directly in JSON config. Use an environment variable or a systemd
environment file.

Example `/etc/hognet-node/env`:

```bash
HOGNET_TURN_SECRET=change-me-to-a-long-random-secret
```

Protect it:

```bash
sudo chown root:hognet-node /etc/hognet-node/env
sudo chmod 0640 /etc/hognet-node/env
```

The systemd unit from the quickstart already includes:

```ini
EnvironmentFile=-/etc/hognet-node/env
```

## Verify Descriptor Advertisement

After restart:

```bash
sudo systemctl restart hognet-node
curl -fsS https://node.example.com/node-descriptor
```

The descriptor should advertise `call_relay` service data. If it does not, check:

- `call_relay.enabled` is `true`;
- `call_relay.realm` is non-empty;
- at least one `turn:` URL exists;
- the URL target is not empty;
- the embedded wildcard listeners have `external_udp` and `external_tcp`.

## Verify TURN Reachability

From a host outside the node network, verify that the port is reachable:

```bash
nc -vz node.example.com 3478
```

UDP reachability is harder to prove with generic tools. If calls only work on some networks, collect
client call diagnostics and confirm that the selected ICE candidate pair uses the advertised TURN
server.

## Current Limits And Rejections

- Static production TURN credentials are rejected.
- `turns:` URLs are rejected until TLS TURN backend support is explicitly enabled.
- Enabled call relay config must include at least one `turn:` URL.

## Troubleshooting

### Node fails to start with `call_relay.realm must not be empty`

Set:

```json
"realm": "node.example.com"
```

### Node fails to start with `external_udp is required`

You are binding `listen_udp` to `0.0.0.0`. Add:

```json
"external_udp": "<public-ip>:3478"
```

Do the same for TCP when `listen_tcp` uses `0.0.0.0`.

### Calls connect locally but not from mobile networks

Check:

- cloud firewall allows UDP `3478`;
- OS firewall allows UDP `3478`;
- `external_udp` uses the real public IP;
- ICE URLs use the public DNS name and correct port;
- clients are using a fresh node descriptor after config changes.
