import 'dart:convert';
import 'dart:io';

import 'package:path_provider/path_provider.dart';

import '../hognet_api.dart';
import 'hognet_notification_service.dart';

const messageNotificationDedupeFileName = 'message_notification_dedupe.v1.json';

abstract interface class MessageNotificationDedupeStore {
  Future<bool> shouldNotify({
    required String contactUserId,
    required String? messageId,
  });

  Future<void> markNotified({
    required String contactUserId,
    required String? messageId,
  });
}

class FileMessageNotificationDedupeStore
    implements MessageNotificationDedupeStore {
  const FileMessageNotificationDedupeStore({this.baseDirectory});

  final Directory? baseDirectory;

  @override
  Future<bool> shouldNotify({
    required String contactUserId,
    required String? messageId,
  }) async {
    if (messageId == null || messageId.isEmpty) {
      return true;
    }

    final values = await _load();
    return values[contactUserId] != messageId;
  }

  @override
  Future<void> markNotified({
    required String contactUserId,
    required String? messageId,
  }) async {
    if (messageId == null || messageId.isEmpty) {
      return;
    }

    final values = await _load();
    values[contactUserId] = messageId;

    final file = await _file();
    await file.parent.create(recursive: true);
    await file.writeAsString(jsonEncode(values));
  }

  Future<Map<String, String>> _load() async {
    try {
      final file = await _file();
      if (!file.existsSync()) {
        return <String, String>{};
      }

      final decoded = jsonDecode(await file.readAsString());
      if (decoded is! Map) {
        return <String, String>{};
      }

      return {
        for (final entry in decoded.entries)
          if (entry.key is String && entry.value is String)
            entry.key as String: entry.value as String,
      };
    } catch (_) {
      return <String, String>{};
    }
  }

  Future<File> _file() async {
    final directory = baseDirectory ?? await getApplicationSupportDirectory();
    return File(
      '${directory.path}${Platform.pathSeparator}'
      '$messageNotificationDedupeFileName',
    );
  }
}

class MemoryMessageNotificationDedupeStore
    implements MessageNotificationDedupeStore {
  final values = <String, String>{};

  @override
  Future<bool> shouldNotify({
    required String contactUserId,
    required String? messageId,
  }) async {
    if (messageId == null || messageId.isEmpty) {
      return true;
    }

    return values[contactUserId] != messageId;
  }

  @override
  Future<void> markNotified({
    required String contactUserId,
    required String? messageId,
  }) async {
    if (messageId == null || messageId.isEmpty) {
      return;
    }

    values[contactUserId] = messageId;
  }
}

HognetMessageNotification? messageNotificationCandidate(
  ContactSummary contact, {
  String Function(ContactSummary contact)? contactLabel,
  String Function(int unreadCount)? threadSummary,
}) {
  final lastMessageText = contact.lastMessageText;
  if (contact.unreadCount <= 0 ||
      contact.lastMessageIsOutgoing ||
      lastMessageText == null ||
      lastMessageText.isEmpty) {
    return null;
  }

  final label =
      contactLabel?.call(contact) ??
      (contact.displayName.isEmpty ? contact.userId : contact.displayName);

  return HognetMessageNotification(
    contactUserId: contact.userId,
    messageId: contact.lastMessageId,
    title: label,
    body: lastMessageText,
    unreadCount: contact.unreadCount,
    threadSummary: contact.unreadCount <= 1
        ? null
        : threadSummary?.call(contact.unreadCount),
  );
}
