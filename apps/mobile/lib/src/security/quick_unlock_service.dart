import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:local_auth/local_auth.dart';

const quickUnlockPassphraseKey = 'hognet.quick_unlock.passphrase.v1';
const quickUnlockConfiguredKey = 'hognet.quick_unlock.configured.v1';

enum QuickUnlockSaveResult {
  saved,
  canceled,
  unavailable,
  invalidPassphrase,
  failed,
}

enum QuickUnlockReadOutcome { success, canceled, unavailable, missing, failed }

class QuickUnlockAvailability {
  const QuickUnlockAvailability.supported() : supported = true, reason = null;

  const QuickUnlockAvailability.unsupported(this.reason) : supported = false;

  final bool supported;
  final String? reason;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is QuickUnlockAvailability &&
          supported == other.supported &&
          reason == other.reason;

  @override
  int get hashCode => Object.hash(supported, reason);
}

class QuickUnlockPromptMessages {
  const QuickUnlockPromptMessages({
    required this.reason,
    required this.title,
    required this.subtitle,
    required this.cancel,
  });

  final String reason;
  final String title;
  final String subtitle;
  final String cancel;
}

class QuickUnlockReadResult {
  const QuickUnlockReadResult.success(this.passphrase)
    : outcome = QuickUnlockReadOutcome.success;

  const QuickUnlockReadResult.canceled()
    : outcome = QuickUnlockReadOutcome.canceled,
      passphrase = null;

  const QuickUnlockReadResult.unavailable()
    : outcome = QuickUnlockReadOutcome.unavailable,
      passphrase = null;

  const QuickUnlockReadResult.missing()
    : outcome = QuickUnlockReadOutcome.missing,
      passphrase = null;

  const QuickUnlockReadResult.failed()
    : outcome = QuickUnlockReadOutcome.failed,
      passphrase = null;

  final QuickUnlockReadOutcome outcome;
  final String? passphrase;
}

abstract interface class QuickUnlockService {
  Future<QuickUnlockAvailability> availability();

  Future<bool> hasPassphrase();

  Future<QuickUnlockSaveResult> savePassphrase(
    String passphrase,
    QuickUnlockPromptMessages messages,
  );

  Future<QuickUnlockReadResult> readPassphrase(
    QuickUnlockPromptMessages messages,
  );

  Future<void> deletePassphrase();
}

class DisabledQuickUnlockService implements QuickUnlockService {
  const DisabledQuickUnlockService();

  @override
  Future<QuickUnlockAvailability> availability() async =>
      const QuickUnlockAvailability.unsupported('Quick unlock disabled');

  @override
  Future<bool> hasPassphrase() async => false;

  @override
  Future<QuickUnlockSaveResult> savePassphrase(
    String passphrase,
    QuickUnlockPromptMessages messages,
  ) async => QuickUnlockSaveResult.unavailable;

  @override
  Future<QuickUnlockReadResult> readPassphrase(
    QuickUnlockPromptMessages messages,
  ) async => const QuickUnlockReadResult.unavailable();

  @override
  Future<void> deletePassphrase() async {}
}

class PlatformQuickUnlockService implements QuickUnlockService {
  PlatformQuickUnlockService({
    FlutterSecureStorage? storage,
    LocalAuthentication? localAuthentication,
    this.targetPlatform,
  }) : _storage = storage ?? const FlutterSecureStorage(),
       _localAuthentication = localAuthentication ?? LocalAuthentication();

  static const _storageNamespace = 'hognet_quick_unlock';

  final FlutterSecureStorage _storage;
  final LocalAuthentication _localAuthentication;
  final TargetPlatform? targetPlatform;

  TargetPlatform get _platform => targetPlatform ?? defaultTargetPlatform;

  bool get _isMobile =>
      _platform == TargetPlatform.android || _platform == TargetPlatform.iOS;

