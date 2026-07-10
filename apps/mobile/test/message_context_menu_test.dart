import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/widgets/message_context_menu.dart';

void main() {
  testWidgets('copies message text from context menu', (tester) async {
    final clipboard = _ClipboardSpy()..install();

    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(
          body: Center(
            child: MessageContextMenu(
              messageText: 'copy me',
              copyLabel: 'Copy',
              copiedLabel: 'Copied',
              child: Text('copy me'),
            ),
          ),
        ),
      ),
    );

    await tester.longPress(find.text('copy me'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Copy'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));

    expect(clipboard.text, 'copy me');
    expect(find.text('Copied'), findsOneWidget);
  });

  testWidgets('reaction row uses color emoji font fallback', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Center(
            child: MessageContextMenu(
              messageText: 'react',
              copyLabel: 'Copy',
              copiedLabel: 'Copied',
              reactions: [
                MessageContextMenuReaction(
                  key: const Key('heart-reaction'),
                  reactionKey: 'heart',
                  emoji: '❤️',
                  selected: false,
                  onSelected: () async {},
                ),
              ],
              child: const Text('react'),
            ),
          ),
        ),
      ),
    );

    await tester.longPress(find.text('react'));
    await tester.pumpAndSettle();

    final emojiText = tester.widget<Text>(find.text('❤️'));
    expect(emojiText.style?.fontFamilyFallback, contains('Noto Color Emoji'));
  });
}

class _ClipboardSpy {
  String? text;

  void install() {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, (call) async {
          switch (call.method) {
            case 'Clipboard.setData':
              text =
                  (call.arguments as Map<dynamic, dynamic>)['text'] as String?;
              return null;
            case 'Clipboard.getData':
              return {'text': text};
          }

          return null;
        });
    addTearDown(() {
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(SystemChannels.platform, null);
    });
  }
}
