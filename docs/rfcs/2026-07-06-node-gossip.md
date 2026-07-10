# RFC: Node Gossip

Status: Accepted architecture direction

Implementation status: implemented in a6c72f0 after full routing-layer verification.

## Goal

Define how signed node descriptors spread through trusted contacts without creating relay-side user
route registries or public user lookup.

Node descriptor gossip is infrastructure gossip. It does not say which user prefers which node.

## Messages

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDescriptorDigestEntry {
    pub node_id: NodeId,
    pub descriptor_hash: [u8; 32],
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDescriptorDigest {
    pub digest_id: MessageId,
    pub entries: Vec<NodeDescriptorDigestEntry>,
    pub generated_at: Timestamp,
    pub remaining_hops: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDescriptorRequest {
    pub request_id: MessageId,
    pub descriptor_hashes: Vec<[u8; 32]>,
    pub requested_at: Timestamp,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDescriptorBundle {
    pub bundle_id: MessageId,
    pub descriptors: Vec<NodeDescriptor>,
    pub generated_at: Timestamp,
    pub remaining_hops: u8,
}
```

## Rules

- Descriptor hash is the SHA-256 hash of canonical serialized `NodeDescriptor`.
- Full descriptors are sent only when the peer does not already know the digest entry.
- Clients accept only valid, unexpired, signed node descriptors.
- Clients deduplicate by descriptor hash and bundle/digest id.
- Clients forward only to trusted contacts.
- Clients never remove a node because a third party omitted it from a digest.
- Node removal requires local user action or a future signed node-key removal message.
- If a bundle contains mixed valid and invalid descriptors, clients store valid descriptors and drop
  invalid ones.

Recommended defaults:

- default node descriptor gossip hops: 4;
- hard maximum node descriptor gossip hops: 6;
- maximum descriptors per bundle: 20;
- per-contact node descriptor gossip rate limit;
- digest exchange on startup, trusted-contact online transition, manual node add, and descriptor
  refresh.

## Storage

```text
node_descriptors
- node_id TEXT PRIMARY KEY
- descriptor_json TEXT NOT NULL
- updated_at_millis INTEGER NOT NULL

node_descriptor_sources
- node_id TEXT NOT NULL
- descriptor_hash BLOB NOT NULL
- received_from_user_id TEXT NULL
- received_at_millis INTEGER NOT NULL
- source TEXT NOT NULL
- PRIMARY KEY (node_id, descriptor_hash, received_from_user_id)

node_gossip_seen
- gossip_id TEXT PRIMARY KEY
- seen_at_millis INTEGER NOT NULL
- expires_at_millis INTEGER NOT NULL
```

Rules:

- keep node descriptors keyed by `node_id`;
- store source metadata for diagnostics and abuse handling;
- expire `node_gossip_seen` rows aggressively.

## Data Flows

Manual node or relay add:

1. User adds a node endpoint. In current UI this may still be shown as adding a relay.
2. SDK fetches and validates the descriptor endpoint.
3. Storage saves the `NodeDescriptor`.
4. Node and endpoint scoring record an initial reachable result.
5. Node descriptor gossip announces a digest or bundle to trusted contacts.

Node descriptor refresh:

1. SDK retrieves a new descriptor from known node endpoints.
2. If `node_id` matches and descriptor is valid, storage replaces the old descriptor.
3. Node descriptor gossip announces the new descriptor hash.
4. Route policy recomputes scores and published candidates.

Trusted contact online:

1. Clients exchange node descriptor digests.
2. Each side requests missing descriptors.
3. Each side stores valid advertisements and descriptors.
4. Queued outgoing work may be retried using the refreshed route cache.
