# Protocol Overview

HOGNET protocol messages are versioned and designed to be forward-compatible.

## Identity And Signatures

User identity is cryptographic. Requests that act on user data are signed with the user's identity
key. Network node descriptors are also signed.

## Compact Invites

Current clients generate compact v2 codes:

```text
hognet-invite-v2:<base64url-no-pad-compact-envelope>
hognet-contact-v2:<base64url-no-pad-compact-envelope>
```

The envelope contains compact CBOR and is compressed with zstd when compression is smaller.

## Node Descriptors

Node descriptors advertise:

- node identity;
- public endpoints;
- supported capabilities;
- expiration;
- signature.

Clients reject invalid or expired descriptors.

## Mailbox Messages

The current baseline delivery path is HTTP mailbox:

```http
POST /v1/messages
GET  /v1/mailbox/{user_id}
POST /v1/mailbox/{user_id}/ack
```

Payloads are encrypted before upload. The network node verifies request signatures and stores only
encrypted envelopes.

## Compatibility

Some APIs and crate names still contain `relay` for historical reasons. Public docs describe the
deployable server as a network node.
