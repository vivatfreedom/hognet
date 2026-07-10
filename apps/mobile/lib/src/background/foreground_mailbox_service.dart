import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter_foreground_task/flutter_foreground_task.dart';

import '../security/background_unlock_service.dart';
import 'background_mailbox_worker.dart';

typedef ForegroundMailboxSyncHandler = Future<void> Function();

const _databasePathKey = 'hognet.mailbox.database_path';
const foregroundMailboxLastSyncAtKey = 'hognet.mailbox.last_sync_at';
const foregroundMailboxLastSyncStatusKey = 'hognet.mailbox.last_sync_status';

abstract class ForegroundMailboxService {
  bool get isSupported;

  void setSyncRequestHandler(ForegroundMailboxSyncHandler? handler);

  Future<void> initialize();

  Future<void> configure({required String databasePath});

  Future<void> start();

  Future<void> stop();

  void dispose();
}

class FlutterForegroundMailboxService implements ForegroundMailboxService {
  FlutterForegroundMailboxService({ForegroundMailboxConfigStore? configStore})
    : _configStore = configStore ?? const FlutterForegroundMailboxConfigStore();

  static const _syncRequestMessage = 'hognet.mailbox.sync';
  static const _serviceId = 1701;
  static const _syncInterval = Duration(seconds: 30);
  static const _notificationTitle = 'HOGNET';
  static const _notificationText = 'Waiting for new messages';

  final ForegroundMailboxConfigStore _configStore;
  ForegroundMailboxSyncHandler? _syncRequestHandler;
  bool _initialized = false;
  bool _callbackRegistered = false;

  @override
  bool get isSupported => !kIsWeb && Platform.isAndroid;

  @override
  void setSyncRequestHandler(ForegroundMailboxSyncHandler? handler) {
    _syncRequestHandler = handler;
  }

  @override
  Future<void> initialize() async {
    if (!isSupported || _initialized) {
      return;
    }

    FlutterForegroundTask.init(
      androidNotificationOptions: AndroidNotificationOptions(
        channelId: 'hognet_background_connection',
        channelName: 'HOGNET background connection',
        channelDescription:
            'Keeps HOGNET connected while the app is in the background.',
        onlyAlertOnce: true,
      ),
      iosNotificationOptions: const IOSNotificationOptions(
        showNotification: false,
        playSound: false,
      ),
      foregroundTaskOptions: ForegroundTaskOptions(
        eventAction: ForegroundTaskEventAction.repeat(
          _syncInterval.inMilliseconds,
        ),
        autoRunOnBoot: false,
        autoRunOnMyPackageReplaced: false,
        allowWakeLock: true,
        allowWifiLock: true,
        allowAutoRestart: true,
      ),
    );

    FlutterForegroundTask.addTaskDataCallback(_handleTaskData);
    _callbackRegistered = true;
    _initialized = true;
  }

  @override
  Future<void> configure({required String databasePath}) async {
    if (!isSupported) {
      return;
    }

    await _configStore.saveDatabasePath(databasePath);
  }

  @override
  Future<void> start() async {
    if (!isSupported) {
      return;
    }

    await initialize();

    final permission =
        await FlutterForegroundTask.checkNotificationPermission();
    if (permission != NotificationPermission.granted) {
      final requested =
          await FlutterForegroundTask.requestNotificationPermission();
      if (requested != NotificationPermission.granted) {
        throw const ForegroundMailboxServiceException(
          'Notification permission is required for background connection.',
        );
      }
    }

    if (await FlutterForegroundTask.isRunningService) {
      return;
    }

    final result = await FlutterForegroundTask.startService(
      serviceId: _serviceId,
      serviceTypes: const [
        ForegroundServiceTypes.dataSync,
        ForegroundServiceTypes.remoteMessaging,
      ],
      notificationTitle: _notificationTitle,
      notificationText: _notificationText,
      callback: hognetForegroundMailboxStartCallback,
    );

    if (result is ServiceRequestFailure) {
      throw ForegroundMailboxServiceException(result.error.toString());
    }
  }

  @override
  Future<void> stop() async {
    if (!isSupported) {
      return;
    }

    await initialize();

    if (!await FlutterForegroundTask.isRunningService) {
      return;
    }

    final result = await FlutterForegroundTask.stopService();
    if (result is ServiceRequestFailure) {
      throw ForegroundMailboxServiceException(result.error.toString());
    }
  }

  @override
  void dispose() {
    if (_callbackRegistered) {
      FlutterForegroundTask.removeTaskDataCallback(_handleTaskData);
      _callbackRegistered = false;
    }

    _syncRequestHandler = null;
  }

  void _handleTaskData(Object data) {
    if (data != _syncRequestMessage) {
      return;
    }

    final handler = _syncRequestHandler;
    if (handler != null) {
      unawaited(handler());
    }
  }

  static void sendSyncRequestToMain() {
    FlutterForegroundTask.sendDataToMain(_syncRequestMessage);
  }
}

abstract interface class ForegroundMailboxConfigStore {
  Future<void> saveDatabasePath(String databasePath);

  Future<String?> readDatabasePath();
}

abstract interface class ForegroundMailboxStatusStore {
  Future<void> saveLastSync({required int atMillis, required String status});
}

