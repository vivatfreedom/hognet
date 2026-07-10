# HOGNET Architecture

HOGNET is organized as a Cargo workspace with Flutter kept as an application under
`apps/mobile`. Rust crates own protocol, identity, cryptography, discovery, storage traits, and
domain behavior. UI, Axum, SQLx, and transport implementations stay outside the domain core.

## Crate Boundaries

| Crate | Responsibility |
| --- | --- |
| `hognet-types` | Shared identifiers and timestamps only. No business logic. |
| `hognet-crypto` | Ed25519 signatures, X25519 shared keys, passphrase KDF, and message encryption helpers. |
| `hognet-protocol` | Versioned network DTOs, invite bundles, relay descriptors, and protocol envelopes. |
| `hognet-identity` | Local identity generation, device records, signing helpers, and encrypted identity bundles. |
| `hognet-relay-discovery` | Relay pool state, gossip merge, reachability state, and relay ratings. |
| `hognet-storage` | Storage traits plus SQLite persistence for encrypted identity vaults. |
| `hognet-core` | Domain orchestration for contacts, invites, relay pool exchange, and protocol handling. |
| `hognet-sdk` | Client-facing API intended for Flutter via `flutter_rust_bridge`. |

## Applications

| App | Responsibility |
| --- | --- |
| `apps/relay` | Single Axum relay node process. Implements descriptor, mailbox, health, and public aggregate stats endpoints. |
| `apps/cli` | Development CLI with placeholder identity and relay commands. |
| `apps/mobile` | Flutter client shell for creating, unlocking, file-importing, and file-exporting local identity vaults. |

## Dependency Direction

Domain crates depend inward on shared types and protocol DTOs. `hognet-core` does not depend on
Flutter, Axum, SQLx, or Quinn. The relay server owns Axum integration. Storage owns persistence
adapters behind explicit boundaries.

## Local Identity Vault

Clients persist private identity material as an encrypted identity vault in SQLite. Flutter supplies
the application data path, renders forms, and opens native file dialogs; Rust owns identity
generation, passphrase validation, Argon2id key derivation, ChaCha20Poly1305 encryption, JSON
bundle import/export, and SQLite writes. The passphrase is never stored.

## Invite Bootstrap

Invites and contact shares are transferred as text and can be rendered as QR. Current clients
generate compact v2 codes:

```text
hognet-invite-v2:<base64url-no-pad-compact-envelope>
hognet-contact-v2:<base64url-no-pad-compact-envelope>
```

The v2 envelope contains compact CBOR, compressed with zstd when that is smaller. Invite v2 codes
carry a signed `CompactInviteBundle` with issuer identity data and relay endpoint hints; contact v2
codes carry a signed `CompactContactShareBundle`. Legacy JSON v1 codes with `hognet-invite-v1:` and
`hognet-contact-v1:` prefixes are still decoded for compatibility. Files are not used for invite
exchange.

The first vertical slice is identity plus invite bootstrap:

1. A local identity signs a compact versioned invite bundle.
2. The bundle contains issuer identity metadata and relay endpoint hints.
3. The SDK verifies the invite signature, expiration, and that issuer `user_id` is derived from
   issuer `public_key`.
4. The SDK fetches relay descriptors from the endpoint hints, validates them, imports the issuer as
   a trusted contact, and merges valid relays into the local relay pool.

This keeps invite trust in the domain core while cryptographic signing remains in identity/crypto.

## Relay Bootstrap

Clients add a relay by entering a base endpoint. The SDK fetches `GET /descriptor`, expects
`Versioned<RelayDescriptor>`, verifies the current protocol version, required capabilities,
expiration, and relay descriptor signature, then persists the descriptor in SQLite. This gives the
client a relay pool before it creates invites for other users.

## Relay Node Model

`mailbox`, `relay`, and `rendezvous` are capabilities of one relay node, not separately deployed
services. A server is started with one `hognet-relay` command and advertises a single signed
`RelayDescriptor` through `GET /descriptor`. Clients can add that descriptor to their relay pool and
later spread it through gossip.

The relay persists its daemon identity, mailbox rows, auth nonce replay cache, and aggregate
operational counters in a relay-owned SQLite database. The relay id is derived from the persisted
relay signing key, so restarting or moving the SQLite file preserves relay identity.

`hognet-relay -c config.json` creates a JSON config on first start when the file is missing. The
generated public config picks a concrete high `listen` port immediately and fills
`public_endpoints` from best-effort autodetection. `hognet-relay -c config.json --local` generates a
loopback config for local development. Reverse proxy deployments set `listen` to a local bind
address and `public_endpoints` to the public HTTPS URLs advertised in the signed descriptor.

The first relay delivery slice is an HTTP persistent mailbox:

1. `POST /v1/messages` stores a versioned encrypted `MessageSend` for the recipient.
2. `GET /v1/mailbox/{user_id}` returns pending encrypted messages for that recipient.
3. `POST /v1/mailbox/{user_id}/ack` removes acknowledged message ids.

Mailbox access is not public. Relay auth is carried in request headers and signed with the user's
identity key. `POST /v1/messages` must be signed by `MessageSend.sender`; mailbox fetch and ack must
be signed by the `{user_id}` mailbox owner. The relay verifies `user_id = hash(public_key)`, validates
the Ed25519 signature over method, path, body hash, timestamps, and nonce, and persists accepted
nonces until expiry to reject replay across process restarts.

The relay is not trusted and does not decrypt message payloads. Pending messages expire by TTL, are
deleted after ack, and are also removed by startup and periodic cleanup. The relay applies configured
request body, mailbox, fetch, auth TTL, cleanup, and in-process rate limits. `GET /stats` is public
and intentionally exposes only aggregate operational counters and configured limits, not users,
message ids, nonces, public keys, ciphertext, or stored envelopes.

## Desktop Client

The first runnable client target is Linux desktop. Flutter owns the UI, and `flutter_rust_bridge`
loads `hognet-mobile-bridge` through native FFI. The Linux CMake build compiles the Rust bridge crate
and installs `libhognet_mobile_bridge.so` into the desktop bundle's `lib/` directory.

## Deferred Work

QUIC transport, push notifications, direct P2P, multi-device QR sync, and real relay health probing
are intentionally out of scope for this foundation.
