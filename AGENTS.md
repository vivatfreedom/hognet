# AGENTS.md

## Project Overview

HOGNET (Hybrid Overlay Gossip Network) is an invite-first messaging network focused on resilience,
simplicity, and decentralization.

The goal is to explore communication networks that survive infrastructure loss through
participant-driven relay discovery and gossip propagation.

HOGNET is not intended to compete with mainstream messaging platforms.

## Architecture Principles

### Identity Over Infrastructure

Users are identified by cryptographic identities.

Servers and relays are replaceable. Network continuity must not depend on a specific server.

### Gossip Over Central Authority

Network metadata should propagate through trusted peers whenever possible:

- relay announcements
- relay removals
- reachability hints
- network capabilities

### Local Trust

Trust decisions are made locally.

Clients should prefer information received from trusted contacts. The protocol must never assume
that relay operators are trusted.

### Simplicity First

Prefer a working solution over a theoretically perfect solution.

The MVP should avoid DHTs, global consensus, blockchain, distributed databases, complex federation,
and mandatory P2P.

### Small Files By Responsibility

Do not grow mega files.

Every file should have one clear responsibility and a small public surface. Split code before a file
starts mixing unrelated concerns such as routing, state transitions, forms, network calls, and visual
widgets.

Prefer decomposition that follows product boundaries:

- Flutter screens live as focused screen files.
- Reusable Flutter UI pieces live as focused widget files.
- Flutter services/adapters live outside screen files.
- Rust domain modules stay separated from transport, storage adapters, and UI bridge code.
- `flutter_rust_bridge` wrappers stay thin and should not accumulate domain behavior.

Line count is a signal, not a rule. When a file becomes hard to scan, has multiple independent
reasons to change, or requires jumping across distant sections to understand one feature, split it
before adding more behavior.

## Workspace Structure

### Apps

- `apps/mobile`: Flutter client shell using `flutter_rust_bridge`.
- `apps/relay`: Axum relay/rendezvous/mailbox server shell.
- `apps/cli`: Clap-based development CLI.

### Crates

- `hognet-types`: data structures only (`UserId`, `DeviceId`, `RelayId`, `InviteId`,
  `MessageId`, `Timestamp`). No business logic.
- `hognet-crypto`: Ed25519 signatures, X25519 shared keys, message encryption, signature
  verification. No UI, network, or database dependencies.
- `hognet-protocol`: versioned network DTOs and protocol envelopes.
- `hognet-identity`: local identity generation and device records.
- `hognet-relay-discovery`: relay pool, gossip merge, reachability state, and relay rating. No
  network implementation yet.
- `hognet-storage`: traits for identities, contacts, relay pools, and messages. No SQLite
  implementation yet.
- `hognet-core`: domain core for contacts, invites, relays, relay pool exchange, and incoming
  protocol handling. Must not depend on Flutter, Axum, SQLx, or Quinn.
- `hognet-sdk`: client-facing API for Flutter integration.

## Protocol Design Rules

Every protocol message should be versioned, forward compatible, and cryptographically signed when
appropriate.

Relay descriptors should contain:

- relay identifier
- public key
- supported capabilities
- expiration timestamp
- signature

## Technology Stack

- Rust
- Flutter
- flutter_rust_bridge
- SQLite later for local storage
- Tokio
- Quinn later for QUIC transport
- Axum
- Serde
- Tracing
- SQLx later for storage adapters

## MVP Features

Required:

- identity generation
- invite system
- relay registration
- relay discovery
- text messaging
- end-to-end encryption
- relay pool synchronization

Optional/deferred:

- direct peer-to-peer transport
- push notifications
- offline mailbox

## Development Commands

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Flutter tests may need `NO_PROXY` when a proxy is configured:

```bash
cd apps/mobile
NO_PROXY=localhost,127.0.0.1 flutter test
```

Regenerate Flutter/Rust bridge code:

```bash
scripts/frb_codegen.sh
```

Regenerate Flutter translations after editing `apps/mobile/lib/src/i18n/*.i18n.json`:

```bash
cd apps/mobile
dart run build_runner build
perl -pi -e 's/[ \t]+$//' lib/src/i18n/strings*.g.dart
```

## Decision Framework

When evaluating a feature, ask:

1. Does it improve resilience?
2. Does it improve simplicity?
3. Can the network survive without it?
4. Does it increase operational complexity?
5. Is it necessary for the MVP?

If the answer to #5 is "no", defer it.
