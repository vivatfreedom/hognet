# Build From Source

## Rust Checks

From the repository root:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Flutter Checks

```bash
cd apps/mobile
flutter pub get
flutter analyze
NO_PROXY=localhost,127.0.0.1 flutter test
```

`NO_PROXY` may be needed when a local HTTP proxy is configured because Flutter tooling communicates
with `flutter_tester` and the VM service over local WebSockets.

## Desktop Linux Bundle

```bash
scripts/build_mobile_desktop_linux.sh
```

## Public Docs

```bash
cd docs-site
python -m pip install -r requirements.txt
mkdocs serve
mkdocs build --strict
```
