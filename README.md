<p align="center">
  <img src="assets/logo.svg" alt="HOGNET logo" width="120">
</p>

<p align="center">
  English | <a href="README.ru.md">Русский</a> | <a href="README.es.md">Español</a> | <a href="README.zh.md">中文</a>
</p>

# HOGNET

Hybrid Overlay Gossip Network.

> There is always another way.

HOGNET is an invite-first messaging network for resilient communication between trusted contacts.
It is built around cryptographic identities, replaceable network nodes, local trust decisions, and
end-to-end encrypted payloads.

HOGNET is not a blockchain, cryptocurrency, Web3 project, social network, or anonymity network. The
goal is narrower: keep private communication working when a single server, host, route, or operator
is lost.

## Screenshots

<p align="center">
  <img src="assets/screenshots/desktop-chat-light.png" alt="HOGNET desktop chat screenshot" width="840">
</p>

<p align="center">
  <img src="assets/screenshots/mobile-chat-light.png" alt="HOGNET Android chat screenshot" width="260">
</p>

## What Is HOGNET?

Most messengers ask:

> Which server owns this user?

HOGNET asks:

> How can I reach this identity today?

Users are identified by cryptographic identities, not by server accounts. Network nodes help move
encrypted data, but they are replaceable. Routes are discovered, advertised, forgotten, and replaced
as the network changes.

## Philosophy

HOGNET follows a few simple ideas:

- people own identities;
- nodes are replaceable;
- routes are replaceable;
- trust is local;
- operators are not trusted with plaintext;
- the app should work out of the box like a normal messenger, with the network complexity hidden
  from everyday users;
- communication should survive infrastructure loss.

Identity belongs to people. Nodes belong to the network. Routes belong to the moment.

## Current Capabilities

Today HOGNET already supports:

- end-to-end encrypted one-to-one messaging;
- invite-first identity and contact exchange;
- self-hosted network nodes;
- signed node descriptors and node gossip;
- route advertisements and fallback delivery;
- encrypted local profiles and portable backups;
- encrypted file transfer;
- voice messages and video notes;
- one-to-one voice calls in active development;
- Linux, Windows, and Android Flutter clients.

Still intentionally deferred:

- group chats;
- video calls;
- mandatory peer-to-peer transport;
- global consensus, DHTs, blockchain, or distributed databases.

## Downloads

Latest client builds are published through
[GitHub Releases](https://github.com/vivatfreedom/hognet/releases).

| Platform | Download |
| --- | --- |
| Windows x64 | [hognet-windows-x64.zip](https://github.com/vivatfreedom/hognet/releases/latest/download/hognet-windows-x64.zip) |
| Linux x64 | [hognet-linux-x64.tar.gz](https://github.com/vivatfreedom/hognet/releases/latest/download/hognet-linux-x64.tar.gz) |
| Android arm64/x86_64 | [hognet-android-arm64-x86_64.apk](https://github.com/vivatfreedom/hognet/releases/latest/download/hognet-android-arm64-x86_64.apk) |
| macOS | WIP |
| iOS | WIP |

## Languages

The client currently ships with English, Russian, Spanish, Portuguese, Indonesian, French, German,
Turkish, Ukrainian, and Chinese. On first launch it follows the system language when supported and
falls back to English.

## Architecture

HOGNET is a Rust and Flutter monorepo. The Rust side is split into small crates for types, crypto,
protocol DTOs, identity, route discovery, storage, domain logic, and the client-facing SDK. The
domain core does not depend on Flutter, Axum, SQLx, or platform UI code.

Start here:

- [Architecture](docs-site/docs/developers/architecture.md)
- [Protocol Overview](docs-site/docs/developers/protocol-overview.md)
- [Repository Layout](docs-site/docs/developers/repository-layout.md)

## Applications

### Mobile/Desktop Client

`apps/mobile` is the Flutter client for mobile and desktop. Rust owns identity, crypto, SQLite
storage, node clients, message sync, file transfer, and call signaling. Flutter owns the platform
UI and integrations.

### Network Node

`apps/relay` is one deployable Axum network node. The binary is still named `hognet-relay` for
repository compatibility. A node may advertise mailbox, relay-forwarding, rendezvous, blob-storage,
and call-relay capabilities.

Node operators store encrypted payloads only. Clients verify signed descriptors and decide locally
which nodes to use. Nodes can run from Linux release binaries or the multi-arch Docker image
`ghcr.io/vivatfreedom/hognet-node`, including ARM64 hosts such as Raspberry Pi 4/5 with a 64-bit OS.
See [Node Quickstart](docs-site/docs/node-operator/quickstart.md),
[Docker](docs-site/docs/node-operator/docker.md),
[Deploy a Network Node](docs-site/docs/node-operator/deploy-network-node.md),
[Configuration](docs-site/docs/node-operator/configuration.md), and
[Call Relay and TURN](docs-site/docs/node-operator/call-relay-turn.md).

### CLI

`apps/cli` is currently a placeholder development CLI. It is not a supported user or operator
interface yet.

## Current Focus

Current work is focused on:

- polishing one-to-one voice calls;
- improving mobile and desktop UX;
- building, testing, and publishing iOS and macOS clients;
- preparing public documentation;
- moving toward group chats;
- exploring direct/P2P transport while keeping mailbox delivery as a fallback.

## Development

Main checks:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd apps/mobile
flutter pub get
flutter analyze
NO_PROXY=localhost,127.0.0.1 flutter test
```

`NO_PROXY` may be needed when a local HTTP proxy is configured because Flutter tooling talks to
`flutter_tester` and the VM service over local WebSockets.

Useful commands:

```bash
scripts/frb_codegen.sh
cd apps/mobile
dart run slang
perl -pi -e 's/[ \t]+$//' lib/src/i18n/strings*.g.dart
```

Public documentation site:

```bash
cd docs-site
python -m pip install -r requirements.txt
mkdocs serve
mkdocs build --strict
```

For node installation, systemd setup, reverse proxy configuration, and production notes, use the
[node operator documentation](docs-site/docs/node-operator/deploy-network-node.md). For desktop app
builds, see [scripts](scripts/).

## License

HOGNET Community Edition is licensed under AGPL-3.0. Commercial licensing may be available for
future enterprise extensions. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

> There is always another way.