  @override
  Future<QuickUnlockAvailability> availability() async {
    if (!_isMobile) {
      return const QuickUnlockAvailability.unsupported('Unsupported platform');
    }

    try {
      final deviceSupported = await _localAuthentication.isDeviceSupported();
      if (!deviceSupported) {
        return const QuickUnlockAvailability.unsupported(
          'Device authentication unavailable',
        );
      }

      final canCheckBiometrics = await _localAuthentication.canCheckBiometrics;
      if (canCheckBiometrics) {
        await _localAuthentication.getAvailableBiometrics();
      }

      return const QuickUnlockAvailability.supported();
    } catch (_) {
      return const QuickUnlockAvailability.unsupported(
        'Device authentication unavailable',
      );
    }
  }

  @override
  Future<bool> hasPassphrase() async {
    try {
      return _storage.containsKey(key: quickUnlockConfiguredKey);
    } catch (_) {
      return false;
    }
  }

  @override
  Future<QuickUnlockSaveResult> savePassphrase(
    String passphrase,
    QuickUnlockPromptMessages messages,
  ) async {
    if (passphrase.isEmpty) {
      return QuickUnlockSaveResult.invalidPassphrase;
    }

    final quickUnlockAvailability = await availability();
    if (!quickUnlockAvailability.supported) {
      return QuickUnlockSaveResult.unavailable;
    }

    try {
      final authenticated = await _localAuthentication.authenticate(
        localizedReason: messages.reason,
        sensitiveTransaction: true,
        persistAcrossBackgrounding: true,
      );
      if (!authenticated) {
        return QuickUnlockSaveResult.canceled;
      }

      await _storage.write(
        key: quickUnlockPassphraseKey,
        value: passphrase,
        aOptions: _androidOptions(messages),
        iOptions: _iosOptions,
      );
      await _storage.write(key: quickUnlockConfiguredKey, value: 'true');

      return QuickUnlockSaveResult.saved;
    } catch (error) {
      if (_isCancellationError(error)) {
        return QuickUnlockSaveResult.canceled;
      }
      await _deleteSavedStateBestEffort();
      if (_isUnavailableError(error)) {
        return QuickUnlockSaveResult.unavailable;
      }
      return QuickUnlockSaveResult.failed;
    }
  }

  @override
  Future<QuickUnlockReadResult> readPassphrase(
    QuickUnlockPromptMessages messages,
  ) async {
    final quickUnlockAvailability = await availability();
    if (!quickUnlockAvailability.supported) {
      return const QuickUnlockReadResult.unavailable();
    }

    try {
      final passphrase = await _storage.read(
        key: quickUnlockPassphraseKey,
        aOptions: _androidOptions(messages),
        iOptions: _iosOptions,
      );

      if (passphrase == null || passphrase.isEmpty) {
        return const QuickUnlockReadResult.missing();
      }

      return QuickUnlockReadResult.success(passphrase);
    } catch (error) {
      if (_isCancellationError(error)) {
        return const QuickUnlockReadResult.canceled();
      }
      if (_isUnavailableError(error)) {
        return const QuickUnlockReadResult.unavailable();
      }
      return const QuickUnlockReadResult.failed();
    }
  }

  @override
  Future<void> deletePassphrase() async {
    await _storage.delete(
      key: quickUnlockPassphraseKey,
      aOptions: _androidMaintenanceOptions,
      iOptions: _iosOptions,
    );
    await _storage.delete(key: quickUnlockConfiguredKey);
  }

  Future<void> _deleteSavedStateBestEffort() async {
    try {
      await deletePassphrase();
    } catch (_) {
      try {
        await _storage.delete(key: quickUnlockPassphraseKey);
      } catch (_) {}
      try {
        await _storage.delete(key: quickUnlockConfiguredKey);
      } catch (_) {}
    }
  }

