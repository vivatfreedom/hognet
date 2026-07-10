import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:path_provider/path_provider.dart';

import 'i18n/supported_languages.dart';

export 'i18n/supported_languages.dart'
    show SupportedLanguage, supportedLanguageCodes, supportedLanguages;

const defaultMaxAutomaticDownloadBytes = 10 * 1024 * 1024;
const defaultChatSidebarWidth = 300.0;
const defaultVoicePlaybackSpeed = 1.0;
const minChatSidebarWidth = 240.0;
const maxChatSidebarWidth = 720.0;
const _supportedVoicePlaybackSpeeds = [1.0, 1.5, 2.0];
const _unset = Object();

enum ComposerRecordMode { voice, video }

class AppSettingsSnapshot {
  const AppSettingsSnapshot({
    this.darkMode = false,
    this.languageCode = 'en',
    this.backgroundConnectionEnabled = true,
    this.minimizeToTrayOnClose = true,
    this.chatSidebarWidth = defaultChatSidebarWidth,
    this.automaticFileDownloads = true,
    this.maxAutomaticDownloadBytes = defaultMaxAutomaticDownloadBytes,
    this.downloadDirectory,
    this.quickUnlockEnabled = false,
    this.quickUnlockPromptDismissed = false,
    this.alsoDeleteForContactByDefault = false,
    this.voicePlaybackSpeed = defaultVoicePlaybackSpeed,
    this.composerRecordMode = ComposerRecordMode.voice,
  });

  const AppSettingsSnapshot.dark() : this(darkMode: true);

  final bool darkMode;
  final String languageCode;
  final bool backgroundConnectionEnabled;
  final bool minimizeToTrayOnClose;
  final double chatSidebarWidth;
  final bool automaticFileDownloads;
  final int maxAutomaticDownloadBytes;
  final String? downloadDirectory;
  final bool quickUnlockEnabled;
  final bool quickUnlockPromptDismissed;
  final bool alsoDeleteForContactByDefault;
  final double voicePlaybackSpeed;
  final ComposerRecordMode composerRecordMode;

  AppSettingsSnapshot copyWith({
    bool? darkMode,
    String? languageCode,
    bool? backgroundConnectionEnabled,
    bool? minimizeToTrayOnClose,
    double? chatSidebarWidth,
    bool? automaticFileDownloads,
    int? maxAutomaticDownloadBytes,
    Object? downloadDirectory = _unset,
    bool? quickUnlockEnabled,
    bool? quickUnlockPromptDismissed,
    bool? alsoDeleteForContactByDefault,
    double? voicePlaybackSpeed,
    ComposerRecordMode? composerRecordMode,
  }) {
    return AppSettingsSnapshot(
      darkMode: darkMode ?? this.darkMode,
      languageCode: languageCode ?? this.languageCode,
      backgroundConnectionEnabled:
          backgroundConnectionEnabled ?? this.backgroundConnectionEnabled,
      minimizeToTrayOnClose:
          minimizeToTrayOnClose ?? this.minimizeToTrayOnClose,
      chatSidebarWidth: chatSidebarWidth ?? this.chatSidebarWidth,
      automaticFileDownloads:
          automaticFileDownloads ?? this.automaticFileDownloads,
      maxAutomaticDownloadBytes:
          maxAutomaticDownloadBytes ?? this.maxAutomaticDownloadBytes,
      downloadDirectory: downloadDirectory == _unset
          ? this.downloadDirectory
          : downloadDirectory as String?,
      quickUnlockEnabled: quickUnlockEnabled ?? this.quickUnlockEnabled,
      quickUnlockPromptDismissed:
          quickUnlockPromptDismissed ?? this.quickUnlockPromptDismissed,
      alsoDeleteForContactByDefault:
          alsoDeleteForContactByDefault ?? this.alsoDeleteForContactByDefault,
      voicePlaybackSpeed: voicePlaybackSpeed ?? this.voicePlaybackSpeed,
      composerRecordMode: composerRecordMode ?? this.composerRecordMode,
    );
  }

