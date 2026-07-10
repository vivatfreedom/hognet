# RFC: Active Route Discovery

Status: Experimental future work

Implementation status: protocol, storage, and SDK support implemented in a6c72f0 after full routing-layer verification.

## Goal

Define a possible future fallback when passive route advertisement exchange and node descriptor
gossip do not keep route caches fresh enough for real use.

This is not part of the core first implementation.

## Query And Response

Route lookup asks trusted contacts for the latest self-signed route advertisement for a target user.

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteHintQuery {
    pub query_id: MessageId,
    pub target_user_id: UserId,
    pub wanted_purposes: Vec<RoutePurpose>,
    pub requester_user_id: UserId,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
    pub remaining_hops: u8,
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteHintResponse {
    pub query_id: MessageId,
    pub target_user_id: UserId,
    pub advertisement: UserRouteAdvertisement,
    pub node_descriptors: Vec<NodeDescriptor>,
    pub found_at: Timestamp,
}
```

## Rules

- Queries are signed by the requester to prevent unauthenticated route-search spam.
- Each node deduplicates by `query_id`.
- Each node stores a short-lived reverse route for returning responses.
- `remaining_hops` is decremented before forwarding.
- Query forwarding stops when `remaining_hops == 0` or `expires_at <= now`.
- A node answers from local cache only if the cached advertisement is valid and not expired.
- Responses carry the signed advertisement and any missing node descriptors referenced by usable
  candidates.
- Intermediate contacts do not modify `advertisement`.
- Route lookup requests are visible to intermediate trusted contacts, so clients must rate-limit and
  avoid unnecessary lookups.

Recommended defaults if implemented:

- default route lookup hops: 3;
- hard maximum route lookup hops: 6;
- query TTL: 2 minutes;
- fanout per hop: 3 to 5 trusted contacts selected by recent reachability;
- per-requester and global rate limits;
- no route-query forwarding to blocked, untrusted, or muted contacts.

## Storage

```text
route_query_seen
- query_id TEXT PRIMARY KEY
- target_user_id TEXT NOT NULL
- received_from_user_id TEXT NULL
- seen_at_millis INTEGER NOT NULL
- expires_at_millis INTEGER NOT NULL

route_query_reverse_routes
- query_id TEXT PRIMARY KEY
- previous_hop_user_id TEXT NOT NULL
- expires_at_millis INTEGER NOT NULL
```

## Out Of Scope

- global public DHT;
- public lookup of arbitrary users by user id;
- relay-side user route registries;
- forwarding queries to blocked, untrusted, or muted contacts.
