import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_localizations/flutter_localizations.dart';

import 'android_share_intent_service.dart';
import 'app_settings.dart';
import 'attachment_file_service.dart';
import 'avatar_image_service.dart';
import 'background/foreground_mailbox_service.dart';
import 'clipboard_attachment_service.dart';
import 'client_session.dart';
import 'calls/call_diagnostics_log.dart';
import 'calls/flutter_webrtc_call_adapter.dart';
import 'calls/call_webrtc_adapter.dart';
import 'desktop_tray_lifecycle_service.dart';
import 'file_download_service.dart';
import 'file_open_service.dart';
import 'hognet_api.dart';
import 'i18n/strings.g.dart';
import 'identity_file_service.dart';
import 'notifications/hognet_notification_service.dart';
import 'notifications/message_notification_dedupe_store.dart';
import 'security/background_unlock_service.dart';
import 'security/quick_unlock_service.dart';
import 'video_note/video_note_playback_service.dart';
import 'video_note/video_note_recording_service.dart';
import 'voice/voice_playback_service.dart';
import 'voice/voice_recording_service.dart';

class HognetApp extends StatefulWidget {
  HognetApp({
    super.key,
    required this.api,
    IdentityFileService? fileService,
    AvatarImageService? avatarImageService,
    AttachmentFileService? attachmentFileService,
    FileDownloadService? fileDownloadService,
    FileOpenService? fileOpenService,
    AppSettingsStore? settingsStore,
    ClipboardAttachmentService? clipboardAttachmentService,
    HognetNotificationService? notificationService,
    MessageNotificationDedupeStore? notificationDedupeStore,
    ForegroundMailboxService? foregroundMailboxService,
    BackgroundUnlockService? backgroundUnlockService,
    QuickUnlockService? quickUnlockService,
    AndroidShareIntentService? androidShareIntentService,
    DesktopWindowLifecycleService? desktopWindowLifecycleService,
    VoiceRecordingService? voiceRecordingService,
    VoicePlaybackService? voicePlaybackService,
    VideoNotePlaybackService? videoNotePlaybackService,
    VideoNoteRecordingService? videoNoteRecordingService,
    CallDiagnosticsLog? callDiagnosticsLog,
    this.callWebRtcAdapterFactory = _defaultCallWebRtcAdapterFactory,
  }) : fileService = fileService ?? const FileSelectorIdentityFileService(),
       avatarImageService =
           avatarImageService ?? const FileSelectorAvatarImageService(),
       attachmentFileService =
           attachmentFileService ?? const FileSelectorAttachmentFileService(),
       fileDownloadService =
           fileDownloadService ?? const PathProviderFileDownloadService(),
       fileOpenService = fileOpenService ?? const OpenFilexFileOpenService(),
       settingsStore = settingsStore ?? const FileAppSettingsStore(),
       clipboardAttachmentService =
           clipboardAttachmentService ?? defaultClipboardAttachmentService(),
       notificationService =
           notificationService ?? LocalHognetNotificationService(),
       notificationDedupeStore =
           notificationDedupeStore ??
           const FileMessageNotificationDedupeStore(),
       foregroundMailboxService =
           foregroundMailboxService ?? FlutterForegroundMailboxService(),
       backgroundUnlockService =
           backgroundUnlockService ?? PlatformBackgroundUnlockService(),
       quickUnlockService = quickUnlockService ?? PlatformQuickUnlockService(),
       androidShareIntentService =
           androidShareIntentService ?? _defaultAndroidShareIntentService(),
       desktopWindowLifecycleService =
           desktopWindowLifecycleService ??
           defaultDesktopWindowLifecycleService(),
       voiceRecordingService =
           voiceRecordingService ?? const DisabledVoiceRecordingService(),
       voicePlaybackService =
           voicePlaybackService ?? const DisabledVoicePlaybackService(),
       videoNotePlaybackService =
           videoNotePlaybackService ?? const DisabledVideoNotePlaybackService(),
       videoNoteRecordingService =
           videoNoteRecordingService ??
           const DisabledVideoNoteRecordingService(),
       callDiagnosticsLog = callDiagnosticsLog ?? CallDiagnosticsLog();

  final HognetApi api;
  final IdentityFileService fileService;
  final AvatarImageService avatarImageService;
  final AttachmentFileService attachmentFileService;
  final FileDownloadService fileDownloadService;
  final FileOpenService fileOpenService;
  final AppSettingsStore settingsStore;
  final ClipboardAttachmentService clipboardAttachmentService;
  final HognetNotificationService notificationService;
  final MessageNotificationDedupeStore notificationDedupeStore;
  final ForegroundMailboxService foregroundMailboxService;
  final BackgroundUnlockService backgroundUnlockService;
  final QuickUnlockService quickUnlockService;
  final AndroidShareIntentService androidShareIntentService;
  final DesktopWindowLifecycleService desktopWindowLifecycleService;
  final VoiceRecordingService voiceRecordingService;
  final VoicePlaybackService voicePlaybackService;
  final VideoNotePlaybackService videoNotePlaybackService;
  final VideoNoteRecordingService videoNoteRecordingService;
  final CallDiagnosticsLog callDiagnosticsLog;
  final CallWebRtcAdapterFactory? callWebRtcAdapterFactory;

  @override
  State<HognetApp> createState() => _HognetAppState();
}

CallWebRtcAdapter _defaultCallWebRtcAdapterFactory() {
  return FlutterWebRtcCallAdapter();
}

