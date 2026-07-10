import 'package:flutter/foundation.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';

const backgroundUnlockPassphraseKey = 'hognet.background_unlock.passphrase.v1';

abstract interface class BackgroundUnlockService {
  bool get isSupported;

  Future<bool> hasPassphrase();

  Future<void> savePassphrase(String passphrase);

  Future<String?> readPassphrase();

  Future<void> deletePassphrase();
}

class DisabledBackgroundUnlockService implements BackgroundUnlockService {
  const DisabledBackgroundUnlockService();

  @override
  bool get isSupported => false;

  @override
  Future<bool> hasPassphrase() async => false;

  @override
  Future<void> savePassphrase(String passphrase) async {}

  @override
  Future<String?> readPassphrase() async => null;

  @override
  Future<void> deletePassphrase() async {}
}

class PlatformBackgroundUnlockService implements BackgroundUnlockService {
  PlatformBackgroundUnlockService({
    FlutterSecureStorage? storage,
    this.targetPlatform,
  }) : _storage = storage ?? const FlutterSecureStorage();

  static const _storageNamespace = 'hognet_background_unlock';

  final FlutterSecureStorage _storage;
  final TargetPlatform? targetPlatform;

  TargetPlatform get _platform => targetPlatform ?? defaultTargetPlatform;

  @override
  bool get isSupported => _platform == TargetPlatform.android;

  AndroidOptions get _androidOptions =>
      const AndroidOptions(storageNamespace: _storageNamespace);

  @override
  Future<bool> hasPassphrase() async {
    if (!isSupported) {
      return false;
    }

    try {
      return _storage.containsKey(
        key: backgroundUnlockPassphraseKey,
        aOptions: _androidOptions,
      );
    } catch (_) {
      return false;
    }
  }

  @override
  Future<void> savePassphrase(String passphrase) async {
    if (!isSupported || passphrase.isEmpty) {
      return;
    }

    await _storage.write(
      key: backgroundUnlockPassphraseKey,
      value: passphrase,
      aOptions: _androidOptions,
    );
  }

  @override
  Future<String?> readPassphrase() async {
    if (!isSupported) {
      return null;
    }

    return _storage.read(
      key: backgroundUnlockPassphraseKey,
      aOptions: _androidOptions,
    );
  }

  @override
  Future<void> deletePassphrase() async {
    if (!isSupported) {
      return;
    }

    await _storage.delete(
      key: backgroundUnlockPassphraseKey,
      aOptions: _androidOptions,
    );
  }
}

class MemoryBackgroundUnlockService implements BackgroundUnlockService {
  MemoryBackgroundUnlockService({this.supported = true});

  final bool supported;
  String? passphrase;
  int saveCount = 0;
  int deleteCount = 0;

  @override
  bool get isSupported => supported;

  @override
  Future<bool> hasPassphrase() async => supported && passphrase != null;

  @override
  Future<void> savePassphrase(String passphrase) async {
    if (!supported || passphrase.isEmpty) {
      return;
    }

    this.passphrase = passphrase;
    saveCount += 1;
  }

  @override
  Future<String?> readPassphrase() async => supported ? passphrase : null;

  @override
  Future<void> deletePassphrase() async {
    passphrase = null;
    deleteCount += 1;
  }
}
