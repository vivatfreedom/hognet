# Network Nodes

A HOGNET network node is a replaceable infrastructure endpoint. Clients use nodes for delivery and
discovery, but do not treat node operators as trusted parties.

## Capabilities

A node can advertise capabilities such as:

- mailbox storage for encrypted messages;
- relay-forwarding for delivery through known endpoints;
- rendezvous support;
- blob storage for file transfer chunks;
- call relay support for WebRTC fallback.

Capabilities are advertised through signed node descriptors.

## Descriptor Verification

Clients verify descriptor signatures and expiration before using a node. The descriptor tells clients
which public endpoints and capabilities are available.

## Node Gossip

Trusted contacts can exchange node descriptor information. This lets usable infrastructure spread
without a central registry.

This is how a self-hosted node can become useful beyond the device that first added it:

1. A client adds the node endpoint and verifies its signed descriptor.
2. The client stores the descriptor in its local node pool.
3. During invite handling, contact exchange, startup sync, or trusted-contact online transitions,
   clients can exchange descriptor digests and request missing descriptors.
4. Trusted contacts can merge valid, unexpired descriptors into their own local node pools.

Node gossip is trust-bounded infrastructure gossip. It does not create a public node directory, does
not say which user prefers which node, and does not make the node operator trusted with plaintext.

## Relay Naming

Older code and some internal capability names still use the word `relay`. Public product language
uses **network node** for the deployable server.
