# Getting Started

The first HOGNET setup has four steps:

1. Create or import a local profile.
2. Add at least one network node.
3. Create an invite or accept one from a trusted contact.
4. Start a one-to-one chat.

Profiles and contacts are local-first. A network node helps devices exchange encrypted payloads, but
does not own your identity or trust decisions.

## What You Need

- A HOGNET client build for your platform.
- A passphrase for your local encrypted profile.
- Either a network node URL or an invite from someone you trust.

## Recommended First Path

If you are trying HOGNET alone:

1. Run or use a network node.
2. Create a profile on your first device.
3. Add the node in Settings or during bootstrap.
4. Create an invite and open it from another HOGNET client.

If someone invited you:

1. Create a profile.
2. Paste or scan the invite.
3. Let the client import the inviter and node hints from the invite.

## Run Your First Network Node

If you want to host your own infrastructure, start with the
[node quickstart](../node-operator/quickstart.md). It installs the network node binary, creates a
systemd service, and prints the endpoint you can add in the client.

If you already use containers or run a Raspberry Pi with a 64-bit OS, the
[Docker guide](../node-operator/docker.md) is usually the shortest path.

For a manual production setup with reverse proxy, TLS, configuration, and troubleshooting notes, use
[Deploy a Network Node](../node-operator/deploy-network-node.md).

After the node is reachable, add it from the client using
[Add a Network Node](add-network-node.md).

## Security Model In One Sentence

Trust comes from cryptographic identities and local contact decisions, not from a central account
server.
