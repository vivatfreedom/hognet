# RFC: Node Descriptor

Status: Accepted architecture direction

Implementation status: implemented in a6c72f0 after full routing-layer verification.

## Goal

Define the signed infrastructure object that describes a HOGNET node, its capabilities, endpoints,
and connection transports.

Existing relay descriptors are migration input for this model. Strategically, a relay is a node with
mailbox, rendezvous, relay-forward, and optional blob-store capabilities.

## Data Model

```rust
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_NODE_ENDPOINTS_PER_DESCRIPTOR: usize = 16;
pub const MAX_NODE_DESCRIPTOR_BYTES: usize = 32 * 1024;
pub const MAX_NODE_CAPABILITIES_PER_DESCRIPTOR: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EndpointId(pub String);

// Uses custom string serde:
// known values serialize as canonical strings, unknown strings become Unknown(value).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeTransport {
    Https,
    Quic,
    WebSocket,
    Tor,
    Unknown(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndpointMetadata {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeEndpoint {
    pub endpoint_id: EndpointId,
    pub transport: NodeTransport,
    pub address: String,
    pub priority: u16,
    pub declared_cost: u16,
    pub metadata: EndpointMetadata,
}

// Uses custom string serde:
// known values serialize as canonical strings, unknown strings become Unknown(value).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeCapability {
    Mailbox,
    Rendezvous,
    BlobStore,
    RelayForward,
    P2pRendezvous,
    TrustedRepeater,
    CallSfu,
    VideoSfu,
    PushGateway,
    Unknown(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDescriptor {
    pub node_id: NodeId,
    pub public_key: Vec<u8>,
    pub endpoints: Vec<NodeEndpoint>,
    pub capabilities: BTreeSet<NodeCapability>,
    pub issued_at: Timestamp,
    pub expires_at: Timestamp,
    pub signature: Vec<u8>,
}
```

## Validation

- Encoded node descriptors must be at most 32 KiB before encryption or transport wrapping.
- Descriptors may contain at most 16 endpoints.
- Descriptors may contain at most 32 capabilities, including unknown capabilities.
- `node_id` is derived from the node public key.
- `NodeDescriptor.signing_bytes()` includes domain string `hognet-node-descriptor-v1`, all fields
  except `signature`, and stable ordering for endpoints and capabilities.
- Clients accept a node descriptor only when the signature verifies against `public_key`.
- Clients reject descriptors whose `expires_at <= now`.
- Clients reject descriptors whose `issued_at` is too far in the future.
- `endpoint_id` must be unique within a node descriptor and stable across descriptor refreshes while
  the endpoint is still the same endpoint.
- `NodeTransport::Unknown(_)` never satisfies a required transport match.
- `NodeCapability::Unknown(_)` never satisfies a required capability match.

## Endpoint Selection

Endpoint `address` is interpreted by `transport`; for `Https` it is an HTTPS URL.

Endpoint `priority` is the node operator's preferred order for that node's endpoints.

Endpoint `declared_cost` is the node operator's baseline cost hint, not a client trust decision. The
resolver computes local effective cost, for example:

```text
effective_cost = declared_cost + local_policy_penalty + reachability_penalty
```

Clients may clamp, ignore, or override `declared_cost` according to local policy.

Endpoint metadata is optional transport-specific data and must not be required for generic routing.

Node endpoints are ordered by endpoint `priority`, effective cost, reachability score, transport
support, and local network policy.

## Capabilities

`NodeCapability` is an extensible typed set because node capabilities will grow over time. New
clients may add first-class capabilities such as `CallSfu`, `VideoSfu`, or `PushGateway`. Older
clients preserve those values as `Unknown(String)` and do not use them for routing.

Resolver code should use helper methods such as `node.supports(NodeCapability::Mailbox)` instead of
comparing raw strings.
