import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/app_settings.dart';

void main() {
  test('initial settings use first supported system locale', () {
    final snapshot = initialAppSettingsSnapshotForSystemLocales(const [
      Locale('it'),
      Locale('ru', 'RU'),
      Locale('en', 'US'),
    ]);

    expect(snapshot.languageCode, 'ru');
  });

  test('initial settings support first-wave system locales', () {
    const supportedLocales = {
      'es': Locale('es', 'MX'),
      'pt': Locale('pt', 'BR'),
      'id': Locale('id', 'ID'),
      'fr': Locale('fr', 'FR'),
      'de': Locale('de', 'DE'),
      'tr': Locale('tr', 'TR'),
      'uk': Locale('uk', 'UA'),
      'zh': Locale('zh', 'CN'),
    };

    for (final entry in supportedLocales.entries) {
      final snapshot = initialAppSettingsSnapshotForSystemLocales([
        entry.value,
      ]);

      expect(snapshot.languageCode, entry.key);
    }
  });

  test(
    'initial settings fall back to English for unsupported system locale',
    () {
      final snapshot = initialAppSettingsSnapshotForSystemLocales(const [
        Locale('it'),
        Locale('ja'),
      ]);

      expect(snapshot.languageCode, 'en');
    },
  );

  test('stored supported language code is preserved by JSON parsing', () {
    for (final languageCode in supportedLanguageCodes) {
      final snapshot = AppSettingsSnapshot.fromJson({
        'languageCode': languageCode,
      });

      expect(snapshot.languageCode, languageCode);
    }
  });

  test('defaults composer record mode to voice', () {
    expect(
      const AppSettingsSnapshot().composerRecordMode,
      ComposerRecordMode.voice,
    );
    expect(
      AppSettingsSnapshot.fromJson(const {}).composerRecordMode,
      ComposerRecordMode.voice,
    );
  });

  test('persists video composer record mode', () async {
    final snapshot = AppSettingsSnapshot.fromJson(const {
      'composerRecordMode': 'video',
    });

    expect(snapshot.composerRecordMode, ComposerRecordMode.video);
    expect(snapshot.toJson()['composerRecordMode'], 'video');

    final store = MemoryAppSettingsStore();
    final controller = AppSettingsController(store: store);
    await controller.load();
    await controller.setComposerRecordMode(ComposerRecordMode.video);

    final restored = AppSettingsController(store: store);
    await restored.load();

    expect(restored.composerRecordMode, ComposerRecordMode.video);
  });
}
