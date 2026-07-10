# Messaging

HOGNET supports one-to-one encrypted messaging through mailbox-capable network nodes.

## Current Message Features

- encrypted text messages;
- local chat history;
- pagination and search;
- retryable failed sends;
- reactions;
- message edits and deletes;
- forwarding metadata;
- read and delivery state;
- presence hints.

## Delivery Path

1. The sender encrypts the payload for the recipient.
2. The client picks a route through a network node.
3. The node stores the encrypted mailbox item.
4. The recipient fetches, decrypts, and acknowledges the message.

Nodes do not decrypt message contents.
