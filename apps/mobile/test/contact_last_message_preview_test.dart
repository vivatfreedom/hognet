import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/i18n/strings.g.dart';
import 'package:hognet_mobile/src/i18n/strings_ru.g.dart';
import 'package:hognet_mobile/src/widgets/contact_last_message_preview.dart';

void main() {
  tearDown(() {
    LocaleSettings.setLocaleSync(AppLocale.en);
  });

  Future<void> pumpSubject(
    WidgetTester tester,
    ContactSummary contact, {
    AppLocale locale = AppLocale.en,
  }) async {
    LocaleSettings.setLocaleSync(locale);
    await tester.pumpWidget(
      TranslationProvider(
        child: MaterialApp(
          theme: ThemeData(
            colorScheme: ColorScheme.fromSeed(seedColor: Colors.teal),
          ),
          home: Scaffold(
            body: DefaultTextStyle(
              style: const TextStyle(color: Colors.white),
              child: ContactLastMessagePreview(
                key: const Key('contact-last-message-preview'),
                contact: contact,
              ),
            ),
          ),
        ),
      ),
    );
  }

  testWidgets('prefixes outgoing previews with an accented localized you', (
    tester,
  ) async {
    await pumpSubject(
      tester,
      const ContactSummary(
        userId: 'user:contact',
        displayName: 'Contact',
        publicKey: [1],
        encryptionPublicKey: [2],
        lastMessageText: 'File: report.pdf',
        lastMessageIsOutgoing: true,
      ),
    );

    final richText = tester.widget<RichText>(find.byType(RichText).last);
    final span = richText.text as TextSpan;

    expect(span.toPlainText(), 'You: File: report.pdf');
    final prefix = _findSpanWithText(span, 'You: ');
    expect(prefix, isNotNull);
    expect(
      prefix!.style?.color,
      Theme.of(tester.element(find.byType(Scaffold))).colorScheme.primary,
    );
  });

  testWidgets('does not prefix outgoing call preview tokens with you', (
    tester,
  ) async {
    await pumpSubject(
      tester,
      const ContactSummary(
        userId: 'user:contact',
        displayName: 'Contact',
        publicKey: [1],
        encryptionPublicKey: [2],
        lastMessageText:
            'HOGNET_CALL_PREVIEW|direction=outgoing|status=ended|reason=completed|duration_ms=65000',
        lastMessageIsOutgoing: true,
      ),
    );

    expect(find.text('Voice call - 01:05'), findsOneWidget);
    expect(find.textContaining('You:'), findsNothing);
  });

  test('localizes outgoing voice preview', () {
    final l10n = TranslationsRu();

    expect(
      localizedContactLastMessagePreview(l10n, 'Voice message (0:06)'),
      'Голосовое сообщение (0:06)',
    );
  });

  test('localizes incoming offered voice preview', () {
    final l10n = TranslationsRu();

    expect(
      localizedContactLastMessagePreview(
        l10n,
        'Nikita offered voice message (0:02)',
      ),
      'Nikita отправил(а) голосовое сообщение (0:02)',
    );
  });

  test('localizes outgoing video preview', () {
    final l10n = TranslationsRu();

    expect(
      localizedContactLastMessagePreview(l10n, 'Video message (0:05)'),
      'Видеосообщение (0:05)',
    );
  });

  test('localizes incoming offered video preview', () {
    final l10n = TranslationsRu();

    expect(
      localizedContactLastMessagePreview(
        l10n,
        'Nikita offered video message (0:05)',
      ),
      'Nikita отправил(а) видеосообщение (0:05)',
    );
  });

  test('localizes completed call preview token', () {
    final l10n = TranslationsRu();

    expect(
      localizedContactLastMessagePreview(
        l10n,
        'HOGNET_CALL_PREVIEW|direction=outgoing|status=ended|reason=completed|duration_ms=65000',
      ),
      'Голосовой вызов - 01:05',
    );
  });

  test('localizes missed call preview token', () {
    final l10n = TranslationsRu();

    expect(
      localizedContactLastMessagePreview(
        l10n,
        'HOGNET_CALL_PREVIEW|direction=incoming|status=ended|reason=timeout|duration_ms=',
      ),
      'Пропущенный голосовой вызов',
    );
  });
}

TextSpan? _findSpanWithText(TextSpan span, String text) {
  if (span.text == text) {
    return span;
  }
  final children = span.children;
  if (children == null) {
    return null;
  }
  for (final child in children) {
    if (child is TextSpan) {
      final match = _findSpanWithText(child, text);
      if (match != null) {
        return match;
      }
    }
  }
  return null;
}