  Map<String, Object?> toJson() => {
    'darkMode': darkMode,
    'languageCode': languageCode,
    'backgroundConnectionEnabled': backgroundConnectionEnabled,
    'minimizeToTrayOnClose': minimizeToTrayOnClose,
    'chatSidebarWidth': chatSidebarWidth,
    'automaticFileDownloads': automaticFileDownloads,
    'maxAutomaticDownloadBytes': maxAutomaticDownloadBytes,
    'downloadDirectory': downloadDirectory,
    'quickUnlockEnabled': quickUnlockEnabled,
    'quickUnlockPromptDismissed': quickUnlockPromptDismissed,
    'alsoDeleteForContactByDefault': alsoDeleteForContactByDefault,
    'voicePlaybackSpeed': voicePlaybackSpeed,
    'composerRecordMode': composerRecordMode.name,
  };

  static AppSettingsSnapshot fromJson(Map<String, Object?> json) {
    final languageCode = json['languageCode'] as String?;
    final chatSidebarWidth = json['chatSidebarWidth'];
    final maxAutomaticDownloadBytes = json['maxAutomaticDownloadBytes'];
    final downloadDirectory = json['downloadDirectory'];

    return AppSettingsSnapshot(
      darkMode: json['darkMode'] == true,
      languageCode: supportedLanguageCodes.contains(languageCode)
          ? languageCode!
          : 'en',
      backgroundConnectionEnabled: json['backgroundConnectionEnabled'] is bool
          ? json['backgroundConnectionEnabled'] == true
          : true,
      minimizeToTrayOnClose: json['minimizeToTrayOnClose'] is bool
          ? json['minimizeToTrayOnClose'] == true
          : true,
      chatSidebarWidth: _validChatSidebarWidth(chatSidebarWidth),
      automaticFileDownloads: json['automaticFileDownloads'] is bool
          ? json['automaticFileDownloads'] == true
          : true,
      maxAutomaticDownloadBytes:
          maxAutomaticDownloadBytes is int && maxAutomaticDownloadBytes >= 0
          ? maxAutomaticDownloadBytes
          : defaultMaxAutomaticDownloadBytes,
      downloadDirectory:
          downloadDirectory is String && downloadDirectory.trim().isNotEmpty
          ? downloadDirectory
          : null,
      quickUnlockEnabled: json['quickUnlockEnabled'] is bool
          ? json['quickUnlockEnabled'] == true
          : false,
      quickUnlockPromptDismissed: json['quickUnlockPromptDismissed'] is bool
          ? json['quickUnlockPromptDismissed'] == true
          : false,
      alsoDeleteForContactByDefault:
          json['alsoDeleteForContactByDefault'] is bool
          ? json['alsoDeleteForContactByDefault'] == true
          : false,
      voicePlaybackSpeed: _validVoicePlaybackSpeed(json['voicePlaybackSpeed']),
      composerRecordMode: _validComposerRecordMode(json['composerRecordMode']),
    );
  }

  @override
  bool operator ==(Object other) {
    return other is AppSettingsSnapshot &&
        other.darkMode == darkMode &&
        other.languageCode == languageCode &&
        other.backgroundConnectionEnabled == backgroundConnectionEnabled &&
        other.minimizeToTrayOnClose == minimizeToTrayOnClose &&
        other.chatSidebarWidth == chatSidebarWidth &&
        other.automaticFileDownloads == automaticFileDownloads &&
        other.maxAutomaticDownloadBytes == maxAutomaticDownloadBytes &&
        other.downloadDirectory == downloadDirectory &&
        other.quickUnlockEnabled == quickUnlockEnabled &&
        other.quickUnlockPromptDismissed == quickUnlockPromptDismissed &&
        other.alsoDeleteForContactByDefault == alsoDeleteForContactByDefault &&
        other.voicePlaybackSpeed == voicePlaybackSpeed &&
        other.composerRecordMode == composerRecordMode;
  }

  @override
  int get hashCode => Object.hashAll([
    darkMode,
    languageCode,
    backgroundConnectionEnabled,
    minimizeToTrayOnClose,
    chatSidebarWidth,
    automaticFileDownloads,
    maxAutomaticDownloadBytes,
    downloadDirectory,
    quickUnlockEnabled,
    quickUnlockPromptDismissed,
    alsoDeleteForContactByDefault,
    voicePlaybackSpeed,
    composerRecordMode,
  ]);
}

