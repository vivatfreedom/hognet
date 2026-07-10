import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/i18n/strings.g.dart';
import 'package:hognet_mobile/src/widgets/contact_presence_label.dart';

void main() {
  Widget buildSubject(Widget child) {
    return TranslationProvider(
      child: MaterialApp(
        home: Scaffold(body: Center(child: child)),
      ),
    );
  }

  testWidgets('shows Online when lease is valid', (tester) async {
    await tester.pumpWidget(
      buildSubject(
        const ContactPresenceLabel(
          lastSeenAtMillis: 1000,
          onlineUntilMillis: 3000,
          nowMillis: 2000,
        ),
      ),
    );

    expect(find.text('Online'), findsOneWidget);
  });

  testWidgets('shows last seen text after lease expiry', (tester) async {
    await tester.pumpWidget(
      buildSubject(
        const ContactPresenceLabel(
          lastSeenAtMillis: 1000,
          onlineUntilMillis: 2000,
          nowMillis: 3000,
        ),
      ),
    );

    expect(find.textContaining('Last seen at'), findsOneWidget);
  });

  testWidgets('renders empty for no presence data', (tester) async {
    await tester.pumpWidget(
      buildSubject(
        const ContactPresenceLabel(
          lastSeenAtMillis: null,
          onlineUntilMillis: null,
          nowMillis: 3000,
        ),
      ),
    );

    expect(find.byType(SizedBox), findsWidgets);
    expect(find.byType(Text), findsNothing);
  });
}
