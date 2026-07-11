# Add a Network Node

Network nodes provide mailbox, routing, blob storage, and related transport capabilities. You can add
a node manually or receive node hints through an invite.

## Add Manually

1. Open **Settings**.
2. Open **Network nodes**.
3. Add the public HTTPS endpoint of a node.
4. Let the client fetch and verify the node descriptor.

Example endpoint:

```text
https://node.example.com
```

The client fetches descriptor endpoints from the node, validates the signature, checks expiration,
and stores usable capabilities locally.

## Add Through An Invite

Compact v2 invites can carry node endpoint hints. When you accept a valid invite, HOGNET can import
the inviter and merge valid node descriptors into your local node pool.

## Share Through Trusted Contacts

After a client has a valid node descriptor, that descriptor can spread through trusted contacts by
node gossip. Contacts do not need to trust the node operator; they verify the descriptor signature
and decide locally whether to keep it as a route candidate.

This is intentionally not a global registry. The node reaches other clients through invites, contact
exchange, and trusted-contact sync.

## Node Trust

Adding a node does not mean trusting the operator with message contents. Nodes see encrypted payloads
and operational metadata needed to route or store them.
