import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/i18n/strings.g.dart';
import 'package:hognet_mobile/src/screens/identity_settings_screen.dart';

const _testAvatarPngBytes = [
  0x89,
  0x50,
  0x4E,
  0x47,
  0x0D,
  0x0A,
  0x1A,
  0x0A,
  0x00,
  0x00,
  0x00,
  0x0D,
  0x49,
  0x48,
  0x44,
  0x52,
  0x00,
  0x00,
  0x00,
  0x01,
  0x00,
  0x00,
  0x00,
  0x01,
  0x08,
  0x06,
  0x00,
  0x00,
  0x00,
  0x1F,
  0x15,
  0xC4,
  0x89,
  0x00,
  0x00,
  0x00,
  0x0A,
  0x49,
  0x44,
  0x41,
  0x54,
  0x78,
  0x9C,
  0x63,
  0x00,
  0x01,
  0x01,
  0x00,
  0x00,
  0x05,
  0x00,
  0x01,
  0x0D,
  0x0A,
  0x2D,
  0xB4,
  0x00,
  0x00,
  0x00,
  0x00,
  0x49,
  0x45,
  0x4E,
  0x44,
  0xAE,
  0x42,
  0x60,
  0x82,
];

void main() {
  Widget buildSubject({
    ClientIdentitySummary identity = const ClientIdentitySummary(
      userId: 'user:alice',
      displayName: 'Alice',
      publicKey: [1, 2, 3],
      deviceCount: 1,
    ),
    required Future<ClientIdentitySummary> Function() onSetAvatar,
    required Future<ClientIdentitySummary> Function() onRemoveAvatar,
  }) {
    return TranslationProvider(
      child: MaterialApp(
        home: IdentitySettingsScreen(
          identity: identity,
          onExportIdentity: (_) async {},
          onRenameIdentity: (displayName, _) async => ClientIdentitySummary(
            userId: 'user:alice',
            displayName: displayName,
            publicKey: const [1, 2, 3],
            deviceCount: 1,
          ),
          onSetAvatar: onSetAvatar,
          onRemoveAvatar: onRemoveAvatar,
        ),
      ),
    );
  }

  testWidgets('empty avatar circle opens avatar picker', (tester) async {
    var setCount = 0;

    await tester.pumpWidget(
      buildSubject(
        onSetAvatar: () async {
          setCount += 1;
          return const ClientIdentitySummary(
            userId: 'user:alice',
            displayName: 'Alice',
            publicKey: [1, 2, 3],
            deviceCount: 1,
            avatarBytes: _testAvatarPngBytes,
          );
        },
        onRemoveAvatar: () async {
          throw UnimplementedError();
        },
      ),
    );

    expect(find.byKey(const Key('settings-set-avatar')), findsNothing);
    expect(find.byKey(const Key('settings-remove-avatar')), findsNothing);

    await tester.tap(find.byKey(const Key('settings-avatar-action')));
    await tester.pump();

    expect(setCount, 1);
  });

  testWidgets('set avatar circle opens update and clear menu', (tester) async {
    var setCount = 0;
    var removeCount = 0;

    await tester.pumpWidget(
      buildSubject(
        identity: const ClientIdentitySummary(
          userId: 'user:alice',
          displayName: 'Alice',
          publicKey: [1, 2, 3],
          deviceCount: 1,
          avatarBytes: _testAvatarPngBytes,
        ),
        onSetAvatar: () async {
          setCount += 1;
          return const ClientIdentitySummary(
            userId: 'user:alice',
            displayName: 'Alice',
            publicKey: [1, 2, 3],
            deviceCount: 1,
            avatarBytes: _testAvatarPngBytes,
          );
        },
        onRemoveAvatar: () async {
          removeCount += 1;
          return const ClientIdentitySummary(
            userId: 'user:alice',
            displayName: 'Alice',
            publicKey: [1, 2, 3],
            deviceCount: 1,
          );
        },
      ),
    );

    await tester.tap(find.byKey(const Key('settings-avatar-action')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('settings-update-avatar')), findsOneWidget);
    expect(find.byKey(const Key('settings-clear-avatar')), findsOneWidget);

    await tester.tap(find.byKey(const Key('settings-update-avatar')));
    await tester.pump();

    expect(setCount, 1);
    expect(removeCount, 0);

    await tester.tap(find.byKey(const Key('settings-avatar-action')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-clear-avatar')));
    await tester.pump();

    expect(removeCount, 1);
  });
}