class FlutterForegroundMailboxConfigStore
    implements ForegroundMailboxConfigStore {
  const FlutterForegroundMailboxConfigStore();

  @override
  Future<void> saveDatabasePath(String databasePath) async {
    await FlutterForegroundTask.saveData(
      key: _databasePathKey,
      value: databasePath,
    );
  }

  @override
  Future<String?> readDatabasePath() {
    return FlutterForegroundTask.getData<String>(key: _databasePathKey);
  }
}

class FlutterForegroundMailboxStatusStore
    implements ForegroundMailboxStatusStore {
  const FlutterForegroundMailboxStatusStore();

  @override
  Future<void> saveLastSync({
    required int atMillis,
    required String status,
  }) async {
    await FlutterForegroundTask.saveData(
      key: foregroundMailboxLastSyncAtKey,
      value: atMillis,
    );
    await FlutterForegroundTask.saveData(
      key: foregroundMailboxLastSyncStatusKey,
      value: status,
    );
  }
}

class MemoryForegroundMailboxConfigStore
    implements ForegroundMailboxConfigStore {
  String? databasePath;

  @override
  Future<void> saveDatabasePath(String databasePath) async {
    this.databasePath = databasePath;
  }

  @override
  Future<String?> readDatabasePath() async => databasePath;
}

class MemoryForegroundMailboxStatusStore
    implements ForegroundMailboxStatusStore {
  int? lastSyncAtMillis;
  String? lastStatus;

  @override
  Future<void> saveLastSync({
    required int atMillis,
    required String status,
  }) async {
    lastSyncAtMillis = atMillis;
    lastStatus = status;
  }
}

class ForegroundMailboxServiceException implements Exception {
  const ForegroundMailboxServiceException(this.message);

  final String message;

  @override
  String toString() => message;
}

@pragma('vm:entry-point')
void hognetForegroundMailboxStartCallback() {
  FlutterForegroundTask.setTaskHandler(HognetForegroundMailboxTaskHandler());
}

class HognetForegroundMailboxTaskHandler extends TaskHandler {
  HognetForegroundMailboxTaskHandler({
    BackgroundMailboxWorker? worker,
    BackgroundUnlockService? backgroundUnlockService,
    ForegroundMailboxConfigStore? configStore,
    ForegroundMailboxStatusStore? statusStore,
    int Function()? nowMillis,
  }) : _worker = worker ?? BackgroundMailboxWorker(),
       _backgroundUnlockService =
           backgroundUnlockService ?? PlatformBackgroundUnlockService(),
       _configStore =
           configStore ?? const FlutterForegroundMailboxConfigStore(),
       _statusStore =
           statusStore ?? const FlutterForegroundMailboxStatusStore(),
       _nowMillis = nowMillis ?? (() => DateTime.now().millisecondsSinceEpoch);

  final BackgroundMailboxWorker _worker;
  final BackgroundUnlockService _backgroundUnlockService;
  final ForegroundMailboxConfigStore _configStore;
  final ForegroundMailboxStatusStore _statusStore;
  final int Function() _nowMillis;
  Future<void>? _syncInFlight;

  @override
  Future<void> onStart(DateTime timestamp, TaskStarter starter) async {
    await _requestMailboxSync();
  }

  @override
  void onRepeatEvent(DateTime timestamp) {
    unawaited(_requestMailboxSync());
  }

  @override
  Future<void> onDestroy(DateTime timestamp, bool isTimeout) async {}

  Future<void> _requestMailboxSync() {
    final inFlight = _syncInFlight;
    if (inFlight != null) {
      return inFlight;
    }

    final future = _runMailboxSync();
    _syncInFlight = future.whenComplete(() => _syncInFlight = null);
    return _syncInFlight!;
  }

  Future<void> _runMailboxSync() async {
    await _updateServiceNotification();

    final databasePath = await _configStore.readDatabasePath();
    final passphrase = await _backgroundUnlockService.readPassphrase();
    if (databasePath == null ||
        databasePath.isEmpty ||
        passphrase == null ||
        passphrase.isEmpty) {
      FlutterForegroundMailboxService.sendSyncRequestToMain();
      return;
    }

    final nowMillis = _nowMillis();
    try {
      await _worker.syncAndNotify(
        databasePath: databasePath,
        passphrase: passphrase,
        nowMillis: nowMillis,
      );
      await _saveSyncStatus(atMillis: nowMillis, status: 'ok');
    } catch (_) {
      await _saveSyncStatus(atMillis: nowMillis, status: 'failed');
      // The foreground service must survive transient relay, storage, or unlock failures.
    } finally {
      FlutterForegroundMailboxService.sendSyncRequestToMain();
    }
  }

  Future<void> _updateServiceNotification() async {
    try {
      await FlutterForegroundTask.updateService(
        notificationTitle: FlutterForegroundMailboxService._notificationTitle,
        notificationText: FlutterForegroundMailboxService._notificationText,
      );
    } catch (_) {
      // Updating the foreground notification is best-effort.
    }
  }

  Future<void> _saveSyncStatus({
    required int atMillis,
    required String status,
  }) async {
    try {
      await _statusStore.saveLastSync(atMillis: atMillis, status: status);
    } catch (_) {
      // Diagnostic status writes must not interrupt mailbox sync.
    }
  }
}

void initializeForegroundMailboxCommunication() {
  if (!kIsWeb && Platform.isAndroid) {
    FlutterForegroundTask.initCommunicationPort();
  }
}
