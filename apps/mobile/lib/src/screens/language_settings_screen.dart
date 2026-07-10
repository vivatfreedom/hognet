import 'package:flutter/material.dart';

import '../app_settings.dart';
import '../i18n/strings.g.dart';
import '../widgets/escape_pop_scope.dart';

class LanguageSettingsScreen extends StatelessWidget {
  const LanguageSettingsScreen({super.key});

  @override
  Widget build(BuildContext context) {
    final settings = AppSettingsScope.of(context);
    final l10n = context.t;

    return EscapePopScope(
      child: Scaffold(
        key: const Key('language-settings-screen'),
        appBar: AppBar(title: Text(l10n.language)),
        body: SafeArea(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 620),
              child: ListView(
                padding: const EdgeInsets.all(20),
                children: [
                  for (final language in supportedLanguages) ...[
                    _LanguageTile(
                      key: Key('language-${language.code}'),
                      title: _languageTitle(l10n, language.code),
                      selected: settings.languageCode == language.code,
                      onTap: () => settings.setLanguageCode(language.code),
                    ),
                    if (language != supportedLanguages.last)
                      const SizedBox(height: 10),
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

String _languageTitle(Translations l10n, String languageCode) {
  return switch (languageCode) {
    'en' => l10n.english,
    'ru' => l10n.russian,
    'es' => l10n.spanish,
    'pt' => l10n.portuguese,
    'id' => l10n.indonesian,
    'fr' => l10n.french,
    'de' => l10n.german,
    'tr' => l10n.turkish,
    'uk' => l10n.ukrainian,
    'zh' => l10n.chineseSimplified,
    _ => languageCode,
  };
}

class _LanguageTile extends StatelessWidget {
  const _LanguageTile({
    super.key,
    required this.title,
    required this.selected,
    required this.onTap,
  });

  final String title;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;

    return Material(
      color: colorScheme.surface,
      shape: RoundedRectangleBorder(
        side: BorderSide(color: Theme.of(context).dividerColor),
        borderRadius: BorderRadius.circular(8),
      ),
      clipBehavior: Clip.antiAlias,
      child: ListTile(
        contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
        title: Text(
          title,
          style: Theme.of(
            context,
          ).textTheme.titleMedium?.copyWith(fontWeight: FontWeight.w700),
        ),
        trailing: selected
            ? Icon(Icons.check_circle_outline, color: colorScheme.primary)
            : null,
        onTap: onTap,
      ),
    );
  }
}
