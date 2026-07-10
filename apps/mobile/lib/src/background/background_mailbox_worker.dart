import 'dart:ui';

import '../hognet_api.dart';
import '../notifications/hognet_notification_service.dart';
import '../notifications/message_notification_dedupe_store.dart';
import '../rust/api.dart' as rust_api;
import '../rust/frb_generated.dart';

abstract interface class BackgroundRustMailboxApi {
  Future<void> initialize();

  Future<void> unlockIdentity({
    required String databasePath,
    required String passphrase,
  });

  Future<MailboxSyncSummary> syncMailbox({
    required String databasePath,
    required int nowMillis,
  });

  Future<List<ContactSummary>> listContacts({required String databasePath});
}

class FrbBackgroundRustMailboxApi implements BackgroundRustMailboxApi {
  var _initialized = false;

  @override
  Future<void> initialize() async {
    if (_initialized) {
      return;
    }

    DartPluginRegistrant.ensureInitialized();
    await RustLib.init();
    _initialized = true;
  }

  @override
  Future<void> unlockIdentity({
    required String databasePath,
    required String passphrase,
  }) async {
    await rust_api.unlockIdentity(
      databasePath: databasePath,
      passphrase: passphrase,
    );
  }

  @override
  Future<MailboxSyncSummary> syncMailbox({
    required String databasePath,
    required int nowMillis,
  }) async {
    final summary = await rust_api.syncMailbox(
      databasePath: databasePath,
      nowMillis: nowMillis,
    );

    return MailboxSyncSummary(
      receivedMessages: summary.receivedMessages.toInt(),
      joinAcks: summary.joinAcks.toInt(),
      acknowledgedMessages: summary.acknowledgedMessages.toInt(),
    );
  }

  @override
  Future<List<ContactSummary>> listContacts({
    required String databasePath,
  }) async {
    final contacts = await rust_api.listContacts(databasePath: databasePath);

    return contacts.map(contactSummaryFromRust).toList(growable: false);
  }
}

abstract interface class BackgroundNotificationSink {
  Future<void> showMessage(HognetMessageNotification notification);
}

class LocalBackgroundNotificationSink implements BackgroundNotificationSink {
  LocalBackgroundNotificationSink({HognetNotificationService? service})
    : _service = service ?? LocalHognetNotificationService();

  final HognetNotificationService _service;
  var _initialized = false;

  @override
  Future<void> showMessage(HognetMessageNotification notification) async {
    if (!_initialized) {
      await _service.initialize(onTap: (_) {});
      _initialized = true;
    }

    await _service.showMessage(notification);
  }
}

class BackgroundMailboxWorker {
  BackgroundMailboxWorker({
    BackgroundRustMailboxApi? rust,
    BackgroundNotificationSink? notifications,
    MessageNotificationDedupeStore? dedupeStore,
  }) : _rust = rust ?? FrbBackgroundRustMailboxApi(),
       _notifications = notifications ?? LocalBackgroundNotificationSink(),
       _dedupeStore = dedupeStore ?? const FileMessageNotificationDedupeStore();

  final BackgroundRustMailboxApi _rust;
  final BackgroundNotificationSink _notifications;
  final MessageNotificationDedupeStore _dedupeStore;
  var _unlocked = false;

  Future<MailboxSyncSummary> syncAndNotify({
    required String databasePath,
    required String passphrase,
    required int nowMillis,
  }) async {
    await _rust.initialize();
    if (!_unlocked) {
      await _rust.unlockIdentity(
        databasePath: databasePath,
        passphrase: passphrase,
      );
      _unlocked = true;
    }

    final summary = await _rust.syncMailbox(
      databasePath: databasePath,
      nowMillis: nowMillis,
    );
    if (summary.receivedMessages <= 0) {
      return summary;
    }

    final contacts = await _rust.listContacts(databasePath: databasePath);
    for (final contact in contacts) {
      final notification = messageNotificationCandidate(
        contact,
        threadSummary: (count) => '$count new messages',
      );
      if (notification == null ||
          !await _dedupeStore.shouldNotify(
            contactUserId: notification.contactUserId,
            messageId: notification.messageId,
          )) {
        continue;
      }

      await _notifications.showMessage(notification);
      await _dedupeStore.markNotified(
        contactUserId: notification.contactUserId,
        messageId: notification.messageId,
      );
    }

    return summary;
  }
}
