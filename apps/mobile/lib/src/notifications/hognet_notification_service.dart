import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:flutter_local_notifications/flutter_local_notifications.dart';

typedef NotificationTapHandler = void Function(HognetNotificationTarget target);

class HognetNotificationTarget {
  const HognetNotificationTarget({required this.contactUserId, this.messageId});

  final String contactUserId;
  final String? messageId;

  String toPayload() {
    return jsonEncode({
      'contactUserId': contactUserId,
      if (messageId != null) 'messageId': messageId,
    });
  }

  static HognetNotificationTarget? fromPayload(String? payload) {
    if (payload == null || payload.isEmpty) {
      return null;
    }

    final value = jsonDecode(payload);

    if (value is! Map<String, Object?>) {
      return null;
    }

    final contactUserId = value['contactUserId'];

    if (contactUserId is! String || contactUserId.isEmpty) {
      return null;
    }

    final messageId = value['messageId'];

    return HognetNotificationTarget(
      contactUserId: contactUserId,
      messageId: messageId is String && messageId.isNotEmpty ? messageId : null,
    );
  }
}

class HognetMessageNotification {
  const HognetMessageNotification({
    required this.contactUserId,
    required this.title,
    required this.body,
    this.unreadCount = 1,
    this.threadSummary,
    this.messageId,
  });

  final String contactUserId;
  final String title;
  final String body;
  final int unreadCount;
  final String? threadSummary;
  final String? messageId;

  HognetNotificationTarget get target => HognetNotificationTarget(
    contactUserId: contactUserId,
    messageId: messageId,
  );
}

abstract class HognetNotificationService {
  Future<void> initialize({required NotificationTapHandler onTap});

  Future<void> requestPermissions();

  Future<void> showMessage(HognetMessageNotification notification);

  Future<void> clearMessages(String contactUserId);
}

class LocalHognetNotificationService implements HognetNotificationService {
  LocalHognetNotificationService({
    FlutterLocalNotificationsPlugin? plugin,
    TargetPlatform? platform,
  }) : _plugin = plugin ?? FlutterLocalNotificationsPlugin(),
       _platform = platform ?? defaultTargetPlatform;

  static const _channelId = 'hognet_messages';
  static const _channelName = 'HOGNET messages';
  static const _windowsAppName = 'HOGNET';
  static const _windowsAppUserModelId = 'org.hognet.client';
  static const _windowsNotificationGuid =
      'ce4f6627-0c30-4f20-8c16-c5a9895fdf7d';
  static const _maxThreadPreviewLines = 5;

  final FlutterLocalNotificationsPlugin _plugin;
  final TargetPlatform _platform;
  final _threadPreviewLines = <String, List<String>>{};
  final _notificationIdsByContact = <String, Set<int>>{};
  var _initialized = false;

  @override
  Future<void> initialize({required NotificationTapHandler onTap}) async {
    if (_initialized) {
      return;
    }

    final settings = hognetNotificationInitializationSettings();

    try {
      await _plugin.initialize(
        settings: settings,
        onDidReceiveNotificationResponse: (response) {
          final target = HognetNotificationTarget.fromPayload(response.payload);

          if (target != null) {
            onTap(target);
          }
        },
      );
      _initialized = true;
    } catch (_) {
      _initialized = true;
      return;
    }

    try {
      final launchDetails = await _plugin.getNotificationAppLaunchDetails();
      final launchResponse = launchDetails?.notificationResponse;

      if (launchDetails?.didNotificationLaunchApp == true &&
          launchResponse != null) {
        final target = HognetNotificationTarget.fromPayload(
          launchResponse.payload,
        );

        if (target != null) {
          onTap(target);
        }
      }
    } catch (_) {
      return;
    }
  }

  @override
  Future<void> requestPermissions() async {
    try {
      await _plugin
          .resolvePlatformSpecificImplementation<
            AndroidFlutterLocalNotificationsPlugin
          >()
          ?.requestNotificationsPermission();
      await _plugin
          .resolvePlatformSpecificImplementation<
            IOSFlutterLocalNotificationsPlugin
          >()
          ?.requestPermissions(alert: true, badge: true, sound: true);
      await _plugin
          .resolvePlatformSpecificImplementation<
            MacOSFlutterLocalNotificationsPlugin
          >()
          ?.requestPermissions(alert: true, badge: true, sound: true);
    } catch (_) {
      return;
    }
  }

  @override
  Future<void> showMessage(HognetMessageNotification notification) async {
    final previewLines = _updatedPreviewLines(notification);
    final notificationId = notificationIdForMessage(notification, _platform);
    _notificationIdsByContact
        .putIfAbsent(notification.contactUserId, () => <int>{})
        .add(notificationId);

    try {
      await _plugin.show(
        id: notificationId,
        title: notification.title,
        body: notification.body,
        notificationDetails: hognetMessageNotificationDetails(
          notification,
          previewLines,
        ),
        payload: notification.target.toPayload(),
      );
    } catch (_) {
      return;
    }
  }

