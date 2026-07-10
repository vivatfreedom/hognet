# Architecture

HOGNET is a Rust and Flutter workspace. Rust owns protocol, identity, cryptography, storage, routing,
and high-level client APIs. Flutter owns the user interface and platform integrations.

## Boundary Rule

The domain core does not depend on Flutter, Axum, SQLx, or a specific transport implementation.

```text
Flutter client
  -> hognet-sdk
     -> hognet-core
        -> hognet-protocol
        -> hognet-crypto
     -> hognet-storage

apps/relay network node
  -> hognet-protocol
```

## Main Layers

- `hognet-types`: shared identifiers and timestamps.
- `hognet-crypto`: signatures, shared keys, passphrase KDF, and encryption helpers.
- `hognet-protocol`: versioned DTOs and wire envelopes.
- `hognet-identity`: local identity generation and encrypted identity bundles.
- `hognet-storage`: traits and SQLite adapters.
- `hognet-core`: domain behavior for contacts, invites, routing, and incoming protocol handling.
- `hognet-sdk`: client-facing API for Flutter integration.
- `apps/relay`: the deployable network node process.
- `apps/mobile`: Flutter client.

## Persistence

Clients store local profile state in SQLite. Network nodes also use SQLite for node identity,
mailbox rows, blob-session state, nonce replay cache, counters, and settings.
