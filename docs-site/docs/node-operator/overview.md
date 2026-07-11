# Node Operator Overview

A HOGNET network node is the deployable server process currently built from `apps/relay`.

The binary name is still `hognet-relay` for compatibility with the repository history, but public
documentation describes the deployed server as a **network node**.

## What A Node Does

Depending on configuration and advertised capabilities, a node can provide:

- mailbox endpoints for encrypted messages;
- blob storage endpoints for file transfers;
- descriptor endpoints;
- optional call relay credential endpoints.

A node is not a chat server in the traditional sense. It does not own user accounts, contact lists,
or plaintext messages. Clients use cryptographic identities and signed requests; the node stores and
forwards encrypted payloads.

## Trust Boundary

Node operators are not trusted with plaintext. The node stores encrypted payloads and verifies signed
requests.

Operators can observe operational metadata such as source IPs, request timing, payload sizes, queue
sizes, and storage usage. They should not be able to read message text, media contents, identities
not present in signed protocol data, or TURN credentials beyond the short-lived values they issue.

## Recommended Deployment

The recommended public deployment is:

```text
Client -> HTTPS reverse proxy -> hognet-relay on localhost -> SQLite
```

The reverse proxy owns TLS. The node process listens on a local HTTP address.

For most operators this means:

- one Linux VPS or home server;
- a DNS name such as `node.example.com`;
- TCP ports `80` and `443` open for the reverse proxy;
- optional UDP/TCP `3478` open only if the node also provides call relay / TURN;
- persistent storage under `/var/lib/hognet-node`.

## Operator Responsibilities

You are responsible for:

- keeping the node binary updated;
- backing up the SQLite database if you care about queued offline messages and blob sessions;
- keeping TLS certificates valid on the reverse proxy;
- monitoring disk usage and logs;
- publishing only endpoints that clients can actually reach.

You are not responsible for:

- managing user accounts;
- decrypting messages;
- coordinating global consensus;
- running a central directory.

## Start Here

Use the [quickstart](quickstart.md) for a one-command install path on a Linux `x86_64` or
`arm64`/`aarch64` server.

Use [manual deployment](deploy-network-node.md) if you want to build from source, customize systemd,
or inspect every step.

Use [Docker](docker.md) if you already operate containers or want a simple multi-arch path for
`linux/amd64` and `linux/arm64` hosts such as a Raspberry Pi running a 64-bit OS.

Use [configuration](configuration.md) when changing limits, storage paths, logging, or public
endpoints.

Use [call relay and TURN](call-relay-turn.md) only when this node should help WebRTC calls connect
through restrictive NATs.