AndroidShareIntentService _defaultAndroidShareIntentService() {
  if (defaultTargetPlatform == TargetPlatform.android) {
    return AndroidShareIntentService();
  }

  return AndroidShareIntentService.disabled();
}

class _HognetAppState extends State<HognetApp> {
  late final AppSettingsController _settingsController;

  CallWebRtcAdapterFactory? get _effectiveCallWebRtcAdapterFactory {
    final factory = widget.callWebRtcAdapterFactory;
    if (factory == null) {
      return null;
    }
    if (identical(factory, _defaultCallWebRtcAdapterFactory)) {
      return () =>
          FlutterWebRtcCallAdapter(diagnosticsLog: widget.callDiagnosticsLog);
    }

    return factory;
  }

  @override
  void initState() {
    super.initState();
    _settingsController = AppSettingsController(
      store: widget.settingsStore,
      onLanguageChanged: LocaleSettings.setLocaleRaw,
    );
    LocaleSettings.setLocaleRawSync(_settingsController.languageCode);
    unawaited(
      widget.desktopWindowLifecycleService.initialize(_settingsController),
    );
    _settingsController.load();
  }

  @override
  void dispose() {
    unawaited(widget.desktopWindowLifecycleService.dispose());
    unawaited(
      disposeAppVideoNotePlaybackService(widget.videoNotePlaybackService),
    );
    _settingsController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AppSettingsScope(
      controller: _settingsController,
      child: TranslationProvider(
        child: AnimatedBuilder(
          animation: _settingsController,
          builder: (context, _) {
            return MaterialApp(
              title: 'HOGNET',
              debugShowCheckedModeBanner: false,
              locale: TranslationProvider.of(context).flutterLocale,
              supportedLocales: AppLocaleUtils.supportedLocales,
              localizationsDelegates: GlobalMaterialLocalizations.delegates,
              theme: _buildTheme(Brightness.light),
              darkTheme: _buildTheme(Brightness.dark),
              themeMode: _settingsController.darkMode
                  ? ThemeMode.dark
                  : ThemeMode.light,
              home: ClientSession(
                api: widget.api,
                fileService: widget.fileService,
                avatarImageService: widget.avatarImageService,
                attachmentFileService: widget.attachmentFileService,
                fileDownloadService: widget.fileDownloadService,
                fileOpenService: widget.fileOpenService,
                clipboardAttachmentService: widget.clipboardAttachmentService,
                notificationService: widget.notificationService,
                notificationDedupeStore: widget.notificationDedupeStore,
                foregroundMailboxService: widget.foregroundMailboxService,
                backgroundUnlockService: widget.backgroundUnlockService,
                quickUnlockService: widget.quickUnlockService,
                androidShareIntentService: widget.androidShareIntentService,
                voiceRecordingService: widget.voiceRecordingService,
                voicePlaybackService: widget.voicePlaybackService,
                videoNotePlaybackService: widget.videoNotePlaybackService,
                videoNoteRecordingService: widget.videoNoteRecordingService,
                callDiagnosticsLog: widget.callDiagnosticsLog,
                callWebRtcAdapterFactory: _effectiveCallWebRtcAdapterFactory,
              ),
            );
          },
        ),
      ),
    );
  }
}

@visibleForTesting
Future<void> disposeAppVideoNotePlaybackService(
  VideoNotePlaybackService service,
) async {
  if (service case final DisposableVideoNotePlaybackService disposableService) {
    await disposableService.disposePlaybackService();
  }
}

ThemeData _buildTheme(Brightness brightness) {
  const accent = Color(0xFF0F766E);
  final dark = brightness == Brightness.dark;
  final colorScheme = ColorScheme.fromSeed(
    seedColor: accent,
    brightness: brightness,
  );
  final surface = dark ? const Color(0xFF17211F) : Colors.white;
  final outline = dark ? const Color(0xFF31413D) : const Color(0xFFD6DEDA);

  return ThemeData(
    colorScheme: colorScheme,
    scaffoldBackgroundColor: dark
        ? const Color(0xFF0F1715)
        : const Color(0xFFF6F8F7),
    useMaterial3: true,
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: surface,
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(8),
        borderSide: BorderSide(color: outline),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(8),
        borderSide: BorderSide(color: outline),
      ),
      focusedBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(8),
        borderSide: const BorderSide(color: accent, width: 1.4),
      ),
      contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: FilledButton.styleFrom(
        backgroundColor: accent,
        foregroundColor: Colors.white,
        fixedSize: const Size.fromHeight(40),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(8)),
        textStyle: const TextStyle(fontWeight: FontWeight.w600),
      ),
    ),
    outlinedButtonTheme: OutlinedButtonThemeData(
      style: OutlinedButton.styleFrom(
        foregroundColor: dark ? const Color(0xFF5EEAD4) : accent,
        fixedSize: const Size.fromHeight(38),
        side: BorderSide(
          color: dark ? const Color(0xFF48645D) : const Color(0xFF9EB8B1),
        ),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(8)),
        textStyle: const TextStyle(fontWeight: FontWeight.w600),
      ),
    ),
    textButtonTheme: TextButtonThemeData(
      style: TextButton.styleFrom(
        foregroundColor: dark ? const Color(0xFF5EEAD4) : accent,
        textStyle: const TextStyle(fontWeight: FontWeight.w600),
      ),
    ),
    drawerTheme: DrawerThemeData(backgroundColor: colorScheme.surface),
    cardColor: surface,
    dividerColor: dark ? const Color(0xFF283632) : const Color(0xFFE0E7E4),
  );
}