  @override
  Future<void> clearMessages(String contactUserId) async {
    _threadPreviewLines.remove(contactUserId);
    final notificationIds = {
      _notificationId(contactUserId),
      ...?_notificationIdsByContact.remove(contactUserId),
    };

    for (final notificationId in notificationIds) {
      try {
        await _plugin.cancel(id: notificationId);
      } catch (_) {
        continue;
      }
    }
  }

  List<String> _updatedPreviewLines(HognetMessageNotification notification) {
    final previewLines = _threadPreviewLines.putIfAbsent(
      notification.contactUserId,
      () => <String>[],
    );

    if (notification.unreadCount <= 1) {
      previewLines.clear();
    }

    if (previewLines.isEmpty || previewLines.last != notification.body) {
      previewLines.add(notification.body);
    }

    while (previewLines.length > _maxThreadPreviewLines) {
      previewLines.removeAt(0);
    }

    return List.unmodifiable(previewLines);
  }

  int _notificationId(String contactUserId) =>
      _stableNotificationId([contactUserId]);
}

InitializationSettings hognetNotificationInitializationSettings() {
  return InitializationSettings(
    android: AndroidInitializationSettings('launch_logo'),
    iOS: DarwinInitializationSettings(
      requestAlertPermission: false,
      requestBadgePermission: false,
      requestSoundPermission: false,
    ),
    macOS: DarwinInitializationSettings(
      requestAlertPermission: false,
      requestBadgePermission: false,
      requestSoundPermission: false,
    ),
    linux: LinuxInitializationSettings(defaultActionName: 'Open chat'),
    windows: WindowsInitializationSettings(
      appName: LocalHognetNotificationService._windowsAppName,
      appUserModelId: LocalHognetNotificationService._windowsAppUserModelId,
      guid: LocalHognetNotificationService._windowsNotificationGuid,
    ),
  );
}

NotificationDetails hognetMessageNotificationDetails(
  HognetMessageNotification notification,
  List<String> previewLines,
) {
  return NotificationDetails(
    android: _androidNotificationDetails(notification, previewLines),
    iOS: _darwinNotificationDetails(notification),
    macOS: _darwinNotificationDetails(notification),
    linux: _linuxNotificationDetails(),
    windows: _windowsNotificationDetails(),
  );
}

AndroidNotificationDetails _androidNotificationDetails(
  HognetMessageNotification notification,
  List<String> previewLines,
) {
  return AndroidNotificationDetails(
    LocalHognetNotificationService._channelId,
    LocalHognetNotificationService._channelName,
    channelDescription: 'Incoming HOGNET chat messages',
    category: AndroidNotificationCategory.message,
    importance: Importance.high,
    priority: Priority.high,
    groupKey: 'hognet.message.${notification.contactUserId}',
    number: notification.unreadCount,
    styleInformation: _androidStyle(notification, previewLines),
  );
}

DarwinNotificationDetails _darwinNotificationDetails(
  HognetMessageNotification notification,
) {
  return DarwinNotificationDetails(
    presentAlert: true,
    presentBadge: true,
    presentSound: true,
    threadIdentifier: notification.contactUserId,
  );
}

LinuxNotificationDetails _linuxNotificationDetails() {
  return LinuxNotificationDetails(
    category: LinuxNotificationCategory.imReceived,
  );
}

WindowsNotificationDetails _windowsNotificationDetails() {
  return const WindowsNotificationDetails(
    duration: WindowsNotificationDuration.short,
  );
}

StyleInformation? _androidStyle(
  HognetMessageNotification notification,
  List<String> previewLines,
) {
  if (notification.unreadCount <= 1 && previewLines.length <= 1) {
    return null;
  }

  return InboxStyleInformation(
    previewLines,
    contentTitle: notification.title,
    summaryText: notification.threadSummary,
  );
}

int notificationIdForMessage(
  HognetMessageNotification notification,
  TargetPlatform platform,
) {
  if (platform == TargetPlatform.android) {
    return _stableNotificationId([notification.contactUserId]);
  }

  return _stableNotificationId([
    notification.contactUserId,
    notification.messageId,
    notification.body,
  ]);
}

int _stableNotificationId(Iterable<String?> parts) {
  var hash = 0x811c9dc5;

  for (final part in parts) {
    for (final codeUnit in (part ?? '').codeUnits) {
      hash ^= codeUnit;
      hash = (hash * 0x01000193) & 0x7fffffff;
    }
    hash ^= 0x1f;
    hash = (hash * 0x01000193) & 0x7fffffff;
  }

  return hash == 0 ? 1 : hash;
}

class SilentHognetNotificationService implements HognetNotificationService {
  const SilentHognetNotificationService();

  @override
  Future<void> initialize({required NotificationTapHandler onTap}) async {}

  @override
  Future<void> requestPermissions() async {}

  @override
  Future<void> showMessage(HognetMessageNotification notification) async {}

  @override
  Future<void> clearMessages(String contactUserId) async {}
}
