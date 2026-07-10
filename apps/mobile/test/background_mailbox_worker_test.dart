import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/background/background_mailbox_worker.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/notifications/hognet_notification_service.dart';
import 'package:hognet_mobile/src/notifications/message_notification_dedupe_store.dart';

void main() {
  test('worker syncs and shows deduped notification', () async {
    final rust = FakeBackgroundRustMailboxApi(
      contacts: const [
        ContactSummary(
          userId: 'user:alice',
          displayName: 'Alice',
          publicKey: [],
          encryptionPublicKey: [],
          unreadCount: 1,
          lastMessageId: 'm1',
          lastMessageText: 'hello',
        ),
      ],
      summary: const MailboxSyncSummary(
        receivedMessages: 1,
        joinAcks: 0,
        acknowledgedMessages: 0,
      ),
    );
    final notifications = RecordingBackgroundNotificationSink();
    final dedupe = MemoryMessageNotificationDedupeStore();
    final worker = BackgroundMailboxWorker(
      rust: rust,
      notifications: notifications,
      dedupeStore: dedupe,
    );

    final result = await worker.syncAndNotify(
      databasePath: '/tmp/hognet.sqlite3',
      passphrase: 'secret',
      nowMillis: 10,
    );
    await worker.syncAndNotify(
      databasePath: '/tmp/hognet.sqlite3',
      passphrase: 'secret',
      nowMillis: 20,
    );

    expect(result.receivedMessages, 1);
    expect(rust.unlockCount, 1);
    expect(rust.syncCount, 2);
    expect(notifications.messages, hasLength(1));
    expect(notifications.messages.single.contactUserId, 'user:alice');
    expect(notifications.messages.single.messageId, 'm1');
  });
}

class RecordingBackgroundNotificationSink
    implements BackgroundNotificationSink {
  final messages = <HognetMessageNotification>[];

  @override
  Future<void> showMessage(HognetMessageNotification notification) async {
    messages.add(notification);
  }
}

class FakeBackgroundRustMailboxApi implements BackgroundRustMailboxApi {
  FakeBackgroundRustMailboxApi({required this.contacts, required this.summary});

  final List<ContactSummary> contacts;
  final MailboxSyncSummary summary;
  int initializeCount = 0;
  int unlockCount = 0;
  int syncCount = 0;

  @override
  Future<void> initialize() async {
    initializeCount += 1;
  }

  @override
  Future<void> unlockIdentity({
    required String databasePath,
    required String passphrase,
  }) async {
    unlockCount += 1;
  }

  @override
  Future<MailboxSyncSummary> syncMailbox({
    required String databasePath,
    required int nowMillis,
  }) async {
    syncCount += 1;
    return summary;
  }

  @override
  Future<List<ContactSummary>> listContacts({
    required String databasePath,
  }) async {
    return contacts;
  }
}