AppSettingsSnapshot initialAppSettingsSnapshotForSystemLocales(
  List<Locale> systemLocales,
) {
  return AppSettingsSnapshot(
    languageCode: initialLanguageCodeForSystemLocales(systemLocales),
  );
}

String initialLanguageCodeForSystemLocales(List<Locale> systemLocales) {
  for (final locale in systemLocales) {
    final languageCode = locale.languageCode.toLowerCase();
    if (supportedLanguageCodes.contains(languageCode)) {
      return languageCode;
    }
  }

  return 'en';
}

double _validChatSidebarWidth(Object? value) {
  if (value is! num) {
    return defaultChatSidebarWidth;
  }

  final width = value.toDouble();
  return width >= minChatSidebarWidth && width <= maxChatSidebarWidth
      ? width
      : defaultChatSidebarWidth;
}

double _validVoicePlaybackSpeed(Object? value) {
  if (value is! num) {
    return defaultVoicePlaybackSpeed;
  }

  final speed = value.toDouble();
  for (final supportedSpeed in _supportedVoicePlaybackSpeeds) {
    if ((supportedSpeed - speed).abs() < 0.01) {
      return supportedSpeed;
    }
  }
  return defaultVoicePlaybackSpeed;
}

ComposerRecordMode _validComposerRecordMode(Object? value) {
  return switch (value) {
    'video' => ComposerRecordMode.video,
    _ => ComposerRecordMode.voice,
  };
}

abstract class AppSettingsStore {
  Future<AppSettingsSnapshot> load();

  Future<void> save(AppSettingsSnapshot snapshot);
}

class MemoryAppSettingsStore implements AppSettingsStore {
  MemoryAppSettingsStore([this._snapshot = const AppSettingsSnapshot()]);

  AppSettingsSnapshot _snapshot;

  @override
  Future<AppSettingsSnapshot> load() async => _snapshot;

  @override
  Future<void> save(AppSettingsSnapshot snapshot) async {
    _snapshot = snapshot;
  }
}

class FileAppSettingsStore implements AppSettingsStore {
  const FileAppSettingsStore({this.systemLocalesProvider});

  final List<Locale> Function()? systemLocalesProvider;

  @override
  Future<AppSettingsSnapshot> load() async {
    try {
      final file = await _settingsFile();

      if (!file.existsSync()) {
        return _initialSnapshot();
      }

      final json = jsonDecode(await file.readAsString());
      if (json is Map) {
        return AppSettingsSnapshot.fromJson(Map<String, Object?>.from(json));
      }
    } catch (_) {
      return _initialSnapshot();
    }

    return _initialSnapshot();
  }

  @override
  Future<void> save(AppSettingsSnapshot snapshot) async {
    final file = await _settingsFile();
    await file.parent.create(recursive: true);
    await file.writeAsString(jsonEncode(snapshot.toJson()));
  }

  Future<File> _settingsFile() async {
    final directory = await getApplicationSupportDirectory();

    return File('${directory.path}${Platform.pathSeparator}settings.json');
  }

  AppSettingsSnapshot _initialSnapshot() {
    return initialAppSettingsSnapshotForSystemLocales(
      systemLocalesProvider?.call() ?? ui.PlatformDispatcher.instance.locales,
    );
  }
}

class AppSettingsController extends ChangeNotifier {
  AppSettingsController({
    required AppSettingsStore store,
    Future<void> Function(String languageCode)? onLanguageChanged,
  }) : this._(store, onLanguageChanged);

  AppSettingsController._(this._store, this._onLanguageChanged);

  final AppSettingsStore _store;
  final Future<void> Function(String languageCode)? _onLanguageChanged;
  AppSettingsSnapshot _snapshot = const AppSettingsSnapshot();

  bool get darkMode => _snapshot.darkMode;

  String get languageCode => _snapshot.languageCode;

  bool get backgroundConnectionEnabled => _snapshot.backgroundConnectionEnabled;

  bool get minimizeToTrayOnClose => _snapshot.minimizeToTrayOnClose;

  double get chatSidebarWidth => _snapshot.chatSidebarWidth;

  bool get automaticFileDownloads => _snapshot.automaticFileDownloads;

