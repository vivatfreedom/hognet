// ignore: depend_on_referenced_packages
import 'package:fake_async/fake_async.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/chat/online_presence_controller.dart';

void main() {
  test('sends a 30 second online lease for the active chat', () {
    fakeAsync((async) {
      final sent = <_SentPresence>[];
      final controller = OnlinePresenceController(
        nowMillis: () => 1000 + async.elapsed.inMilliseconds,
        sendPresence:
            ({
              required contactUserId,
              required lastSeenAtMillis,
              required onlineUntilMillis,
              required nowMillis,
            }) async {
              sent.add(
                _SentPresence(
                  contactUserId: contactUserId,
                  lastSeenAtMillis: lastSeenAtMillis,
                  onlineUntilMillis: onlineUntilMillis,
                  nowMillis: nowMillis,
                ),
              );
            },
      );

      controller.setActiveContact('user:bob');
      async.flushMicrotasks();

      expect(sent, hasLength(1));
      expect(sent.single.contactUserId, 'user:bob');
      expect(sent.single.lastSeenAtMillis, 1000);
      expect(sent.single.onlineUntilMillis, 31_000);
      expect(sent.single.nowMillis, 1000);

      async.elapse(const Duration(seconds: 14));
      async.flushMicrotasks();

      expect(sent, hasLength(1));

      async.elapse(const Duration(seconds: 1));
      async.flushMicrotasks();

      expect(sent, hasLength(2));
      expect(sent.last.lastSeenAtMillis, 16_000);
      expect(sent.last.onlineUntilMillis, 46_000);
      expect(sent.last.nowMillis, 16_000);

      controller.dispose();
    });
  });

  test('stops renewing while the app is not foregrounded', () {
    fakeAsync((async) {
      final sent = <_SentPresence>[];
      final controller = OnlinePresenceController(
        nowMillis: () => async.elapsed.inMilliseconds,
        sendPresence:
            ({
              required contactUserId,
              required lastSeenAtMillis,
              required onlineUntilMillis,
              required nowMillis,
            }) async {
              sent.add(
                _SentPresence(
                  contactUserId: contactUserId,
                  lastSeenAtMillis: lastSeenAtMillis,
                  onlineUntilMillis: onlineUntilMillis,
                  nowMillis: nowMillis,
                ),
              );
            },
      );

      controller.setActiveContact('user:bob');
      async.flushMicrotasks();
      controller.setForeground(false);

      async.elapse(const Duration(minutes: 2));
      async.flushMicrotasks();

      expect(sent, hasLength(1));

      controller.setForeground(true);
      async.flushMicrotasks();

      expect(sent, hasLength(2));
      expect(sent.last.lastSeenAtMillis, 120_000);
      expect(sent.last.onlineUntilMillis, 150_000);

      controller.dispose();
    });
  });
}

class _SentPresence {
  const _SentPresence({
    required this.contactUserId,
    required this.lastSeenAtMillis,
    required this.onlineUntilMillis,
    required this.nowMillis,
  });

  final String contactUserId;
  final int lastSeenAtMillis;
  final int onlineUntilMillis;
  final int nowMillis;
}
