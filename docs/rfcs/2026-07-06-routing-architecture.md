# RFC: Routing Architecture

Status: Accepted architecture direction

Implementation status: implemented in a6c72f0 after full routing-layer verification.

## Goal

Define the routing language used by HOGNET clients to deliver messages and future network traffic
without turning any relay into a user's permanent address.

Routing exists for resilience, not for user configuration.

Users manage contacts and invites. The client manages routes. The network manages recovery.

Product credo: living networks find a path.

## Model

The routing model is:

```text
Identity -> RoutePurpose -> RouteCandidate -> Node -> Endpoint -> Transport
```

Each layer has one job:

- `Identity`: who a participant is;
- `RoutePurpose`: what the client needs to do;
- `RouteCandidate`: where that purpose may be attempted;
- `Node`: infrastructure or device that provides capabilities;
- `Endpoint`: a concrete way to reach a node;
- `Transport`: the connection mechanism for an endpoint.

`Relay` is no longer the root domain concept. A relay is a node with capabilities such as mailbox,
rendezvous, relay-forward, and optional blob-store.

## Principles

- Preferred routes are load-shaping hints, not identity or availability boundaries.
- Node descriptors are infrastructure metadata and may be shared through trusted contacts.
- User route advertisements are user-specific metadata and stay inside encrypted trusted-contact
  exchange.
- Contacts may forward another user's route advertisement only as an unchanged signed object.
- Clients trust a route advertisement only when it is signed by the advertised user.
- Clients trust a node descriptor only when it is signed by the node key and not expired.
- Passive route advertisement exchange is the default.
- Active route discovery is experimental future work.
- The resolver must support future P2P, rendezvous, mesh, and other transports without changing
  business logic.

## Core Documents

- [Node Descriptor](2026-07-06-node-descriptor.md): what a node is, what it can do, and how it can be reached.
- [Route Advertisement](2026-07-06-route-advertisement.md): how users publish preferred and fallback route candidates.
- [Route Resolver](2026-07-06-route-resolver.md): how clients choose ordered routes for a purpose.
- [Node Gossip](2026-07-06-node-gossip.md): how signed node descriptors spread through trusted contacts.
- [Active Route Discovery](2026-07-06-active-route-discovery.md): experimental bounded lookup for stale route caches.

## Product UX

The primary UI presents network health, not routing internals:

```text
Network: connected
Network: recovering
Network: no available path
```

Primary UI must not expose protocol nouns such as `NodeDescriptor`, `RouteCandidate`, `Transport`,
`Capability`, or `PreferredRouteAdvertisement`.

Settings may expose a simple network nodes view:

- add a node from a link or QR code;
- check node status;
- remove a node manually.

Scoring, fallback selection, gossip, preferred routes, transport selection, descriptor refresh, and
advertisement publishing are automatic.
