import 'package:wakelock_plus/wakelock_plus.dart';

abstract interface class CallWakeLockService {
  Future<void> setEnabled(bool enabled);

  Future<void> dispose();
}

class WakelockPlusCallWakeLockService implements CallWakeLockService {
  const WakelockPlusCallWakeLockService();

  @override
  Future<void> setEnabled(bool enabled) async {
    if (enabled) {
      await WakelockPlus.enable();
    } else {
      await WakelockPlus.disable();
    }
  }

  @override
  Future<void> dispose() {
    return setEnabled(false);
  }
}

class MemoryCallWakeLockService implements CallWakeLockService {
  MemoryCallWakeLockService({this.throwOnSetEnabled = false});

  final bool throwOnSetEnabled;
  final List<bool> requests = [];
  var disposed = false;

  @override
  Future<void> setEnabled(bool enabled) async {
    requests.add(enabled);
    if (throwOnSetEnabled) {
      throw StateError('wake lock failed');
    }
  }

  @override
  Future<void> dispose() async {
    disposed = true;
    await setEnabled(false);
  }
}
