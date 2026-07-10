import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/widgets/contact_avatar.dart';

void main() {
  Widget buildSubject(Widget child) {
    return MaterialApp(
      home: Scaffold(body: Center(child: child)),
    );
  }

  testWidgets('fallback icon renders without avatar bytes', (tester) async {
    await tester.pumpWidget(buildSubject(const ContactAvatar(label: 'Alice')));

    expect(find.byIcon(Icons.person_outline), findsOneWidget);
    expect(tester.getSize(find.byType(ContactAvatar)), const Size(40, 40));
  });

  testWidgets('online dot renders when online', (tester) async {
    await tester.pumpWidget(
      buildSubject(const ContactAvatar(label: 'Alice', isOnline: true)),
    );

    expect(find.byKey(const Key('contact-avatar-online-dot')), findsOneWidget);
  });

  testWidgets('avatar bytes render without fallback icon', (tester) async {
    await tester.pumpWidget(
      buildSubject(
        const ContactAvatar(
          label: 'Alice',
          avatarBytes: [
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
          ],
        ),
      ),
    );

    final avatar = tester.widget<CircleAvatar>(find.byType(CircleAvatar));

    expect(avatar.backgroundImage, isA<MemoryImage>());
    expect(find.byIcon(Icons.person_outline), findsNothing);
  });

  testWidgets('avatar image is reused when bytes are unchanged', (
    tester,
  ) async {
    final bytes = base64Decode(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAACklEQVR4nGMAAQAABQABDQotFAAAAABJRU5ErkJggg==',
    );

    await tester.pumpWidget(
      buildSubject(ContactAvatar(label: 'Alice', avatarBytes: bytes)),
    );
    final firstImage = tester
        .widget<CircleAvatar>(find.byType(CircleAvatar))
        .backgroundImage;

    await tester.pumpWidget(
      buildSubject(ContactAvatar(label: 'Alice B', avatarBytes: bytes)),
    );
    final secondImage = tester
        .widget<CircleAvatar>(find.byType(CircleAvatar))
        .backgroundImage;

    expect(identical(firstImage, secondImage), isTrue);
  });
}
