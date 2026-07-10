import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/widgets/linkified_text.dart';

void main() {
  testWidgets('opens http links from message text', (tester) async {
    final opened = <Uri>[];

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: LinkifiedText(
            text: 'Read https://example.com/path?q=1.',
            onOpenLink: (uri) async => opened.add(uri),
          ),
        ),
      ),
    );

    await tester.tapOnText(
      find.textRange.ofSubstring('https://example.com/path?q=1'),
    );

    expect(opened.map((uri) => uri.toString()), [
      'https://example.com/path?q=1',
    ]);
  });

  testWidgets('opens www links as https links', (tester) async {
    final opened = <Uri>[];

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: LinkifiedText(
            text: 'Open www.example.org now',
            onOpenLink: (uri) async => opened.add(uri),
          ),
        ),
      ),
    );

    await tester.tapOnText(find.textRange.ofSubstring('www.example.org'));

    expect(opened.map((uri) => uri.toString()), ['https://www.example.org']);
  });
}
