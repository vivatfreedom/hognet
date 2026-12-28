import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/chat/mailbox_sync_coordinator.dart';
import 'package:hognet_mobile/src/hognet_api.dart';

void main() {
  test('starts with immediate sync and polls at fallback interval', () async {
    final controller = StreamController<MailboxStreamEvent>.broadcast();
    addTearDown(controller.close);
    var syncCount = 0;

    final coordinator = MailboxSyncCoordinator(
      openStream: (_) => controller.stream,
      cancelStream: (_) async {},
      onSync: () async {
        syncCount += 1;
      },
      fallbackPollInterval: const Duration(milliseconds: 40),
      connectedPollInterval: const Duration(milliseconds: 400),
    );
    addTearDown(coordinator.dispose);

    coordinator.start();
    await Future<void>.delayed(const Duration(milliseconds: 10));
    expect(syncCount, 1);
    expect(coordinator.isPushActive, isFalse);

    await Future<void>.delayed(const Duration(milliseconds: 110));
    expect(syncCount, greaterThanOrEqualTo(3));
  });

  test(
    'switches between connected and fallback intervals on status and error',
    () async {
      final controller = StreamController<MailboxStreamEvent>.broadcast();
      addTearDown(controller.close);
      var syncCount = 0;

      final coordinator = MailboxSyncCoordinator(
        openStream: (_) => controller.stream,
        cancelStream: (_) async {},
        onSync: () async {
          syncCount += 1;
        },
        fallbackPollInterval: const Duration(milliseconds: 40),
        connectedPollInterval: const Duration(milliseconds: 500),
        initialRestartBackoff: const Duration(milliseconds: 300),
      );
      addTearDown(coordinator.dispose);

      coordinator.start();
      await Future<void>.delayed(const Duration(milliseconds: 5));
      syncCount = 0;

      controller.add(
        const MailboxStreamEvent(
          kind: 'status',
          activeStreamCount: 1,
          totalEndpointCount: 1,
          allEndpointsStreaming: true,
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 120));
      expect(coordinator.isPushActive, isTrue);
      expect(syncCount, 0);

      controller.add(
        const MailboxStreamEvent(
          kind: 'status',
          activeStreamCount: 0,
          totalEndpointCount: 1,
          allEndpointsStreaming: false,
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 100));
      expect(coordinator.isPushActive, isFalse);
      expect(syncCount, greaterThanOrEqualTo(2));

      controller.add(
        const MailboxStreamEvent(
          kind: 'status',
          activeStreamCount: 1,
          totalEndpointCount: 1,
          allEndpointsStreaming: true,
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 10));
      expect(coordinator.isPushActive, isTrue);

      syncCount = 0;
      controller.addError(StateError('stream dropped'));
      await Future<void>.delayed(const Duration(milliseconds: 100));
      expect(coordinator.isPushActive, isFalse);
      expect(syncCount, greaterThanOrEqualTo(2));
    },
  );

  test(
    'message event triggers immediate sync and coalesces overlapping triggers',
    () async {
      final controller = StreamController<MailboxStreamEvent>.broadcast();
      addTearDown(controller.close);
      final gates = <Completer<void>>[];
      var syncCalls = 0;

      final coordinator = MailboxSyncCoordinator(
        openStream: (_) => controller.stream,
        cancelStream: (_) async {},
        onSync: () {
          syncCalls += 1;
          final gate = Completer<void>();
          gates.add(gate);
          return gate.future;
        },
        fallbackPollInterval: const Duration(seconds: 5),
        connectedPollInterval: const Duration(seconds: 60),
      );
      addTearDown(coordinator.dispose);

      coordinator.start();
      await Future<void>.delayed(Duration.zero);
      expect(syncCalls, 1);

      // Push two messages while the initial sync is still running.
      controller.add(
        const MailboxStreamEvent(
          kind: 'message',
          activeStreamCount: 1,
          totalEndpointCount: 1,
          allEndpointsStreaming: true,
          messageId: 'message:1',
        ),
      );
      controller.add(
        const MailboxStreamEvent(
          kind: 'message',
          activeStreamCount: 1,
          totalEndpointCount: 1,
          allEndpointsStreaming: true,
          messageId: 'message:2',
        ),
      );
      await Future<void>.delayed(Duration.zero);
      expect(syncCalls, 1);

      // Completing the first sync should immediately trigger exactly one follow-up.
      gates.first.complete();
      await Future<void>.delayed(const Duration(milliseconds: 10));
      expect(syncCalls, 2);

      gates[1].complete();
      await Future<void>.delayed(const Duration(milliseconds: 10));
      expect(syncCalls, 2);
    },
  );

  test('stop cancels active stream and stops periodic polling', () async {
    final controller = StreamController<MailboxStreamEvent>.broadcast();
    addTearDown(controller.close);
    final cancelledIds = <String>[];
    var syncCount = 0;

    final coordinator = MailboxSyncCoordinator(
      openStream: (_) => controller.stream,
      cancelStream: (id) async {
        cancelledIds.add(id);
      },
      onSync: () async {
        syncCount += 1;
      },
      fallbackPollInterval: const Duration(milliseconds: 30),
    );

    coordinator.start();
    await Future<void>.delayed(const Duration(milliseconds: 10));
    expect(syncCount, 1);

    coordinator.stop();
    await Future<void>.delayed(const Duration(milliseconds: 90));
    expect(cancelledIds, hasLength(1));
    expect(syncCount, 1);
  });
}
