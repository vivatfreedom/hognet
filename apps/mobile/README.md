# HOGNET Mobile

Flutter client for HOGNET, backed by the Rust SDK through `flutter_rust_bridge`.

The current app targets Android, iOS, and Linux desktop. It includes:

- create, unlock, import, export, and reset a passphrase-protected local identity vault;
- bootstrap by adding a relay endpoint or accepting a compact v2 invite/contact code;
- invite/contact sharing as compact v2 text, QR, and platform share-sheet content;
- one-to-one relay-backed end-to-end encrypted chat;
- local chat history with pagination, sidebar search, chat-scoped search, highlighted result jumps,
  and retryable failed sends;
- file offers with upload/download progress, cancel/retry, automatic download candidates, save, and
  open/reveal actions;
- settings for identity, relays, language, storage/data, background connection, security, and logout;
- Android/iOS quick unlock using platform secure storage plus local authentication;
- passphrase fallback everywhere, including Linux desktop where quick unlock is unavailable.

Generated invite/contact prefixes are `hognet-invite-v2:` and `hognet-contact-v2:`. Legacy v1 codes
can still be imported for compatibility.

Flutter owns UI, platform paths, file pickers, share/open integrations, notifications, quick unlock
prompts, and desktop/mobile shell behavior. Rust owns identity, crypto, SQLite storage, relay
clients, message sync, and file-transfer state.

Rust integration is configured through `flutter_rust_bridge` with the bridge crate in
`apps/mobile/rust`. Generated Dart/Rust glue is committed under `lib/src/rust` and
`rust/src/frb_generated.rs`.

## Development

Install Flutter dependencies:

```bash
flutter pub get
```

Run checks:

```bash
flutter analyze
NO_PROXY=localhost,127.0.0.1 flutter test
```

`NO_PROXY` may be needed when a local HTTP proxy is configured because Flutter tooling communicates
with `flutter_tester` and the VM service over local WebSockets.

Regenerate Flutter/Rust bridge bindings:

```bash
../../scripts/frb_codegen.sh
```

Regenerate translations after editing `lib/src/i18n/*.i18n.json`:

```bash
dart run build_runner build
perl -pi -e 's/[ \t]+$//' lib/src/i18n/strings*.g.dart
```

Build the Linux desktop bundle:

```bash
../../scripts/build_mobile_desktop_linux.sh
```

Install or update the Linux desktop app for the current user:

```bash
../../scripts/install_mobile_desktop_linux.sh
```

The installer creates a user-local app at `~/.local/opt/hognet` and registers a desktop launcher.
Re-run it to update the installed app. Pass `--no-build` to install the existing release bundle, or
`--uninstall` to remove the user install.

Run the Linux desktop app in development:

```bash
NO_PROXY=localhost,127.0.0.1 flutter run -d linux
```

Linux desktop bundles include the Rust bridge library at `build/linux/x64/<mode>/bundle/lib/`.
Linux builds may need the system `libsecret` development package because the app depends on
`flutter_secure_storage` for Android/iOS quick unlock support.

Build the Windows desktop bundle from PowerShell:

```powershell
..\..\scripts\build_mobile_desktop_windows.ps1
```

The Windows CMake build compiles the Rust bridge DLL and bundles `hognet_mobile_bridge.dll` into
`build/windows/x64/runner/Release/`. Voice playback uses `media_kit_libs_windows_audio`, so the
same release directory also contains `libmpv-2.dll`.

## GitHub release signing

GitHub release APKs use a dedicated Android release keystore. Generate it once and keep it outside
the repository:

```bash
keytool -genkeypair -v \
  -keystore hognet-release.jks \
  -alias hognet \
  -keyalg RSA \
  -keysize 2048 \
  -validity 10000
```

For GitHub Actions, store these repository secrets:

- `ANDROID_KEYSTORE_BASE64`: `base64 -w0 hognet-release.jks`
- `ANDROID_KEYSTORE_PASSWORD`
- `ANDROID_KEY_ALIAS`: `hognet`
- `ANDROID_KEY_PASSWORD`

Local release builds expect `apps/mobile/android/key.properties`:

```properties
storePassword=your-keystore-password
keyPassword=your-key-password
keyAlias=hognet
storeFile=hognet-release.jks
```

Place `hognet-release.jks` next to `key.properties` under `apps/mobile/android/`.
