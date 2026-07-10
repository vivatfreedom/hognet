import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/widgets/message_reply_preview.dart';

void main() {
  testWidgets('reply preview uses a contrast background', (tester) async {
    const reply = ChatReplySummary(
      messageId: 'message:quoted',
      authorUserId: 'user:friend',
      previewText: 'quoted text',
    );

    await tester.pumpWidget(
      MaterialApp(
        theme: ThemeData(
          colorScheme: ColorScheme.fromSeed(
            seedColor: const Color(0xFF78D7CE),
            brightness: Brightness.dark,
          ),
        ),
        home: const Scaffold(
          body: MessageReplyPreview(
            reply: reply,
            authorLabel: 'Friend',
            isSentByMe: true,
            compact: true,
          ),
        ),
      ),
    );

    final decoratedBox = tester.widget<DecoratedBox>(
      find
          .descendant(
            of: find.byType(MessageReplyPreview),
            matching: find.byType(DecoratedBox),
          )
          .first,
    );
    final decoration = decoratedBox.decoration as BoxDecoration;

    expect(decoration.color, isNotNull);
    expect(decoration.borderRadius, isNotNull);
  });
}
