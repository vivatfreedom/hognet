# Routing

Routing in HOGNET is designed around replaceable paths. If one node stops working, clients can try
another valid route.

## Route Advertisements

Clients can store route advertisements that say which node paths are useful for reaching a contact.
Advertisements are signed and validated before use.

## Preferred Routes

The route resolver prefers known-good routes and can fall back to other available nodes. This keeps
delivery from depending on one fixed endpoint.

## Mailbox Delivery

The current MVP uses HTTP mailbox delivery through network nodes. Payloads are encrypted before they
are uploaded and are removed after acknowledgement or TTL cleanup.

## Future Transport

Direct peer-to-peer and QUIC-based transports are intentionally deferred. The mailbox route remains
the simple baseline fallback.
