import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/i18n/strings.g.dart';
import 'package:hognet_mobile/src/screens/language_settings_screen.dart';

void main() {
  setUp(() {
    LocaleSettings.setLocaleSync(AppLocale.en);
  });

  testWidgets('language settings shows all supported languages', (
    tester,
  ) async {
    final controller = AppSettingsController(store: MemoryAppSettingsStore());
    await controller.load();

    await tester.pumpWidget(
      TranslationProvider(
        child: AppSettingsScope(
          controller: controller,
          child: const MaterialApp(home: LanguageSettingsScreen()),
        ),
      ),
    );

    expect(find.byKey(const Key('language-settings-screen')), findsOneWidget);
    expect(supportedLanguageCodes, [
      'en',
      'ru',
      'es',
      'pt',
      'id',
      'fr',
      'de',
      'tr',
      'uk',
      'zh',
    ]);
    const expectedLabels = {
      'en': 'English',
      'ru': 'Русский',
      'es': 'Español',
      'pt': 'Português',
      'id': 'Bahasa Indonesia',
      'fr': 'Français',
      'de': 'Deutsch',
      'tr': 'Türkçe',
      'uk': 'Українська',
      'zh': '简体中文',
    };

    for (final entry in expectedLabels.entries) {
      final tile = find.byKey(Key('language-${entry.key}'));
      await tester.scrollUntilVisible(tile, 120);
      expect(tile, findsOneWidget);
      expect(
        find.descendant(of: tile, matching: find.text(entry.value)),
        findsOneWidget,
      );
    }
  });

  testWidgets('language settings can select a first-wave language', (
    tester,
  ) async {
    final store = MemoryAppSettingsStore();
    final controller = AppSettingsController(store: store);
    await controller.load();

    await tester.pumpWidget(
      TranslationProvider(
        child: AppSettingsScope(
          controller: controller,
          child: const MaterialApp(home: LanguageSettingsScreen()),
        ),
      ),
    );

    await tester.scrollUntilVisible(find.byKey(const Key('language-tr')), 120);
    await tester.tap(find.byKey(const Key('language-tr')));
    await tester.pump();

    expect(controller.languageCode, 'tr');
    expect(await store.load(), const AppSettingsSnapshot(languageCode: 'tr'));
  });
}
