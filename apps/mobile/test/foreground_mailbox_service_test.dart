import 'dart:async';

import 'package:flutter_foreground_task/flutter_foreground_task.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/background/background_mailbox_worker.dart';
import 'package:hognet_mobile/src/background/foreground_mailbox_service.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/security/background_unlock_service.dart';

void main() {
  test('task handler syncs through worker when configured', () async {
    final backgroundUnlock = MemoryBackgroundUnlockService()
      ..passphrase = 'secret';
    final worker = RecordingForegroundTaskWorker();
    final config = MemoryForegroundMailboxConfigStore()
      ..databasePath = '/tmp/hognet.sqlite3';
    final handler = HognetForegroundMailboxTaskHandler(
      worker: worker,
      backgroundUnlockService: backgroundUnlock,
      configStore: config,
      nowMillis: () => 123,
    );

    await handler.onStart(
      DateTime.fromMillisecondsSinceEpoch(123),
      TaskStarter.developer,
    );
    handler.onRepeatEvent(DateTime.fromMillisecondsSinceEpoch(456));
    await flushForegroundTaskHandler();
    await worker.drain();

    expect(worker.requests, hasLength(2));
    expect(worker.requests.first.databasePath, '/tmp/hognet.sqlite3');
    expect(worker.requests.first.passphrase, 'secret');
  });

  test('task handler skips overlapping sync ticks', () async {
    final backgroundUnlock = MemoryBackgroundUnlockService()
      ..passphrase = 'secret';
    final worker = BlockingForegroundTaskWorker();
    final config = MemoryForegroundMailboxConfigStore()
      ..databasePath = '/tmp/hognet.sqlite3';
    final handler = HognetForegroundMailboxTaskHandler(
      worker: worker,
      backgroundUnlockService: backgroundUnlock,
      configStore: config,
      nowMillis: () => 123,
    );

    handler.onRepeatEvent(DateTime.fromMillisecondsSinceEpoch(1));
    handler.onRepeatEvent(DateTime.fromMillisecondsSinceEpoch(2));
    await flushForegroundTaskHandler();

    expect(worker.startedCount, 1);
    worker.complete();
    await worker.drain();
  });

  test('task handler records successful sync status', () async {
    final backgroundUnlock = MemoryBackgroundUnlockService()
      ..passphrase = 'secret';
    final worker = RecordingForegroundTaskWorker();
    final config = MemoryForegroundMailboxConfigStore()
      ..databasePath = '/tmp/hognet.sqlite3';
    final statusStore = MemoryForegroundMailboxStatusStore();
    final handler = HognetForegroundMailboxTaskHandler(
      worker: worker,
      backgroundUnlockService: backgroundUnlock,
      configStore: config,
      statusStore: statusStore,
      nowMillis: () => 123,
    );

    await handler.onStart(
      DateTime.fromMillisecondsSinceEpoch(123),
      TaskStarter.developer,
    );

    expect(statusStore.lastStatus, 'ok');
    expect(statusStore.lastSyncAtMillis, 123);
  });
}

Future<void> flushForegroundTaskHandler() async {
  await Future<void>.delayed(Duration.zero);
  await Future<void>.delayed(Duration.zero);
  await Future<void>.delayed(Duration.zero);
}

class ForegroundTaskWorkerRequest {
  const ForegroundTaskWorkerRequest({
    required this.databasePath,
    required this.passphrase,
    required this.nowMillis,
  });

  final String databasePath;
  final String passphrase;
  final int nowMillis;
}

class RecordingForegroundTaskWorker extends BackgroundMailboxWorker {
  RecordingForegroundTaskWorker() : super(rust: NoopBackgroundRustMailboxApi());

  final requests = <ForegroundTaskWorkerRequest>[];

  @override
  Future<MailboxSyncSummary> syncAndNotify({
    required String databasePath,
    required String passphrase,
    required int nowMillis,
  }) async {
    requests.add(
      ForegroundTaskWorkerRequest(
        databasePath: databasePath,
        passphrase: passphrase,
        nowMillis: nowMillis,
      ),
    );
    return const MailboxSyncSummary(
      receivedMessages: 0,
      joinAcks: 0,
      acknowledgedMessages: 0,
    );
  }

  Future<void> drain() async {}
}

class BlockingForegroundTaskWorker extends BackgroundMailboxWorker {
  BlockingForegroundTaskWorker() : super(rust: NoopBackgroundRustMailboxApi());

  final _completer = Completer<void>();
  final _pending = <Future<void>>[];
  int startedCount = 0;

  @override
  Future<MailboxSyncSummary> syncAndNotify({
    required String databasePath,
    required String passphrase,
    required int nowMillis,
  }) async {
    startedCount += 1;
    final pending = _completer.future.then(
      (_) => const MailboxSyncSummary(
        receivedMessages: 0,
        joinAcks: 0,
        acknowledgedMessages: 0,
      ),
    );
    _pending.add(pending.then((_) {}));
    return pending;
  }

  void complete() {
    if (!_completer.isCompleted) {
      _completer.complete();
    }
  }

  Future<void> drain() => Future.wait(_pending);
}

class NoopBackgroundRustMailboxApi implements BackgroundRustMailboxApi {
  @override
  Future<void> initialize() async {}

  @override
  Future<void> unlockIdentity({
    required String databasePath,
    required String passphrase,
  }) async {}

  @override
  Future<MailboxSyncSummary> syncMailbox({
    required String databasePath,
    required int nowMillis,
  }) async {
    return const MailboxSyncSummary(
      receivedMessages: 0,
      joinAcks: 0,
      acknowledgedMessages: 0,
    );
  }

  @override
  Future<List<ContactSummary>> listContacts({
    required String databasePath,
  }) async {
    return const [];
  }
}
