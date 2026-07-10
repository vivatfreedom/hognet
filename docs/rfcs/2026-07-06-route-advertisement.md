# RFC: Route Advertisement

Status: Accepted architecture direction

Implementation status: implemented in a6c72f0 after full routing-layer verification.

## Goal

Define how a user publishes signed route candidates that tell trusted contacts where to try delivery
first, without turning any node into the user's permanent address.

Route advertisements are user-specific metadata. They are carried through encrypted trusted-contact
exchange and may be forwarded only as unchanged signed objects.

## Route Purposes And Candidates

```rust
// Uses custom string serde:
// known values serialize as canonical strings, unknown strings become Unknown(value).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoutePurpose {
    MessageDelivery,
    MailboxSync,
    Rendezvous,
    BlobTransfer,
    Presence,
    Unknown(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "target_kind", rename_all = "snake_case")]
pub enum RouteCandidateTarget {
    Node { node_id: NodeId },
    Direct { encrypted_hint: Vec<u8> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteCandidate {
    pub purpose: RoutePurpose,
    pub target: RouteCandidateTarget,
    pub priority: u16,
    pub expires_at: Timestamp,
}
```

Rules:

- `RoutePurpose` describes what the client wants to do.
- `NodeCapability` describes what a node can do.
- Resolver policy maps purpose and target into required capabilities.
- Lower `priority` means try earlier.
- Candidates with `expires_at <= now` are ignored.
- `RoutePurpose::Unknown(_)` candidates are ignored by clients that do not understand them.
- Direct targets must not expose public addressing data by default; transport-specific direct data
  goes in `encrypted_hint`.
- Route advertisements never carry endpoint addresses directly; endpoints and transports belong to
  signed node descriptors.

Purpose-to-capability defaults:

- `MessageDelivery` to node requires `Mailbox`, `RelayForward`, or `TrustedRepeater`.
- `MailboxSync` to node requires `Mailbox`.
- `Rendezvous` to node requires `Rendezvous` or `P2pRendezvous`.
- `BlobTransfer` to node requires `BlobStore`.
- `Presence` to node requires mailbox, rendezvous, or a future presence-specific capability.
- `RouteCandidateTarget::Direct` is valid only for purposes whose transport can use an encrypted
  direct hint.

## User Route Advertisement

```rust
pub const MAX_ROUTE_ADVERTISEMENT_CANDIDATES: usize = 8;
pub const MAX_ROUTE_ADVERTISEMENT_BYTES: usize = 16 * 1024;
pub const MAX_ROUTE_CANDIDATE_HINT_BYTES: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserRouteAdvertisement {
    pub user_id: UserId,
    pub sequence: u64,
    pub issued_at: Timestamp,
    pub expires_at: Timestamp,
    pub candidates: Vec<RouteCandidate>,
    pub signature: Vec<u8>,
}
```

The signing payload includes domain string `hognet-user-route-advertisement-v1`, all fields except
`signature`, and stable candidate ordering.

Rules:

- Advertisements contain at most 8 candidates.
- Encoded advertisements must be at most 16 KiB before encryption.
- Each direct target `encrypted_hint` must be at most 1 KiB.
- `user_id` must match the signing public-key-derived user id.
- `signature` must verify against the user's identity signing key.
- `sequence` is monotonic for the advertising user.
- Clients reject advertisements whose `expires_at <= now`.
- Clients reject advertisements whose `issued_at` is too far in the future.
- Clients keep the highest valid sequence per `user_id`.
- An older sequence never overwrites a newer stored advertisement.
- Equal sequence with different content is invalid or suspicious and does not overwrite.
- Advertisements may contain zero usable candidates, which explicitly says "no preferred route
  currently available" until expiry.

Recommended defaults:

- default advertisement lifetime: 7 days;
- refresh before half of lifetime has elapsed;
- publish when the selected preferred set changes materially;
- default publish cooldown after automatic policy change: 10 minutes;
- bypass cooldown only for manual pin changes, identity restore, first advertisement after unlock,
  or when the currently published preferred route is invalid or expired;
- use saturating timestamp arithmetic.

## Passive Exchange

When trusted contacts already communicate, the sender should attach its current self-signed route
advertisement to normal encrypted contact exchange:

- direct messages;
- profile updates;
- presence updates;
- join acknowledgements;
- contact-share flows;
- explicit route advertisement refresh messages when the route set changes.

This turns ordinary contact traffic into route freshness without building a search overlay.
