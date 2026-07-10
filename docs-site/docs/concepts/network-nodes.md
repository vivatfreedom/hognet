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

## Relay Naming

Older code and some internal capability names still use the word `relay`. Public product language
uses **network node** for the deployable server.
