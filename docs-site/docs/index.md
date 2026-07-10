# HOGNET

HOGNET is an invite-first messaging network for resilient communication between trusted contacts.
It is built around cryptographic identities, replaceable network nodes, local trust decisions, and
end-to-end encrypted payloads.

HOGNET is not a blockchain, cryptocurrency, Web3 project, social network, or anonymity network. The
goal is narrower: make private communication keep working when a single server, host, or operator is
lost.

## Current Status

HOGNET currently provides a working one-to-one messaging MVP:

- local cryptographic profiles with passphrase-protected encrypted vaults;
- text-first invite and contact sharing flows;
- signed network node descriptors and node discovery through trusted contacts;
- end-to-end encrypted text messaging through mailbox-capable network nodes;
- route resolution with preferred routes and fallback nodes;
- local chat history, search, reactions, edits, deletes, forwarding, read state, and presence hints;
- file transfers, voice messages, video notes, and encrypted full backups;
- Linux, Windows, and Android Flutter clients;
- voice calls in active development.

iOS and macOS clients are planned, but still need to be built, tested, and published.

The project intentionally avoids global consensus, DHTs, blockchains, and mandatory peer-to-peer
transport in the MVP.

## How HOGNET Thinks About Infrastructure

Servers in HOGNET are **network nodes**. A node may advertise capabilities such as mailbox,
relay-forwarding, blob storage, rendezvous, or call relay support. Clients verify signed descriptors
and decide locally which nodes to use.

Network operators are not trusted with plaintext. Messages and files are encrypted before they reach
a node.

```text
Alice profile  -- encrypted message -->  Network node  -- mailbox fetch -->  Bob profile
Trusted contact  -- node descriptor gossip -->  Alice and Bob
```

## Start Here

- New user: [Getting started](getting-started/overview.md)
- Running infrastructure: [Node operator overview](node-operator/overview.md)
- Understanding the design: [Core concepts](concepts/identities.md)
- Building from source: [Developer guide](developers/build-from-source.md)
