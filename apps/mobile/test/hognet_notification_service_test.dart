import 'package:flutter_local_notifications/flutter_local_notifications.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/notifications/hognet_notification_service.dart';

void main() {
  test('notification initialization includes Windows toast settings', () {
    final settings = hognetNotificationInitializationSettings();
    final windows = settings.windows;

    expect(windows, isNotNull);
    expect(windows!.appName, 'HOGNET');
    expect(windows.appUserModelId, 'org.hognet.client');
    expect(
      windows.guid,
      matches(
        RegExp(
          r'^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$',
        ),
      ),
    );
  });

  test('message notification details include Windows toast details', () {
    const notification = HognetMessageNotification(
      contactUserId: 'user:alice',
      title: 'Alice',
      body: 'Hello from Windows',
      messageId: 'message:1',
    );

    final details = hognetMessageNotificationDetails(notification, const [
      'Hello from Windows',
    ]);

    expect(details.windows, isA<WindowsNotificationDetails>());
    expect(details.windows!.duration, WindowsNotificationDuration.short);
  });
}
