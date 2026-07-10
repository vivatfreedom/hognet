# Invites and Trust

HOGNET uses local trust. Accepting an invite means your client imports a contact based on a signed
bundle and your local decision.

## What An Invite Contains

A compact v2 invite can contain:

- issuer identity data;
- a signature from the issuer;
- expiration data;
- node endpoint hints.

The invite is text-first and QR-ready. It is not a file exchange.

## What An Invite Does Not Do

An invite does not create a central account, register a global username, or make a node operator
trusted.

## Local Trust

Trust decisions stay local. A node can carry encrypted messages, but contacts and descriptors are
accepted only after local validation.