  AndroidOptions _androidOptions(QuickUnlockPromptMessages messages) =>
      AndroidOptions.biometric(
        enforceBiometrics: true,
        biometricType: AndroidBiometricType.biometricOrDeviceCredential,
        storageNamespace: _storageNamespace,
        biometricPromptTitle: messages.title,
        biometricPromptSubtitle: messages.subtitle,
        biometricPromptNegativeButton: messages.cancel,
      );

  AndroidOptions get _androidMaintenanceOptions =>
      const AndroidOptions.biometric(
        enforceBiometrics: true,
        biometricType: AndroidBiometricType.biometricOrDeviceCredential,
        storageNamespace: _storageNamespace,
      );

  IOSOptions get _iosOptions => const IOSOptions(
    accessibility: KeychainAccessibility.unlocked_this_device,
    accessControlFlags: [AccessControlFlag.userPresence],
    synchronizable: false,
  );
}

bool _isCancellationError(Object error) {
  if (error is LocalAuthException) {
    return switch (error.code) {
      LocalAuthExceptionCode.userCanceled ||
      LocalAuthExceptionCode.systemCanceled ||
      LocalAuthExceptionCode.timeout ||
      LocalAuthExceptionCode.userRequestedFallback => true,
      _ => false,
    };
  }

  if (error is PlatformException) {
    final code = error.code.toLowerCase();
    final message = error.message?.toLowerCase() ?? '';
    final details = error.details?.toString().toLowerCase() ?? '';
    return _hasCancellationSignal(code) ||
        _hasCancellationSignal(message) ||
        _hasCancellationSignal(details);
  }

  final message = error.toString().toLowerCase();
  return _hasCancellationSignal(message);
}

bool _hasCancellationSignal(String value) =>
    value.contains('cancel') ||
    value.contains('user_canceled') ||
    value.contains('usercancel') ||
    value.contains('user canceled') ||
    value.contains('user cancelled') ||
    value.contains('authenticationcanceled') ||
    value.contains('authentication canceled') ||
    value.contains('errcanceled') ||
    value.contains('err_canceled');

bool _isUnavailableError(Object error) {
  if (error is LocalAuthException) {
    return switch (error.code) {
      LocalAuthExceptionCode.noCredentialsSet ||
      LocalAuthExceptionCode.noBiometricsEnrolled ||
      LocalAuthExceptionCode.noBiometricHardware ||
      LocalAuthExceptionCode.biometricHardwareTemporarilyUnavailable ||
      LocalAuthExceptionCode.temporaryLockout ||
      LocalAuthExceptionCode.biometricLockout ||
      LocalAuthExceptionCode.uiUnavailable => true,
      _ => false,
    };
  }

  if (error is PlatformException) {
    final code = error.code.toLowerCase();
    final message = error.message?.toLowerCase() ?? '';
    final details = error.details?.toString().toLowerCase() ?? '';
    return _hasUnavailableSignal(code) ||
        _hasUnavailableSignal(message) ||
        _hasUnavailableSignal(details);
  }

  return _hasUnavailableSignal(error.toString().toLowerCase());
}

bool _hasUnavailableSignal(String value) =>
    value.contains('unavailable') ||
    value.contains('not_available') ||
    value.contains('not available') ||
    value.contains('unsupported') ||
    value.contains('not supported') ||
    value.contains('no credential') ||
    value.contains('no_credential') ||
    value.contains('no authentication') ||
    value.contains('no secure lock') ||
    value.contains('secure lock screen') ||
    value.contains('no biometric') ||
    value.contains('no_biometric') ||
    value.contains('biometric hardware') ||
    value.contains('biometric not enrolled') ||
    value.contains('no biometrics enrolled') ||
    value.contains('not enrolled') ||
    value.contains('enroll') ||
    value.contains('keystore') ||
    value.contains('key permanently invalidated') ||
    value.contains('key_permanently_invalidated') ||
    value.contains('invalidated') ||
    value.contains('key user not authenticated') ||
    value.contains('user not authenticated') ||
    value.contains('authentication required') ||
    value.contains('lockout') ||
    value.contains('locked out');
