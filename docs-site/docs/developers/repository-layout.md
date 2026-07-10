# Repository Layout

```text
apps/
  mobile/   Flutter client using flutter_rust_bridge
  relay/    Axum network node binary
  cli/      Development CLI
crates/
  hognet-types/
  hognet-crypto/
  hognet-protocol/
  hognet-identity/
  hognet-relay-discovery/
  hognet-storage/
  hognet-core/
  hognet-sdk/
docs/
  rfcs/         Technical notes and RFCs
docs-site/
  Public MkDocs documentation site
scripts/
```

## Public Documentation

The public website is intentionally separated from internal planning files. Keep public-facing
operator and user documentation under `docs-site/docs`.

## Generated Files

Some Flutter/Rust bridge and localization files are committed. Regenerate them through the scripts
documented in the repository README.