  int get maxAutomaticDownloadBytes => _snapshot.maxAutomaticDownloadBytes;

  String? get downloadDirectory => _snapshot.downloadDirectory;

  bool get quickUnlockEnabled => _snapshot.quickUnlockEnabled;

  bool get quickUnlockPromptDismissed => _snapshot.quickUnlockPromptDismissed;

  bool get alsoDeleteForContactByDefault =>
      _snapshot.alsoDeleteForContactByDefault;

  double get voicePlaybackSpeed => _snapshot.voicePlaybackSpeed;

  ComposerRecordMode get composerRecordMode => _snapshot.composerRecordMode;

  Locale get locale => Locale(languageCode);

  Future<void> load() async {
    _snapshot = await _store.load();
    await _onLanguageChanged?.call(_snapshot.languageCode);
    notifyListeners();
  }

  Future<void> setDarkMode(bool darkMode) async {
    await _update(_snapshot.copyWith(darkMode: darkMode));
  }

  Future<void> setLanguageCode(String languageCode) async {
    if (!supportedLanguageCodes.contains(languageCode)) {
      return;
    }

    await _update(_snapshot.copyWith(languageCode: languageCode));
  }

  Future<void> setBackgroundConnectionEnabled(bool enabled) async {
    await _update(_snapshot.copyWith(backgroundConnectionEnabled: enabled));
  }

  Future<void> setMinimizeToTrayOnClose(bool enabled) async {
    await _update(_snapshot.copyWith(minimizeToTrayOnClose: enabled));
  }

  Future<void> setChatSidebarWidth(double width) async {
    await _update(
      _snapshot.copyWith(
        chatSidebarWidth: width.clamp(minChatSidebarWidth, maxChatSidebarWidth),
      ),
    );
  }

  Future<void> setAutomaticFileDownloads(bool enabled) async {
    await _update(_snapshot.copyWith(automaticFileDownloads: enabled));
  }

  Future<void> setMaxAutomaticDownloadBytes(int bytes) async {
    if (bytes < 0) {
      return;
    }

    await _update(_snapshot.copyWith(maxAutomaticDownloadBytes: bytes));
  }

  Future<void> setDownloadDirectory(String? directory) async {
    final trimmed = directory?.trim();
    await _update(
      _snapshot.copyWith(
        downloadDirectory: trimmed == null || trimmed.isEmpty ? null : trimmed,
      ),
    );
  }

  Future<void> setQuickUnlockEnabled(bool enabled) async {
    await _update(_snapshot.copyWith(quickUnlockEnabled: enabled));
  }

  Future<void> setQuickUnlockPromptDismissed(bool dismissed) async {
    await _update(_snapshot.copyWith(quickUnlockPromptDismissed: dismissed));
  }

  Future<void> setAlsoDeleteForContactByDefault(bool value) async {
    await _update(_snapshot.copyWith(alsoDeleteForContactByDefault: value));
  }

  Future<void> setVoicePlaybackSpeed(double speed) async {
    await _update(
      _snapshot.copyWith(voicePlaybackSpeed: _validVoicePlaybackSpeed(speed)),
    );
  }

  Future<void> setComposerRecordMode(ComposerRecordMode mode) async {
    await _update(_snapshot.copyWith(composerRecordMode: mode));
  }

  Future<void> resetQuickUnlock() async {
    await _update(
      _snapshot.copyWith(
        quickUnlockEnabled: false,
        quickUnlockPromptDismissed: false,
      ),
    );
  }

  Future<void> _update(AppSettingsSnapshot snapshot) async {
    _snapshot = snapshot;
    await _onLanguageChanged?.call(snapshot.languageCode);
    notifyListeners();
    await _store.save(snapshot);
  }
}

class AppSettingsScope extends InheritedNotifier<AppSettingsController> {
  const AppSettingsScope({
    super.key,
    required AppSettingsController controller,
    required super.child,
  }) : super(notifier: controller);

  static AppSettingsController of(BuildContext context) {
    final scope = context
        .dependOnInheritedWidgetOfExactType<AppSettingsScope>();
    assert(scope != null, 'AppSettingsScope is missing');

    return scope!.notifier!;
  }
}
