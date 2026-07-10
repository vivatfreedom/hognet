# RFC: Route Resolver

Status: Accepted architecture direction

Implementation status: implemented in a6c72f0 after full routing-layer verification.

## Goal

Define the shared routing component used by message delivery, mailbox sync, file transfer control
messages, receipts, profile updates, presence updates, and future rendezvous.

Callers should not read descriptor storage directly or choose relays themselves.

## Inputs

The resolver takes:

```text
target_user_id
route purpose
current time
local route cache
node pool
active direct/P2P state
local policy
```

It returns ordered route candidates and endpoint choices suitable for the requested purpose.

## Message Delivery Order

For `RoutePurpose::MessageDelivery`, the preferred order is:

1. active direct P2P session if present and valid;
2. `MessageDelivery` direct candidate from a fresh signed advertisement, if supported;
3. `Rendezvous` candidate when a direct connection can be attempted;
4. preferred `MessageDelivery` node candidates whose nodes support mailbox, relay-forward, or
   trusted-repeater delivery;
5. fallback `MessageDelivery` route candidates;
6. compatible local node pool candidates.

While the existing send path still has `MessageSend.relay_hint`, only the transport adapter should
fill that legacy field after route resolution chooses a node endpoint. The routing layer itself must
not expose relay ids.

## Local Route Policy

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreferredRoutePolicy {
    Automatic,
    PinnedPreferred { node_id: NodeId },
    PinnedStrict { node_id: NodeId },
    PrivacyFirst,
    ResilienceFirst,
}
```

Policy behavior:

- default policy is `Automatic`;
- route policy is primarily client-managed and not part of normal user workflow;
- `PinnedPreferred` is for diagnostics, power-user tools, managed deployments, or future advanced
  settings;
- `PinnedStrict` is an advanced escape hatch and must not be shown in primary UI;
- pinning means "try this first", not "only this route";
- if a pinned node is invalid or expired, it is not advertised as usable until a fresh valid
  descriptor is available;
- fallback routes remain available unless strict behavior is explicitly enabled.

## Scoring

Automatic scoring considers:

- node descriptor validity and expiry horizon;
- required capabilities for the route purpose;
- endpoint reachability and supported transports;
- recent delivery success and failure counts;
- latency;
- recent descriptor freshness;
- contact or local operator trust source;
- local device constraints such as metered network or battery mode.

Endpoint scoring rules:

- endpoint failures update `node_endpoint_scores` first;
- node score is an aggregate over descriptor validity, endpoint health, successful deliveries, and
  recent failures;
- if all endpoints for a node are currently unreachable, the resolver demotes or suppresses the node
  for normal delivery, but does not immediately erase the aggregate node score;
- node score decays from aggregate endpoint failure and time;
- endpoint scores carry precise failure history for each transport/address;
- recovery checks may still probe a low-frequency endpoint for a demoted node when the descriptor is
  valid and local policy allows recovery traffic.

The policy engine uses hysteresis:

- do not switch preferred route for tiny score differences;
- do not publish a new advertisement more often than a cooldown unless the current preferred route is
  clearly invalid;
- demote expired or unreachable preferred nodes quickly;
- keep a small fallback set of healthy route candidates.

Recommended published set:

```text
preferred candidates: 1 to 2 best route candidates
fallback candidates: next 2 to 4 healthy route candidates
```

## Polling And Load Shaping

Preferred routes affect polling cadence. They do not disable fallback polling.

Recommended behavior:

- poll preferred mailbox nodes at the normal message-sync cadence;
- poll fallback mailbox nodes less frequently;
- poll other known valid mailbox-capable nodes occasionally for recovery and discovery;
- apply exponential backoff to unreachable nodes;
- refresh descriptors separately from mailbox polling;
- do not poll expired nodes except for slow recovery checks through known endpoints.

## Storage

```text
local_route_policy
- local_user_id TEXT PRIMARY KEY
- policy_json TEXT NOT NULL
- updated_at_millis INTEGER NOT NULL

node_scores
- node_id TEXT PRIMARY KEY
- success_count INTEGER NOT NULL
- failure_count INTEGER NOT NULL
- last_success_at_millis INTEGER NULL
- last_failure_at_millis INTEGER NULL
- last_latency_millis INTEGER NULL
- last_checked_at_millis INTEGER NULL

node_endpoint_scores
- node_id TEXT NOT NULL
- endpoint_id TEXT NOT NULL
- success_count INTEGER NOT NULL
- failure_count INTEGER NOT NULL
- last_success_at_millis INTEGER NULL
- last_failure_at_millis INTEGER NULL
- last_latency_millis INTEGER NULL
- last_effective_cost INTEGER NULL
- last_checked_at_millis INTEGER NULL
- PRIMARY KEY (node_id, endpoint_id)
```

## SDK Surface

```text
list_nodes -> include capabilities/endpoints/preferred/fallback/source/scoring fields
list_relays -> compatibility or UI-filtered view of relay-capable nodes
set_preferred_route_policy(policy)
resolve_routes(target_user_id, purpose)
```
