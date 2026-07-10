class SupportedLanguage {
  const SupportedLanguage(this.code);

  final String code;
}

const supportedLanguages = [
  SupportedLanguage('en'),
  SupportedLanguage('ru'),
  SupportedLanguage('es'),
  SupportedLanguage('pt'),
  SupportedLanguage('id'),
  SupportedLanguage('fr'),
  SupportedLanguage('de'),
  SupportedLanguage('tr'),
  SupportedLanguage('uk'),
  SupportedLanguage('zh'),
];

final supportedLanguageCodes = List<String>.unmodifiable(
  supportedLanguages.map((language) => language.code),
);
