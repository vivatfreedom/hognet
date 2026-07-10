import 'dart:async';

// ignore: depend_on_referenced_packages
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/security/quick_unlock_service.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:local_auth/local_auth.dart';
// ignore: depend_on_referenced_packages
import 'package:local_auth_platform_interface/types/auth_messages.dart';

const quickUnlockPromptMessages = QuickUnlockPromptMessages(
  reason: 'Open HOGNET',
  title: 'Quick unlock',
  subtitle: 'Use this device',
  cancel: 'Cancel',
);

class FakeQuickUnlockService implements QuickUnlockService {
  FakeQuickUnlockService({
    required this.supported,
    this.saveResult = QuickUnlockSaveResult.saved,
    this.readResult,
    this.deleteShouldFail = false,
    this.availabilityShouldFail = false,
  });

  bool supported;
  final bool deleteShouldFail;
  bool availabilityShouldFail;
  QuickUnlockSaveResult saveResult;
  QuickUnlockReadResult? readResult;
  String? passphrase;
  int availabilityCount = 0;
  int saveCount = 0;
  int readCount = 0;
  int deleteCount = 0;

  @override
  Future<QuickUnlockAvailability> availability() async {
    availabilityCount += 1;
    if (availabilityShouldFail) {
      throw StateError('quick unlock availability failed');
    }

    return supported
        ? const QuickUnlockAvailability.supported()
        : const QuickUnlockAvailability.unsupported('Unsupported platform');
  }

  @override
  Future<bool> hasPassphrase() async => passphrase != null;

  @override
  Future<QuickUnlockSaveResult> savePassphrase(
    String passphrase,
    QuickUnlockPromptMessages messages,
  ) async {
    saveCount += 1;
    if (saveResult == QuickUnlockSaveResult.saved) {
      this.passphrase = passphrase;
    }
    return saveResult;
  }

  @override
  Future<QuickUnlockReadResult> readPassphrase(
    QuickUnlockPromptMessages messages,
  ) async {
    readCount += 1;
    return readResult ??
        (passphrase == null
            ? const QuickUnlockReadResult.missing()
            : QuickUnlockReadResult.success(passphrase!));
  }

  @override
  Future<void> deletePassphrase() async {
    deleteCount += 1;
    if (deleteShouldFail) {
      throw StateError('quick unlock delete failed');
    }
    passphrase = null;
  }
}

class FakeLocalAuthentication extends LocalAuthentication {
  FakeLocalAuthentication({
    this.isDeviceSupportedResult = true,
    this.canCheckBiometricsResult = true,
    this.availableBiometricsResult = const [BiometricType.fingerprint],
    this.authenticateResult = true,
    this.authenticateError,
  });

  final bool isDeviceSupportedResult;
  final bool canCheckBiometricsResult;
  final List<BiometricType> availableBiometricsResult;
  final bool authenticateResult;
  final Object? authenticateError;

  @override
  Future<bool> isDeviceSupported() async => isDeviceSupportedResult;

  @override
  Future<bool> get canCheckBiometrics async => canCheckBiometricsResult;

  @override
  Future<List<BiometricType>> getAvailableBiometrics() async =>
      availableBiometricsResult;

  @override
  Future<bool> authenticate({
    required String localizedReason,
    Iterable<AuthMessages> authMessages = const <AuthMessages>[],
    bool biometricOnly = false,
    bool sensitiveTransaction = true,
    bool persistAcrossBackgrounding = false,
  }) async {
    final authenticateError = this.authenticateError;
    if (authenticateError != null) {
      throw authenticateError;
    }

    return authenticateResult;
  }
}

class FakeSecureStorage extends FlutterSecureStorage {
  FakeSecureStorage({
    Map<String, String>? initialValues,
    this.writeError,
    this.readError,
    this.failConfiguredWrite = false,
  }) : values = {...?initialValues};

  final Map<String, String> values;
  final Object? writeError;
  final Object? readError;
  final bool failConfiguredWrite;
  final List<String> deletedKeys = [];

  @override
  Future<void> write({
    required String key,
    required String? value,
    AppleOptions? iOptions,
    AndroidOptions? aOptions,
    LinuxOptions? lOptions,
    WebOptions? webOptions,
    AppleOptions? mOptions,
    WindowsOptions? wOptions,
  }) async {
    final writeError = this.writeError;
    if (writeError != null && key == quickUnlockPassphraseKey) {
      throw writeError;
    }
    if (key == quickUnlockConfiguredKey && failConfiguredWrite) {
      throw PlatformException(code: 'write_failed');
    }
    if (value == null) {
      values.remove(key);
    } else {
      values[key] = value;
    }
  }

  @override
  Future<String?> read({
    required String key,
    AppleOptions? iOptions,
    AndroidOptions? aOptions,
    LinuxOptions? lOptions,
    WebOptions? webOptions,
    AppleOptions? mOptions,
    WindowsOptions? wOptions,
  }) async {
    final readError = this.readError;
    if (readError != null) {
      throw readError;
    }

    return values[key];
  }

  @override
  Future<bool> containsKey({
    required String key,
    AppleOptions? iOptions,
    AndroidOptions? aOptions,
    LinuxOptions? lOptions,
    WebOptions? webOptions,
    AppleOptions? mOptions,
    WindowsOptions? wOptions,
  }) async => values.containsKey(key);

  @override
  Future<void> delete({
    required String key,
    AppleOptions? iOptions,
    AndroidOptions? aOptions,
    LinuxOptions? lOptions,
    WebOptions? webOptions,
    AppleOptions? mOptions,
    WindowsOptions? wOptions,
  }) async {
    deletedKeys.add(key);
    values.remove(key);
  }
}
