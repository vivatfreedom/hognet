// ignore: depend_on_referenced_packages
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/widgets/chat_picker_sheet.dart';
// ignore: depend_on_referenced_packages

void main() {
  testWidgets('chat picker sorts by latest message and filters by search', (
    tester,
  ) async {
    final contacts = [
      const ContactSummary(
        userId: 'user:cold',
        displayName: 'Cold',
        publicKey: [1],
        encryptionPublicKey: [2],
      ),
      const ContactSummary(
        userId: 'user:alice',
        displayName: 'Alice',
        publicKey: [1],
        encryptionPublicKey: [2],
        lastMessageText: 'latest',
        lastMessageAtMillis: 300,
      ),
      const ContactSummary(
        userId: 'user:bob',
        displayName: 'Bob',
        publicKey: [1],
        encryptionPublicKey: [2],
        lastMessageText: 'older',
        lastMessageAtMillis: 100,
      ),
    ];
    ContactSummary? selectedContact;

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: ChatPickerSheet(
            title: 'Send to...',
            contacts: contacts,
            onCancel: () {},
            onSelected: (contact) => selectedContact = contact,
          ),
        ),
      ),
    );

    final rows = find.byType(ListTile);
    expect((tester.widget<ListTile>(rows.at(0)).title as Text).data, 'Alice');
    expect((tester.widget<ListTile>(rows.at(1)).title as Text).data, 'Bob');
    expect((tester.widget<ListTile>(rows.at(2)).title as Text).data, 'Cold');
    expect(
      find.byKey(const ValueKey('chat-picker-contact-row-user:alice')),
      findsOneWidget,
    );
    expect(
      find.byKey(const ValueKey('chat-picker-contact-row-user:bob')),
      findsOneWidget,
    );
    expect(
      find.byKey(const ValueKey('chat-picker-contact-row-user:cold')),
      findsOneWidget,
    );
    expect(find.text('Alice'), findsOneWidget);
    expect(find.text('Bob'), findsOneWidget);

    await tester.enterText(find.byKey(const Key('chat-picker-search')), 'bob');
    await tester.pump();

    expect(find.text('Bob'), findsOneWidget);
    expect(find.text('Alice'), findsNothing);
    expect(
      find.byKey(const ValueKey('chat-picker-contact-row-user:bob')),
      findsOneWidget,
    );
    expect(
      find.byKey(const ValueKey('chat-picker-contact-row-user:alice')),
      findsNothing,
    );

    await tester.tap(
      find.byKey(const ValueKey('chat-picker-contact-row-user:bob')),
    );

    expect(selectedContact?.userId, 'user:bob');
  });
}
