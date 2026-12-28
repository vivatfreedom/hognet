import 'dart:async';
import 'dart:collection';
import 'dart:ui' show ViewFocusEvent, ViewFocusState;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:share_plus/share_plus.dart';

import 'android_share_intent_service.dart';
import 'app_settings.dart';
import 'attachment_file_service.dart';
import 'avatar_image_service.dart';
import 'background/foreground_mailbox_service.dart';
import 'calls/call_diagnostics_log.dart';
import 'calls/call_controller.dart';
import 'calls/call_models.dart';
import 'calls/call_sound_service.dart';
import 'calls/call_wake_lock_service.dart';
import 'calls/call_webrtc_adapter.dart';
import 'chat/mailbox_sync_coordinator.dart';
import 'chat/online_presence_controller.dart';
import 'clipboard_attachment_service.dart';
import 'file_download_service.dart';
import 'file_open_service.dart';
import 'hognet_api.dart';
import 'i18n/strings.g.dart';
import 'identity_file_service.dart';
import 'notifications/hognet_notification_service.dart';
import 'notifications/message_notification_dedupe_store.dart';
import 'screens/add_contact_screen.dart';
import 'screens/bootstrap_screen.dart';
import 'screens/call_screen.dart';
import 'screens/contact_detail_screen.dart';
import 'screens/identity_gate_screen.dart';
import 'screens/identity_settings_screen.dart';
import 'screens/invite_share_screen.dart';
import 'screens/main_shell_screen.dart';
import 'screens/post_create_export_screen.dart';
import 'screens/settings_screen.dart';
import 'security/background_unlock_service.dart';
import 'security/quick_unlock_service.dart';
import 'system_share_upload_tracker.dart';
import 'video_note/video_note_playback_service.dart';
import 'video_note/video_note_recording_service.dart';
import 'voice/voice_playback_service.dart';
import 'voice/voice_recording_service.dart';
import 'widgets/app_frame.dart';
import 'widgets/chat_picker_sheet.dart';
import 'widgets/call_minimized_strip.dart';
import 'widgets/identity_fields.dart';
import 'widgets/message_box.dart';

class ClientSession extends StatefulWidget {
  const ClientSession({
    super.key,
    required this.api,
    required this.fileService,
    required this.avatarImageService,
    required this.attachmentFileService,
    required this.fileDownloadService,
    required this.fileOpenService,
    required this.clipboardAttachmentService,
    required this.notificationService,
    required this.notificationDedupeStore,
    required this.foregroundMailboxService,
    required this.backgroundUnlockService,
    required this.quickUnlockService,
    required this.androidShareIntentService,
    required this.voiceRecordingService,
    required this.voicePlaybackService,
    required this.videoNotePlaybackService,
    required this.videoNoteRecordingService,
    this.callDiagnosticsLog,
    this.callWebRtcAdapterFactory,
    this.callSoundService,
  });

  final HognetApi api;
  final IdentityFileService fileService;
  final AvatarImageService avatarImageService;
  final AttachmentFileService attachmentFileService;
  final FileDownloadService fileDownloadService;
  final FileOpenService fileOpenService;
  final ClipboardAttachmentService clipboardAttachmentService;
  final HognetNotificationService notificationService;
  final MessageNotificationDedupeStore notificationDedupeStore;
  final ForegroundMailboxService foregroundMailboxService;
  final BackgroundUnlockService backgroundUnlockService;
  final QuickUnlockService quickUnlockService;
  final AndroidShareIntentService androidShareIntentService;
  final VoiceRecordingService voiceRecordingService;
  final VoicePlaybackService voicePlaybackService;
  final VideoNotePlaybackService videoNotePlaybackService;
  final VideoNoteRecordingService videoNoteRecordingService;
  final CallDiagnosticsLog? callDiagnosticsLog;
  final CallWebRtcAdapterFactory? callWebRtcAdapterFactory;
  final CallSoundService? callSoundService;

  @override
  State<ClientSession> createState() => _ClientSessionState();
}

class _ClientSessionState extends State<ClientSession>
    with WidgetsBindingObserver {
  static const _relayRefreshInterval = Duration(hours: 6);
  static const _automaticFileDownloadBatchLimit = 20;
  static const _automaticVoiceDownloadLimitBytes = 16 * 1024 * 1024;
  static const _automaticVideoNoteDownloadLimitBytes = 32 * 1024 * 1024;

  late final Future<_InitialLoad> _initialLoad = _loadInitialState();

  ClientIdentitySummary? _identity;
  ClientStartupState? _startupStateOverride;
  BootstrapState _bootstrapState = const BootstrapState(
    relayCount: 0,
    contactCount: 0,
  );
  List<ContactSummary> _contacts = const [];
  List<RelaySummary> _relays = const [];
  List<NodeSummary> _nodes = const [];
  NetworkStateSummary _networkState = const NetworkStateSummary(
    state: 'no_available_path',
  );
  String? _selectedImportBundle;
  List<int>? _selectedImportBackupBytes;
  String? _pendingCreatedExportBundle;
  String? _status;
  String? _error;
  Timer? _relayRefreshTimer;
  Timer? _statusTimer;
  bool _isMailboxSyncing = false;
  bool _pendingMailboxSync = false;
  bool _pendingMailboxSyncRefreshActiveChat = false;
  late final MailboxSyncCoordinator _mailboxSyncCoordinator =
      MailboxSyncCoordinator(
        openStream: (streamId) =>
            widget.api.watchMailboxStream(streamId: streamId),
        cancelStream: (streamId) =>
            widget.api.cancelMailboxStream(streamId: streamId),
        onSync: _syncMailbox,
      );
  bool _isRelayRefreshing = false;
  int _chatReloadRevision = 0;
  HognetNotificationTarget? _notificationTarget;
  String? _activeContactUserId;
  CallController? _activeCallController;
  ContactSummary? _minimizedCallContact;
  bool _voiceCallRouteOpen = false;
  int _coveringRouteDepth = 0;
  AppLifecycleState? _appLifecycleState;
  bool _viewHasFocus = true;
  AppSettingsController? _settingsController;
  bool _isApplyingForegroundMailboxSetting = false;
  bool _foregroundMailboxServiceRunning = false;
  bool _isAutomaticFileDownloadScanning = false;
  bool _hasCompletedInitialAutomaticFileDownloadScan = false;
  final ListQueue<PendingSystemShare> _pendingSystemShares =
      ListQueue<PendingSystemShare>();
  bool _checkedInitialSystemShare = false;
  bool _isSendingSystemShare = false;
  StreamSubscription<PendingSystemShare>? _systemShareSubscription;
  late final SystemShareUploadTracker _systemShareUploadTracker;
  final CallWakeLockService _callWakeLockService =
      const WakelockPlusCallWakeLockService();
  late final CallSoundService _callSoundService =
      widget.callSoundService ?? JustAudioCallSoundService();
  late final OnlinePresenceController _onlinePresenceController;
  final Set<String> _automaticFileDownloadTransferIds = {};

  bool get _isBootstrapped =>
      _bootstrapState.relayCount > 0 || _bootstrapState.contactCount > 0;

  @override
  void initState() {
    super.initState();
    _appLifecycleState = WidgetsBinding.instance.lifecycleState;
    _systemShareUploadTracker = SystemShareUploadTracker(
      isActive: () => mounted,
      onError: _showSystemShareUploadError,
      onFinished: _finishSystemShareUpload,
    );
    _onlinePresenceController = OnlinePresenceController.forApi(
      api: widget.api,
    );
    WidgetsBinding.instance.addObserver(this);
    widget.foregroundMailboxService.setSyncRequestHandler(_syncMailbox);
    unawaited(
      widget.notificationService.initialize(onTap: _openNotificationTarget),
    );
    _systemShareSubscription = widget.androidShareIntentService.incomingShares
        .listen((share) {
          _enqueuePendingSystemShare(share);
          unawaited(_maybeOpenPendingSystemShare());
        });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();

    final settings = AppSettingsScope.of(context);
    if (identical(_settingsController, settings)) {
      return;
    }

    _settingsController?.removeListener(_handleSettingsChanged);
    _settingsController = settings;
    settings.addListener(_handleSettingsChanged);
    unawaited(_applyForegroundMailboxSetting());
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (mounted) {
      setState(() {
        _appLifecycleState = state;
      });
    } else {
      _appLifecycleState = state;
    }
    _syncForegroundActivity();
  }

  @override
  void didChangeViewFocus(ViewFocusEvent event) {
    if (!mounted || event.viewId != View.of(context).viewId) {
      return;
    }

    setState(() {
      _viewHasFocus = event.state == ViewFocusState.focused;
    });
    _syncForegroundActivity();
  }

  bool get _isLifecycleForeground =>
      _appLifecycleState == null ||
      _appLifecycleState == AppLifecycleState.resumed;

  bool get _canInteractWithActiveChat =>
      _isLifecycleForeground && _viewHasFocus && _coveringRouteDepth == 0;

  void _logCallDiagnostics(
    String category,
    String message, [
    Map<String, Object?> details = const {},
  ]) {
    final diagnosticsLog = widget.callDiagnosticsLog;
    if (diagnosticsLog == null) {
      return;
    }

    unawaited(
      diagnosticsLog.record(
        category: category,
        message: message,
        details: details,
      ),
    );
  }

  void _syncForegroundActivity() {
    _onlinePresenceController.setForeground(_canInteractWithActiveChat);
  }

  Future<_InitialLoad> _loadInitialState() async {
    final version = await widget.api.sdkVersion();
    final startupState = await widget.api.startupState();
    final quickUnlockAvailability = startupState.hasIdentityVault
        ? await widget.quickUnlockService.availability()
        : const QuickUnlockAvailability.unsupported('No identity vault');
    final hasQuickUnlockPassphrase = startupState.hasIdentityVault
        ? await widget.quickUnlockService.hasPassphrase()
        : false;

    return _InitialLoad(
      version: version,
      startupState: startupState,
      quickUnlockAvailability: quickUnlockAvailability,
      hasQuickUnlockPassphrase: hasQuickUnlockPassphrase,
    );
  }

  Future<void> _chooseImportFile() async {
    await _runAction(() async {
      final bundle = await widget.fileService.openIdentityBundle();

      if (bundle == null) {
        return;
      }

      setState(() {
        _selectedImportBundle = bundle;
        _selectedImportBackupBytes = null;
        _status = context.t.identityFileSelected;
      });
    });
  }

  Future<void> _chooseImportBackupFile() async {
    await _runAction(() async {
      final bytes = await widget.fileService.openBackupBytes();

      if (bytes == null) {
        return;
      }

      setState(() {
        _selectedImportBundle = null;
        _selectedImportBackupBytes = List.of(bytes);
        _status = context.t.importBackup;
      });
    });
  }

  Future<void> _createIdentity(String displayName, String passphrase) async {
    await _runAction(() async {
      final identity = await widget.api.createIdentity(
        displayName: displayName,
        passphrase: passphrase,
        createdAtMillis: DateTime.now().millisecondsSinceEpoch,
      );
      final bundle = await widget.api.exportIdentity(passphrase: passphrase);

      await _setIdentity(identity, pendingCreatedExportBundle: bundle);
      await _saveBackgroundUnlockPassphrase(passphrase);

      if (!mounted) {
        return;
      }

      setState(() {
        _startupStateOverride = const ClientStartupState(
          hasIdentityVault: true,
        );
        _status = context.t.postCreateExportStatus;
      });
      unawaited(_maybeOfferQuickUnlockEnrollment(passphrase));
    });
  }

  Future<void> _unlockIdentity(String passphrase) async {
    await _runAction(() async {
      final identity = await widget.api.unlockIdentity(passphrase: passphrase);

      await _setIdentity(identity);
      await _saveBackgroundUnlockPassphrase(passphrase);

      if (!mounted) {
        return;
      }

      unawaited(_maybeOfferQuickUnlockEnrollment(passphrase));
    });
  }

  QuickUnlockPromptMessages _quickUnlockPromptMessages() {
    final l10n = context.t;

    return QuickUnlockPromptMessages(
      reason: l10n.quickUnlockAuthenticateReason,
      title: l10n.quickUnlock,
      subtitle: l10n.quickUnlockPromptSubtitle,
      cancel: l10n.cancel,
    );
  }

  QuickUnlockPromptMessages _quickUnlockStoreMessages() {
    final l10n = context.t;

    return QuickUnlockPromptMessages(
      reason: l10n.quickUnlockStoreReason,
      title: l10n.quickUnlock,
      subtitle: l10n.quickUnlockPromptSubtitle,
      cancel: l10n.cancel,
    );
  }

  Future<void> _maybeOfferQuickUnlockEnrollment(String passphrase) async {
    final settings = _settingsController;
    if (settings == null ||
        settings.quickUnlockEnabled ||
        settings.quickUnlockPromptDismissed ||
        passphrase.isEmpty) {
      return;
    }

    final storeMessages = _quickUnlockStoreMessages();

    QuickUnlockAvailability availability;
    try {
      availability = await widget.quickUnlockService.availability();
    } catch (_) {
      return;
    }

    if (!mounted || !availability.supported) {
      return;
    }

    bool? accepted;
    try {
      accepted = await showDialog<bool>(
        context: context,
        builder: (context) {
          final l10n = context.t;

          return AlertDialog(
            key: const Key('quick-unlock-enrollment-dialog'),
            title: Text(l10n.quickUnlockEnablePromptTitle),
            content: Text(l10n.quickUnlockEnablePromptBody),
            actions: [
              TextButton(
                key: const Key('skip-quick-unlock'),
                onPressed: () => Navigator.of(context).pop(false),
                child: Text(l10n.skipForNow),
              ),
              FilledButton(
                key: const Key('enable-quick-unlock'),
                onPressed: () => Navigator.of(context).pop(true),
                child: Text(l10n.enableQuickUnlock),
              ),
            ],
          );
        },
      );
    } catch (_) {
      return;
    }

    if (!mounted) {
      return;
    }

    if (accepted != true) {
      try {
        await settings.setQuickUnlockPromptDismissed(true);
      } catch (_) {
        // Enrollment is optional; passphrase unlock remains available.
      }
      return;
    }

    final enabledMessage = context.t.quickUnlockEnabled;
    final canceledMessage = context.t.quickUnlockCanceled;
    final unavailableMessage = context.t.quickUnlockUnavailable;
    final invalidPassphraseMessage = context.t.quickUnlockInvalidPassphrase;

    QuickUnlockSaveResult result;
    try {
      result = await widget.quickUnlockService.savePassphrase(
        passphrase,
        storeMessages,
      );
    } catch (_) {
      result = QuickUnlockSaveResult.failed;
    }

    if (!mounted) {
      return;
    }

    switch (result) {
      case QuickUnlockSaveResult.saved:
        try {
          await settings.setQuickUnlockEnabled(true);
          await settings.setQuickUnlockPromptDismissed(true);
        } catch (_) {
          try {
            await widget.quickUnlockService.deletePassphrase();
          } catch (_) {
            // Enrollment cleanup is best-effort; passphrase unlock remains.
          }
          try {
            await settings.resetQuickUnlock();
          } catch (_) {
            // Settings may already be unavailable; keep the failure local.
          }
          if (mounted) {
            _showStatus(unavailableMessage, transient: true, clearError: true);
          }
          return;
        }
        if (mounted) {
          _showStatus(enabledMessage, transient: true, clearError: true);
        }
      case QuickUnlockSaveResult.canceled:
        _showStatus(canceledMessage, transient: true, clearError: true);
      case QuickUnlockSaveResult.unavailable:
      case QuickUnlockSaveResult.failed:
        _showStatus(unavailableMessage, transient: true, clearError: true);
      case QuickUnlockSaveResult.invalidPassphrase:
        _showStatus(
          invalidPassphraseMessage,
          transient: true,
          clearError: true,
        );
    }
  }

  Future<void> _quickUnlockIdentity() async {
    final messages = _quickUnlockPromptMessages();
    final resetMessage = context.t.quickUnlockReset;
    final canceledMessage = context.t.quickUnlockCanceled;

    QuickUnlockReadResult readResult;
    try {
      readResult = await widget.quickUnlockService.readPassphrase(messages);
    } catch (_) {
      await _resetQuickUnlock(resetMessage);
      return;
    }

    switch (readResult.outcome) {
      case QuickUnlockReadOutcome.success:
        final passphrase = readResult.passphrase;
        if (passphrase == null || passphrase.isEmpty) {
          await _resetQuickUnlock(resetMessage);
          return;
        }

        try {
          final identity = await widget.api.unlockIdentity(
            passphrase: passphrase,
          );
          await _setIdentity(identity);
          await _saveBackgroundUnlockPassphrase(passphrase);
        } catch (_) {
          await _resetQuickUnlock(resetMessage);
        }
      case QuickUnlockReadOutcome.canceled:
        if (mounted) {
          _showStatus(canceledMessage, transient: true, clearError: true);
        }
      case QuickUnlockReadOutcome.unavailable:
      case QuickUnlockReadOutcome.missing:
      case QuickUnlockReadOutcome.failed:
        await _resetQuickUnlock(resetMessage);
    }
  }

  Future<void> _resetQuickUnlock(String message) async {
    final settings = _settingsController;

    try {
      await widget.quickUnlockService.deletePassphrase();
    } catch (_) {
      // Quick unlock reset is best-effort; passphrase unlock remains available.
    }

    try {
      await settings?.setQuickUnlockEnabled(false);
    } catch (_) {
      // A settings write failure should not prevent passphrase fallback.
    }

    _cancelStatusTimer();

    if (!mounted) {
      return;
    }

    setState(() {
      _error = message;
      _status = null;
    });
  }

  Future<void> _importIdentity(String passphrase) async {
    final bundle = _selectedImportBundle;
    final backupBytes = _selectedImportBackupBytes;

    if (bundle == null && backupBytes == null) {
      setState(() => _error = context.t.chooseIdentityFileFirst);
      return;
    }

    await _runAction(() async {
      final importedAtMillis = DateTime.now().millisecondsSinceEpoch;
      final ClientIdentitySummary identity;

      if (backupBytes != null) {
        await widget.api.importBackup(
          backupBytes: backupBytes,
          passphrase: passphrase,
          importedAtMillis: importedAtMillis,
        );
        identity = await widget.api.unlockIdentity(passphrase: passphrase);
      } else {
        identity = await widget.api.importIdentity(
          bundleJson: bundle!,
          passphrase: passphrase,
          importedAtMillis: importedAtMillis,
        );
      }

      await _setIdentity(identity);
      await _saveBackgroundUnlockPassphrase(passphrase);

      if (!mounted) {
        return;
      }

      setState(() {
        _startupStateOverride = const ClientStartupState(
          hasIdentityVault: true,
        );
      });
      unawaited(_maybeOfferQuickUnlockEnrollment(passphrase));
    });
  }

  Future<void> _saveCreatedExport() async {
    final identity = _identity;
    final bundle = _pendingCreatedExportBundle;

    if (identity == null || bundle == null) {
      return;
    }

    await _runAction(() async {
      final savedPath = await widget.fileService.saveIdentityBundle(
        suggestedName: exportFileName(identity),
        bundleJson: bundle,
      );

      if (!mounted) {
        return;
      }

      final status = savedPath == null
          ? context.t.exportFileNotSaved
          : context.t.exportFileSaved;

      if (savedPath != null) {
        setState(() => _pendingCreatedExportBundle = null);
      }

      _showStatus(status, transient: true, clearError: true);
    });
  }

  Future<void> _exportIdentityFromSettings(String passphrase) async {
    final identity = _identity;

    if (identity == null) {
      return;
    }

    await _runAction(() async {
      final bundle = await widget.api.exportIdentity(passphrase: passphrase);
      final savedPath = await widget.fileService.saveIdentityBundle(
        suggestedName: exportFileName(identity),
        bundleJson: bundle,
      );

      if (!mounted) {
        return;
      }

      _showStatus(
        savedPath == null
            ? context.t.exportFileNotSaved
            : context.t.exportFileSaved,
        transient: true,
        clearError: true,
      );
    });
  }

  Future<void> _exportBackupFromSettings(
    String passphrase, {
    required bool includeMessages,
    required bool includeMedia,
  }) async {
    final identity = _identity;

    if (identity == null) {
      return;
    }

    await _runAction(() async {
      final summary = await widget.api.exportBackup(
        passphrase: passphrase,
        includeMessages: includeMessages,
        includeMedia: includeMessages && includeMedia,
        createdAtMillis: DateTime.now().millisecondsSinceEpoch,
      );
      final savedPath = await widget.fileService.saveBackupBytes(
        suggestedName: _backupFileName(identity),
        bytes: summary.bytes,
      );

      if (!mounted) {
        return;
      }

      _showStatus(
        savedPath == null
            ? context.t.exportFileNotSaved
            : context.t.backupSaved,
        transient: true,
        clearError: true,
      );
    });
  }

  Future<QuickUnlockSaveResult> _enableQuickUnlockFromSettings(
    String passphrase,
  ) async {
    if (passphrase.isEmpty) {
      return QuickUnlockSaveResult.invalidPassphrase;
    }

    try {
      await widget.api.unlockIdentity(passphrase: passphrase);
    } catch (_) {
      return QuickUnlockSaveResult.invalidPassphrase;
    }

    QuickUnlockSaveResult result;
    try {
      result = await widget.quickUnlockService.savePassphrase(
        passphrase,
        _quickUnlockStoreMessages(),
      );
    } catch (_) {
      return QuickUnlockSaveResult.failed;
    }

    if (result != QuickUnlockSaveResult.saved) {
      return result;
    }

    final settings = _settingsController;
    if (settings == null) {
      await _deleteQuickUnlockPassphraseBestEffort();
      return QuickUnlockSaveResult.failed;
    }

    try {
      await settings.setQuickUnlockEnabled(true);
      await settings.setQuickUnlockPromptDismissed(true);
    } catch (_) {
      await _deleteQuickUnlockPassphraseBestEffort();
      try {
        await settings.resetQuickUnlock();
      } catch (_) {
        // Settings may be unavailable; do not leave the secure secret behind.
      }
      return QuickUnlockSaveResult.failed;
    }

    return QuickUnlockSaveResult.saved;
  }

  Future<void> _disableQuickUnlockFromSettings() async {
    final settings = _settingsController;
    await widget.quickUnlockService.deletePassphrase();

    try {
      await settings?.setQuickUnlockEnabled(false);
    } catch (_) {
      // The secure secret is already gone; keep the UI aligned with storage.
    }

    try {
      await settings?.setQuickUnlockPromptDismissed(true);
    } catch (_) {
      // Settings persistence is best-effort after secure deletion succeeds.
    }
  }

  Future<void> _deleteQuickUnlockPassphraseBestEffort() async {
    try {
      await widget.quickUnlockService.deletePassphrase();
    } catch (_) {
      // Passphrase unlock remains available; callers surface the failure.
    }
  }

  Future<void> _saveBackgroundUnlockPassphrase(String passphrase) async {
    final settings = _settingsController;
    if (settings?.backgroundConnectionEnabled != true ||
        !widget.foregroundMailboxService.isSupported ||
        !widget.backgroundUnlockService.isSupported ||
        passphrase.isEmpty) {
      return;
    }

    try {
      await widget.backgroundUnlockService.savePassphrase(passphrase);
    } catch (_) {
      // Foreground UI remains usable; background service retries after unlock.
    }
  }

  Future<void> _deleteBackgroundUnlockPassphraseBestEffort() async {
    try {
      await widget.backgroundUnlockService.deletePassphrase();
    } catch (_) {
      // Local profile reset/logout and settings changes must continue.
    }
  }

  Future<ClientIdentitySummary> _renameIdentity(
    String displayName,
    String passphrase,
  ) async {
    final identity = await widget.api.renameIdentity(
      passphrase: passphrase,
      displayName: displayName,
      updatedAtMillis: DateTime.now().millisecondsSinceEpoch,
    );

    if (mounted) {
      setState(() {
        _identity = identity;
        _status = context.t.displayNameUpdated;
        _error = null;
      });
    }

    return identity;
  }

  Future<ClientIdentitySummary> _setAvatar() async {
    final currentIdentity = _identity;
    if (currentIdentity == null) {
      throw StateError('identity is locked');
    }

    setState(() => _error = null);

    try {
      final avatar = await widget.avatarImageService.pickAvatar();
      if (avatar == null) {
        return currentIdentity;
      }

      final nextIdentity = await widget.api.updateAvatar(
        bytes: avatar.bytes,
        mimeType: avatar.mimeType,
        width: avatar.width,
        height: avatar.height,
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );
      if (mounted) {
        setState(() => _identity = nextIdentity);
      }
      await _refreshNetworkState();

      return nextIdentity;
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
      rethrow;
    }
  }

  Future<ClientIdentitySummary> _removeAvatar() async {
    final currentIdentity = _identity;
    if (currentIdentity == null) {
      throw StateError('identity is locked');
    }

    setState(() => _error = null);

    try {
      final nextIdentity = await widget.api.removeAvatar(
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );
      if (mounted) {
        setState(() => _identity = nextIdentity);
      }
      await _refreshNetworkState();

      return nextIdentity;
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
      rethrow;
    }
  }

  void _skipCreatedExport() {
    setState(() {
      _pendingCreatedExportBundle = null;
      _status = null;
      _error = null;
    });
  }

  Future<void> _acceptInvite(String inviteCode) async {
    await _runAction(() async {
      final invite = await widget.api.acceptInvite(
        inviteCode: inviteCode,
        importedAtMillis: DateTime.now().millisecondsSinceEpoch,
      );

      await _refreshNetworkState();

      if (!mounted) {
        return;
      }

      _showStatus(
        context.t.inviteAccepted(
          userId: invite.inviterUserId,
          relayCount: context.t.relayImported(n: invite.relayCount),
        ),
        transient: true,
      );
      _startMailboxSync();
      _startRelayRefresh();
    });
  }

  Future<void> _addNode(String endpoint) async {
    await _runAction(() async {
      final node = await widget.api.addNode(
        endpoint: endpoint,
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );

      await _refreshNetworkState();

      if (!mounted) {
        return;
      }

      _showStatus(
        context.t.networkNodeAdded(nodeId: node.nodeId),
        transient: true,
      );
      _startMailboxSync();
      _startRelayRefresh();
    });
  }

  Future<String> _createInvite() async {
    final createdAtMillis = DateTime.now().millisecondsSinceEpoch;
    final expiresAtMillis =
        createdAtMillis + const Duration(days: 7).inMilliseconds;

    setState(() => _error = null);

    try {
      final invite = await widget.api.createInvite(
        createdAtMillis: createdAtMillis,
        expiresAtMillis: expiresAtMillis,
      );

      if (mounted) {
        _showStatus(context.t.inviteCreated, transient: true, clearError: true);
      }

      return invite;
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }

      rethrow;
    }
  }

  Future<void> _copyInvite(String inviteCode) async {
    await Clipboard.setData(ClipboardData(text: inviteCode));
  }

  Future<void> _shareInvite(String inviteCode) async {
    await SharePlus.instance.share(
      ShareParams(text: inviteCode, subject: 'HOGNET invite'),
    );
  }

  Future<T?> _coverMainShellWhile<T>(Future<T?> Function() action) async {
    _setCoveringRouteDepth(_coveringRouteDepth + 1);

    try {
      return await action();
    } finally {
      _setCoveringRouteDepth(_coveringRouteDepth - 1);
    }
  }

  void _setCoveringRouteDepth(int depth) {
    final nextDepth = depth < 0 ? 0 : depth;

    if (_coveringRouteDepth == nextDepth) {
      return;
    }

    if (mounted) {
      setState(() {
        _coveringRouteDepth = nextDepth;
      });
    } else {
      _coveringRouteDepth = nextDepth;
    }
    _syncForegroundActivity();
  }

  Future<T?> _pushCoveringMainShell<T>(Route<T> route) {
    return _coverMainShellWhile(() => Navigator.of(context).push<T>(route));
  }

  Future<void> _openInviteShare() async {
    await _pushCoveringMainShell<void>(
      MaterialPageRoute(
        builder: (context) => InviteShareScreen(
          onCreateInvite: _createInvite,
          onCopyInvite: _copyInvite,
          onShareInvite: _shareInvite,
        ),
      ),
    );
  }

  Future<ContactCodePreview> _previewContactCode(String code) {
    return widget.api.previewContactCode(
      code: code,
      nowMillis: DateTime.now().millisecondsSinceEpoch,
    );
  }

  Future<ContactSummary> _addContactCode(String code) async {
    final contact = await widget.api.addContactCode(
      code: code,
      importedAtMillis: DateTime.now().millisecondsSinceEpoch,
    );

    await _refreshNetworkState();

    if (mounted) {
      _showStatus(
        context.t.contactAdded(displayName: _contactLabel(contact)),
        transient: true,
      );
    }

    _startMailboxSync();

    return contact;
  }

  Future<void> _openAddContact() async {
    await _pushCoveringMainShell<void>(
      MaterialPageRoute(
        builder: (context) => AddContactScreen(
          onPreviewContactCode: _previewContactCode,
          onAddContactCode: _addContactCode,
        ),
      ),
    );
  }

  Future<String> _createContactShare(ContactSummary contact) async {
    final createdAtMillis = DateTime.now().millisecondsSinceEpoch;
    final expiresAtMillis =
        createdAtMillis + const Duration(days: 7).inMilliseconds;

    return widget.api.createContactShare(
      contactUserId: contact.userId,
      createdAtMillis: createdAtMillis,
      expiresAtMillis: expiresAtMillis,
    );
  }

  Future<void> _openContactDetails(ContactSummary contact) async {
    await _pushCoveringMainShell<void>(
      MaterialPageRoute(
        builder: (context) => ContactDetailScreen(
          contact: contact,
          onShareContact: _openContactShare,
          onStartVoiceCall: widget.callWebRtcAdapterFactory == null
              ? null
              : () => _openVoiceCall(contact),
        ),
      ),
    );
  }

  Future<void> _openVoiceCall(
    ContactSummary contact, {
    CallController? controller,
    bool startOutgoing = true,
  }) async {
    if (_voiceCallRouteOpen) {
      return;
    }

    final adapterFactory = widget.callWebRtcAdapterFactory;
    if (adapterFactory == null && controller == null) {
      return;
    }

    if (_activeCallController case final activeController?
        when !identical(activeController, controller)) {
      return;
    }

    final callController =
        controller ??
        CallController(
          api: widget.api,
          webRtc: adapterFactory!(),
          diagnosticsLog: widget.callDiagnosticsLog,
          soundService: _callSoundService,
        );
    _activeCallController = callController;
    var minimized = false;

    if (mounted) {
      setState(() {
        _voiceCallRouteOpen = true;
        _minimizedCallContact = null;
      });
    } else {
      _voiceCallRouteOpen = true;
      _minimizedCallContact = null;
    }

    try {
      await _pushCoveringMainShell<void>(
        MaterialPageRoute(
          builder: (context) => VoiceCallScreen(
            contact: contact,
            controller: callController,
            startOutgoing: startOutgoing,
            wakeLockService: _callWakeLockService,
            disposeControllerOnClose: false,
            onMinimize: () {
              minimized = true;
              if (mounted) {
                setState(() {
                  _minimizedCallContact = contact;
                });
              } else {
                _minimizedCallContact = contact;
              }
            },
          ),
        ),
      );
    } finally {
      _voiceCallRouteOpen = false;
      if (identical(_activeCallController, callController) && !minimized) {
        callController.dispose();
        _activeCallController = null;
        if (mounted) {
          setState(() {
            _minimizedCallContact = null;
          });
        } else {
          _minimizedCallContact = null;
        }
      } else if (mounted) {
        setState(() {});
      }
    }
  }

  Future<void> _openContactShare(ContactSummary contact) async {
    final l10n = context.t;

    await _pushCoveringMainShell<void>(
      MaterialPageRoute(
        builder: (context) => InviteShareScreen(
          title: l10n.shareContact,
          heading: l10n.contactShareHeading(
            displayName: _contactLabel(contact),
          ),
          helpText: l10n.contactShareHelp,
          copiedText: l10n.contactCopied,
          sharedText: l10n.contactShared,
          onCreateInvite: () => _createContactShare(contact),
          onCopyInvite: _copyInvite,
          onShareInvite: (code) async {
            await SharePlus.instance.share(
              ShareParams(text: code, subject: 'HOGNET contact'),
            );
          },
        ),
      ),
    );
  }

  Future<void> _shareContactInChat(ContactSummary recipient) async {
    final shareableContacts = _contacts
        .where((contact) => contact.userId != recipient.userId)
        .toList(growable: false);

    if (shareableContacts.isEmpty) {
      _showStatus(context.t.noOtherContactsToShare, transient: true);
      return;
    }

    final selected = await _coverMainShellWhile<ContactSummary>(() {
      return showModalBottomSheet<ContactSummary>(
        context: context,
        builder: (context) => SafeArea(
          child: ListView(
            shrinkWrap: true,
            children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(18, 18, 18, 8),
                child: Text(
                  context.t.shareContact,
                  style: Theme.of(
                    context,
                  ).textTheme.titleLarge?.copyWith(fontWeight: FontWeight.w800),
                ),
              ),
              for (final contact in shareableContacts)
                ListTile(
                  key: Key('share-contact-${contact.userId}'),
                  leading: const CircleAvatar(
                    child: Icon(Icons.person_outline),
                  ),
                  title: Text(_contactLabel(contact)),
                  subtitle: Text(
                    contact.userId,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  onTap: () => Navigator.of(context).pop(contact),
                ),
            ],
          ),
        ),
      );
    });

    if (selected == null) {
      return;
    }

    await _runAction(() async {
      final code = await _createContactShare(selected);
      await _saveLocalChatMessage(recipient, code);
      await _refreshNetworkState();

      if (mounted) {
        setState(() => _chatReloadRevision += 1);
        _showStatus(
          context.t.sharedContactWith(
            contact: _contactLabel(selected),
            recipient: _contactLabel(recipient),
          ),
          transient: true,
        );
      }
    });
  }

  Future<void> _openSettings() async {
    final identity = _identity;
    final settings = _settingsController ?? AppSettingsScope.of(context);

    if (identity == null) {
      return;
    }

    final initialLoad = await _initialLoad;
    if (!mounted) {
      return;
    }

    final startupState = _startupStateOverride ?? initialLoad.startupState;
    final quickUnlockAvailability = await _quickUnlockAvailabilityForSettings(
      initialLoad,
      startupState,
    );
    if (!mounted) {
      return;
    }

    final quickUnlockAvailable = quickUnlockAvailability.supported;
    final quickUnlockEnabled =
        quickUnlockAvailable && settings.quickUnlockEnabled;

    await _pushCoveringMainShell<void>(
      MaterialPageRoute(
        builder: (context) => SettingsScreen(
          identity: identity,
          nodes: _nodes,
          networkState: _networkState,
          onExportIdentity: _exportIdentityFromSettings,
          onExportBackup: _exportBackupFromSettings,
          onRenameIdentity: _renameIdentity,
          onSetAvatar: _setAvatar,
          onRemoveAvatar: _removeAvatar,
          quickUnlockAvailable: quickUnlockAvailable,
          quickUnlockEnabled: quickUnlockEnabled,
          onEnableQuickUnlock: _enableQuickUnlockFromSettings,
          onDisableQuickUnlock: _disableQuickUnlockFromSettings,
          onAddNode: _addNodeFromSettings,
          onRemoveNode: _removeNodeFromSettings,
          onCheckNodeStatus: _checkNodeStatus,
          onRefreshNodes: _refreshNodesForSettings,
          onOpenInvite: _openInviteShare,
          fileDownloadService: widget.fileDownloadService,
          sdkVersion: initialLoad.version,
          callDiagnosticsLog: widget.callDiagnosticsLog,
          backgroundConnectionSupported:
              widget.foregroundMailboxService.isSupported,
          onBackgroundConnectionChanged: (enabled) async {
            await settings.setBackgroundConnectionEnabled(enabled);
          },
          onLogout: _logout,
        ),
      ),
    );
  }

  Future<void> _openIdentitySettings() async {
    final identity = _identity;
    if (identity == null) {
      return;
    }

    await _pushCoveringMainShell<void>(
      MaterialPageRoute(
        builder: (context) => IdentitySettingsScreen(
          identity: identity,
          onExportIdentity: _exportIdentityFromSettings,
          onExportBackup: _exportBackupFromSettings,
          onSetAvatar: _setAvatar,
          onRemoveAvatar: _removeAvatar,
          onRenameIdentity: _renameIdentity,
        ),
      ),
    );
  }

  Future<QuickUnlockAvailability> _quickUnlockAvailabilityForSettings(
    _InitialLoad initialLoad,
    ClientStartupState startupState,
  ) async {
    if (!startupState.hasIdentityVault) {
      return const QuickUnlockAvailability.unsupported('No identity vault');
    }

    try {
      return await widget.quickUnlockService.availability();
    } catch (_) {
      return initialLoad.quickUnlockAvailability;
    }
  }

  Future<NetworkNodeSettingsSnapshot> _addNodeFromSettings(
    String endpoint,
  ) async {
    setState(() => _error = null);

    final node = await widget.api.addNode(
      endpoint: endpoint,
      nowMillis: DateTime.now().millisecondsSinceEpoch,
    );

    await _refreshNetworkState();

    if (mounted) {
      _showStatus(
        context.t.networkNodeAdded(nodeId: node.nodeId),
        transient: true,
      );
    }

    _startRelayRefresh();

    return _networkNodeSettingsSnapshot();
  }

  Future<NetworkNodeSettingsSnapshot> _removeNodeFromSettings(
    String nodeId,
  ) async {
    setState(() => _error = null);

    await widget.api.removeNode(nodeId: nodeId);
    await _refreshNetworkState();

    return _networkNodeSettingsSnapshot();
  }

  Future<NodeStatusSummary> _checkNodeStatus(String endpoint) {
    return widget.api.checkNodeStatus(
      endpoint: endpoint,
      nowMillis: DateTime.now().millisecondsSinceEpoch,
    );
  }

  Future<NetworkNodeSettingsSnapshot> _refreshNodesForSettings() async {
    await widget.api.refreshNodes(
      nowMillis: DateTime.now().millisecondsSinceEpoch,
    );
    await _refreshNetworkState();

    return _networkNodeSettingsSnapshot();
  }

  NetworkNodeSettingsSnapshot _networkNodeSettingsSnapshot() {
    return NetworkNodeSettingsSnapshot(
      nodes: _nodes,
      networkState: _networkState,
    );
  }

  Future<List<ChatMessageSummary>> _listChatMessagePage(
    ContactSummary contact, {
    ChatMessageCursor? before,
    ChatMessageCursor? after,
    required int limit,
    required bool syncMailbox,
  }) async {
    final identity = _identity;

    if (identity == null) {
      return const [];
    }

    if (syncMailbox) {
      await _syncMailbox(refreshActiveChat: false);
    }

    return widget.api
        .listChatMessagePage(
          localUserId: identity.userId,
          contactUserId: contact.userId,
          before: before,
          after: after,
          limit: limit,
          syncMailbox: false,
        )
        .then((messages) {
          unawaited(_refreshNetworkState());
          unawaited(_downloadReadyFilesAutomatically(messages));
          return messages;
        });
  }

  Future<List<ChatMessageSummary>> _listChatMessagesByIds(
    ContactSummary contact,
    List<String> messageIds,
  ) async {
    final identity = _identity;

    if (identity == null || messageIds.isEmpty) {
      return const [];
    }

    final messages = await widget.api.listChatMessagesByIds(
      localUserId: identity.userId,
      contactUserId: contact.userId,
      messageIds: messageIds,
    );
    unawaited(_downloadReadyFilesAutomatically(messages));

    return messages;
  }

  Future<List<CallSessionSummary>> _listCallHistory(
    ContactSummary contact,
  ) async {
    return widget.api.listCallHistory(contactUserId: contact.userId);
  }

  Future<void> _markConversationRead(
    ContactSummary contact,
    int readAtMillis,
  ) async {
    final identity = _identity;

    if (identity == null) {
      return;
    }

    await widget.api.markConversationRead(
      localUserId: identity.userId,
      contactUserId: contact.userId,
      readAtMillis: readAtMillis,
    );
    unawaited(_refreshNetworkState());
  }

  Future<List<ChatMessageSearchResult>> _searchChatMessages(
    ContactSummary contact,
    String query,
  ) async {
    final identity = _identity;

    if (identity == null) {
      return const [];
    }

    return widget.api.searchMessagesInConversation(
      localUserId: identity.userId,
      contactUserId: contact.userId,
      query: query,
    );
  }

  Future<List<ChatMessageSearchResult>> _searchAllChatMessages(
    String query,
  ) async {
    final identity = _identity;

    if (identity == null) {
      return const [];
    }

    return widget.api.searchMessagesAcrossConversations(
      localUserId: identity.userId,
      query: query,
    );
  }

  Future<List<ChatMessageSummary>> _loadChatMessageWindow(
    ContactSummary contact,
    ChatMessageCursor around,
  ) async {
    final identity = _identity;

    if (identity == null) {
      return const [];
    }

    return widget.api.listChatMessageWindow(
      localUserId: identity.userId,
      contactUserId: contact.userId,
      around: around,
    );
  }

  Future<List<ChatMessageSummary>> _loadChatMessageWindowById(
    ContactSummary contact,
    String messageId,
  ) async {
    final identity = _identity;

    if (identity == null) {
      return const [];
    }

    return widget.api.listChatMessageWindowById(
      localUserId: identity.userId,
      contactUserId: contact.userId,
      messageId: messageId,
    );
  }

  Future<ChatMessageSummary> _saveLocalChatMessage(
    ContactSummary contact,
    String text, {
    String? replyToMessageId,
  }) async {
    final identity = _identity;

    if (identity == null) {
      throw StateError('identity is locked');
    }

    return widget.api.saveLocalChatMessage(
      senderUserId: identity.userId,
      recipientUserId: contact.userId,
      text: text,
      createdAtMillis: DateTime.now().millisecondsSinceEpoch,
      replyToMessageId: replyToMessageId,
    );
  }

  Future<ChatMessageSummary> _setMessageReaction(
    ContactSummary contact,
    String targetMessageId,
    String reactionKey,
  ) async {
    final message = await widget.api.setMessageReaction(
      contactUserId: contact.userId,
      targetMessageId: targetMessageId,
      reactionKey: reactionKey,
      reactedAtMillis: DateTime.now().millisecondsSinceEpoch,
    );

    await _refreshNetworkState();

    return message;
  }

  Future<ChatMessageSummary> _clearMessageReaction(
    ContactSummary contact,
    String targetMessageId,
  ) async {
    final message = await widget.api.clearMessageReaction(
      contactUserId: contact.userId,
      targetMessageId: targetMessageId,
      reactedAtMillis: DateTime.now().millisecondsSinceEpoch,
    );

    await _refreshNetworkState();

    return message;
  }

  Future<ChatMessageSummary> _editChatMessageText(
    ContactSummary contact,
    String targetMessageId,
    String text,
  ) async {
    final message = await widget.api.editChatMessageText(
      contactUserId: contact.userId,
      targetMessageId: targetMessageId,
      text: text,
      editedAtMillis: DateTime.now().millisecondsSinceEpoch,
    );

    await _refreshNetworkState();

    return message;
  }

  Future<ChatMessageSummary> _editFileOfferCaption(
    ContactSummary contact,
    String targetMessageId,
    String? caption,
  ) async {
    final message = await widget.api.editFileOfferCaption(
      contactUserId: contact.userId,
      targetMessageId: targetMessageId,
      caption: caption,
      editedAtMillis: DateTime.now().millisecondsSinceEpoch,
    );

    await _refreshNetworkState();

    return message;
  }

  Future<void> _hideChatMessage(
    ContactSummary contact,
    String targetMessageId,
  ) async {
    await widget.api.hideChatMessage(
      localUserId: _identity!.userId,
      contactUserId: contact.userId,
      targetMessageId: targetMessageId,
      hiddenAtMillis: DateTime.now().millisecondsSinceEpoch,
    );

    await _refreshNetworkState();
  }

  Future<void> _deleteChatMessageForEveryone(
    ContactSummary contact,
    String targetMessageId,
  ) async {
    await widget.api.deleteChatMessageForEveryone(
      contactUserId: contact.userId,
      targetMessageId: targetMessageId,
      deletedAtMillis: DateTime.now().millisecondsSinceEpoch,
    );

    await _refreshNetworkState();
  }

  Future<ChatMessageSummary?> _findLastEditableSentMessage(
    ContactSummary contact,
  ) async {
    final identity = _identity;

    if (identity == null) {
      return null;
    }

    return widget.api.findLastEditableSentMessage(
      localUserId: identity.userId,
      contactUserId: contact.userId,
    );
  }

  Future<ChatMessageSummary> _retryChatMessage(
    ContactSummary contact,
    String messageId,
  ) async {
    final message = await widget.api.retryChatMessage(
      messageId: messageId,
      nowMillis: DateTime.now().millisecondsSinceEpoch,
    );

    await _refreshNetworkState();

    return message;
  }

  Future<ContactSummary?> _showChatPicker({required String title}) {
    return _coverMainShellWhile<ContactSummary>(() {
      return showModalBottomSheet<ContactSummary>(
        context: context,
        builder: (sheetContext) => ChatPickerSheet(
          title: title,
          contacts: _contacts,
          onCancel: () => Navigator.of(sheetContext).pop(),
          onSelected: (contact) => Navigator.of(sheetContext).pop(contact),
        ),
      );
    });
  }

  Future<void> _maybeOpenPendingSystemShare() async {
    if (_identity == null || _contacts.isEmpty || _isSendingSystemShare) {
      return;
    }

    _isSendingSystemShare = true;

    try {
      if (!_checkedInitialSystemShare) {
        _checkedInitialSystemShare = true;
        final share = await widget.androidShareIntentService.takeInitialShare();
        if (!mounted) {
          return;
        }

        if (share != null && !share.isEmpty) {
          _pendingSystemShares.addFirst(share);
        }
      }

      while (mounted &&
          _identity != null &&
          _contacts.isNotEmpty &&
          _pendingSystemShares.isNotEmpty) {
        final share = _pendingSystemShares.removeFirst();
        await _sendPendingSystemShare(share);
      }
    } finally {
      _isSendingSystemShare = false;
    }
  }

  void _enqueuePendingSystemShare(PendingSystemShare share) {
    if (share.isEmpty) {
      return;
    }

    _pendingSystemShares.add(share);
  }

  Future<void> _sendPendingSystemShare(PendingSystemShare share) async {
    if (share.isEmpty || !mounted) {
      return;
    }

    try {
      final target = await _showChatPicker(title: context.t.sendTo);
      if (target == null || !mounted) {
        return;
      }

      final text = share.text?.trim();
      FileUploadTask? uploadTask;

      if (share.uris.isNotEmpty) {
        final files = await _copySharedUrisToPickedAttachments(share.uris);
        uploadTask = await _sendAttachmentFiles(
          target,
          files,
          replyToMessageId: null,
        );
        if (uploadTask != null) {
          _systemShareUploadTracker.track(uploadTask, target);
        }
      }

      if (text != null && text.isNotEmpty) {
        await _saveLocalChatMessage(target, text, replyToMessageId: null);
      }

      await _refreshNetworkState();
      _reloadActiveChatIfTarget(target);
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
    }
  }

  Future<List<PickedAttachment>> _copySharedUrisToPickedAttachments(
    List<SharedContentUri> uris,
  ) async {
    if (uris.length > maxFilesPerTransfer) {
      throw StateError('Cannot share more than $maxFilesPerTransfer files.');
    }

    final files = <PickedAttachment>[];
    var remainingBytes = maxFileTransferBytes;
    for (final uri in uris) {
      final metadataSize = uri.sizeBytes;
      if (metadataSize != null && metadataSize > remainingBytes) {
        throw StateError('Shared files cannot exceed 100 MB total.');
      }

      final file = await widget.androidShareIntentService
          .copySharedUriToAttachment(uri, maxBytes: remainingBytes);
      final copiedSize = file.sizeBytes ?? metadataSize;
      if (copiedSize == null) {
        throw StateError('Shared file size could not be determined.');
      }
      if (copiedSize > remainingBytes) {
        throw StateError('Shared files cannot exceed 100 MB total.');
      }

      files.add(file);
      remainingBytes -= copiedSize;
    }
    return files;
  }

  void _showSystemShareUploadError(String message) {
    if (!mounted) {
      return;
    }

    setState(() {
      _error = message;
      _status = null;
    });
  }

  Future<void> _finishSystemShareUpload(ContactSummary target) async {
    if (!mounted) {
      return;
    }

    await _refreshNetworkState();
    _reloadActiveChatIfTarget(target);
  }

  Future<FileUploadTask?> _forwardMessage(
    ContactSummary sourceContact,
    ChatMessageSummary sourceMessage,
  ) async {
    final targetContact = await _showChatPicker(title: context.t.forwardTo);

    if (targetContact == null || !mounted) {
      return null;
    }

    final createdAt = DateTime.now().millisecondsSinceEpoch;
    final sourceMessageId = sourceMessage.messageId;

    if (sourceMessage.fileTransfer == null) {
      await widget.api.forwardChatMessage(
        sourceContactUserId: sourceContact.userId,
        targetContactUserId: targetContact.userId,
        sourceMessageId: sourceMessageId,
        createdAtMillis: createdAt,
      );
      await _refreshNetworkState();
      _reloadActiveChatIfTarget(targetContact);
      return null;
    }

    final offer = await widget.api.forwardFileOffer(
      sourceContactUserId: sourceContact.userId,
      targetContactUserId: targetContact.userId,
      sourceMessageId: sourceMessageId,
      createdAtMillis: createdAt,
      uploadExpiresAtMillis:
          createdAt + const Duration(hours: 24).inMilliseconds,
    );

    await _refreshNetworkState();
    _reloadActiveChatIfTarget(targetContact);

    return _uploadTaskForOffer(offer);
  }

  void _reloadActiveChatIfTarget(ContactSummary targetContact) {
    if (!mounted || _activeContactUserId != targetContact.userId) {
      return;
    }

    setState(() => _chatReloadRevision += 1);
  }

  Future<List<PickedAttachment>> _pickAttachments(
    AttachmentPickKind kind,
  ) async {
    return widget.attachmentFileService.pickAttachments(kind);
  }

  Future<List<PickedAttachment>> _pasteAttachments() async {
    final settings = _settingsController ?? AppSettingsScope.of(context);
    final outputDir =
        settings.downloadDirectory ??
        await widget.fileDownloadService.defaultDownloadDirectory();

    return widget.clipboardAttachmentService.pasteAttachments(
      outputDirectory: outputDir,
    );
  }

  Future<FileUploadTask?> _sendAttachmentFiles(
    ContactSummary contact,
    List<PickedAttachment> files, {
    String? caption,
    String? replyToMessageId,
  }) async {
    final identity = _identity;

    if (identity == null) {
      throw StateError('identity is locked');
    }

    if (files.isEmpty) {
      return null;
    }

    final createdAt = DateTime.now().millisecondsSinceEpoch;
    final offer = await widget.api.createFileOffer(
      recipientUserId: contact.userId,
      files: files
          .map(
            (file) => FileTransferInput(
              path: file.path,
              fileName: file.fileName,
              mimeType: file.mimeType,
              presentation: file.presentation,
            ),
          )
          .toList(growable: false),
      createdAtMillis: createdAt,
      uploadExpiresAtMillis:
          createdAt + const Duration(hours: 24).inMilliseconds,
      caption: caption,
      replyToMessageId: replyToMessageId,
    );

    return _uploadTaskForOffer(offer);
  }

  Future<FileUploadTask?> _sendVoiceMessage(
    ContactSummary contact,
    RecordedVoiceMessage voice, {
    String? replyToMessageId,
  }) async {
    final identity = _identity;

    if (identity == null) {
      throw StateError('identity is locked');
    }

    final createdAt = DateTime.now().millisecondsSinceEpoch;
    final offer = await widget.api.createFileOffer(
      recipientUserId: contact.userId,
      files: [voice.toFileTransferInput()],
      createdAtMillis: createdAt,
      uploadExpiresAtMillis:
          createdAt + const Duration(hours: 24).inMilliseconds,
      replyToMessageId: replyToMessageId,
    );

    return _uploadTaskForOffer(offer);
  }

  Future<FileUploadTask?> _sendVideoNoteMessage(
    ContactSummary contact,
    RecordedVideoNoteMessage videoNote, {
    String? replyToMessageId,
  }) async {
    final identity = _identity;

    if (identity == null) {
      throw StateError('identity is locked');
    }

    final createdAt = DateTime.now().millisecondsSinceEpoch;
    final offer = await widget.api.createFileOffer(
      recipientUserId: contact.userId,
      files: [videoNote.toFileTransferInput()],
      createdAtMillis: createdAt,
      uploadExpiresAtMillis:
          createdAt + const Duration(hours: 24).inMilliseconds,
      replyToMessageId: replyToMessageId,
    );

    return _uploadTaskForOffer(offer);
  }

  FileUploadTask _uploadTaskForOffer(FileTransferSummary offer) {
    return FileUploadTask(
      transfer: offer,
      progress: widget.api.uploadFileTransferWithProgress(
        transferId: offer.transferId,
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      ),
      cancel: () =>
          widget.api.cancelFileTransferUpload(transferId: offer.transferId),
    );
  }

  Future<FileUploadTask> _retryFileTransfer(String transferId) async {
    final transfer = await widget.api.getFileTransfer(transferId: transferId);

    return FileUploadTask(
      transfer: transfer,
      progress: widget.api.uploadFileTransferWithProgress(
        transferId: transferId,
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      ),
      cancel: () => widget.api.cancelFileTransferUpload(transferId: transferId),
    );
  }

  Future<FileDownloadTask> _downloadFileTransfer(String transferId) async {
    final settings = _settingsController ?? AppSettingsScope.of(context);
    final outputDir =
        settings.downloadDirectory ??
        await widget.fileDownloadService.defaultDownloadDirectory();

    return FileDownloadTask(
      progress: widget.api.downloadFileTransferWithProgress(
        transferId: transferId,
        outputDir: outputDir,
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      ),
      cancel: () =>
          widget.api.cancelFileTransferDownload(transferId: transferId),
    );
  }

  Future<void> _scanAutomaticFileDownloads() async {
    if (_isAutomaticFileDownloadScanning) {
      return;
    }

    final identity = _identity;
    final settings = _settingsController;
    if (identity == null ||
        settings == null ||
        !settings.automaticFileDownloads ||
        !_isBootstrapped) {
      return;
    }

    var downloadedAny = false;
    _isAutomaticFileDownloadScanning = true;
    try {
      final candidates = await widget.api.listAutoDownloadFileTransfers(
        localUserId: identity.userId,
        maxTotalSize: settings.maxAutomaticDownloadBytes,
        voiceMaxTotalSize: _automaticVoiceDownloadLimitBytes,
        videoNoteMaxTotalSize: _automaticVideoNoteDownloadLimitBytes,
        limit: _automaticFileDownloadBatchLimit,
      );

      for (final transfer in candidates) {
        downloadedAny =
            await _downloadReadyFileTransferAutomatically(transfer, settings) ||
            downloadedAny;
      }
    } catch (_) {
      // Automatic downloads should not interrupt foreground chat usage.
    } finally {
      _hasCompletedInitialAutomaticFileDownloadScan = true;
      _isAutomaticFileDownloadScanning = false;
    }

    if (!mounted || !downloadedAny) {
      return;
    }

    setState(() => _chatReloadRevision += 1);
  }

  Future<void> _downloadReadyFilesAutomatically(
    Iterable<ChatMessageSummary> messages, [
    AppSettingsController? settings,
  ]) async {
    final effectiveSettings = settings ?? _settingsController;
    if (effectiveSettings == null ||
        !effectiveSettings.automaticFileDownloads) {
      return;
    }

    final transfers = messages
        .map((message) => message.fileTransfer)
        .whereType<FileTransferSummary>()
        .where(
          (transfer) =>
              _canDownloadAutomatically(transfer, effectiveSettings) &&
              !_automaticFileDownloadTransferIds.contains(transfer.transferId),
        )
        .toList(growable: false);
    if (transfers.isEmpty) {
      return;
    }

    var downloadedAny = false;

    for (final transfer in transfers) {
      downloadedAny =
          await _downloadReadyFileTransferAutomatically(
            transfer,
            effectiveSettings,
          ) ||
          downloadedAny;
    }

    if (!mounted || !downloadedAny) {
      return;
    }

    setState(() => _chatReloadRevision += 1);
  }

  bool _canDownloadAutomatically(
    FileTransferSummary transfer,
    AppSettingsController settings,
  ) {
    final maxAutomaticDownloadBytes = _isVideoNoteTransfer(transfer)
        ? _automaticVideoNoteDownloadLimitBytes
        : _isVoiceTransfer(transfer)
        ? _automaticVoiceDownloadLimitBytes
        : settings.maxAutomaticDownloadBytes;
    return transfer.direction == 'incoming' &&
        transfer.status == 'ready' &&
        transfer.totalSize <= maxAutomaticDownloadBytes;
  }

  bool _isVoiceTransfer(FileTransferSummary transfer) {
    return transfer.presentation == 'voice' ||
        transfer.files.any((file) => file.presentation == 'voice');
  }

  bool _isVideoNoteTransfer(FileTransferSummary transfer) {
    return transfer.presentation == 'video_note' ||
        transfer.files.any((file) => file.presentation == 'video_note');
  }

  Future<bool> _downloadReadyFileTransferAutomatically(
    FileTransferSummary transfer,
    AppSettingsController settings,
  ) async {
    if (!_canDownloadAutomatically(transfer, settings) ||
        _automaticFileDownloadTransferIds.contains(transfer.transferId)) {
      return false;
    }

    _automaticFileDownloadTransferIds.add(transfer.transferId);
    try {
      final outputDir =
          settings.downloadDirectory ??
          await widget.fileDownloadService.defaultDownloadDirectory();
      await widget.api.downloadFileTransfer(
        transferId: transfer.transferId,
        outputDir: outputDir,
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );
      return true;
    } catch (_) {
      // Automatic downloads should not interrupt foreground chat usage.
      return false;
    }
  }

  Future<void> _openFile(FileItemSummary file) async {
    final localPath = file.localPath;

    if (localPath == null || localPath.isEmpty) {
      throw StateError('file is not stored locally');
    }

    await widget.fileOpenService.openFile(localPath, mimeType: file.mimeType);
  }

  Future<String?> _saveFileAs(FileItemSummary file) async {
    final localPath = file.localPath;

    if (localPath == null || localPath.isEmpty) {
      throw StateError('file is not stored locally');
    }

    return widget.fileDownloadService.saveFileAs(
      sourcePath: localPath,
      suggestedName: file.fileName,
      mimeType: file.mimeType,
    );
  }

  Future<void> _showFileInFolder(FileItemSummary file) async {
    final localPath = file.localPath;

    if (localPath == null || localPath.isEmpty) {
      throw StateError('file is not stored locally');
    }

    await widget.fileDownloadService.showFileInFolder(localPath);
  }

  Future<void> _logout() async {
    _stopMailboxSync();
    _stopRelayRefresh();
    _cancelStatusTimer();
    await widget.foregroundMailboxService.stop();
    _foregroundMailboxServiceRunning = false;
    await widget.api.resetIdentity();
    final settings = _settingsController;

    try {
      await widget.quickUnlockService.deletePassphrase();
    } catch (_) {
      // Logout must continue after the local vault is removed.
    }
    await _deleteBackgroundUnlockPassphraseBestEffort();

    if (settings != null &&
        (settings.quickUnlockEnabled || settings.quickUnlockPromptDismissed)) {
      try {
        await settings.resetQuickUnlock();
      } catch (_) {
        // Quick unlock settings cleanup is best-effort during logout.
      }
    }

    if (!mounted) {
      return;
    }

    setState(() {
      _identity = null;
      _startupStateOverride = const ClientStartupState(hasIdentityVault: false);
      _bootstrapState = const BootstrapState(relayCount: 0, contactCount: 0);
      _contacts = const [];
      _relays = const [];
      _nodes = const [];
      _networkState = const NetworkStateSummary(state: 'no_available_path');
      _selectedImportBundle = null;
      _selectedImportBackupBytes = null;
      _pendingCreatedExportBundle = null;
      _notificationTarget = null;
      _activeContactUserId = null;
      _coveringRouteDepth = 0;
      _foregroundMailboxServiceRunning = false;
      _isAutomaticFileDownloadScanning = false;
      _hasCompletedInitialAutomaticFileDownloadScan = false;
      _automaticFileDownloadTransferIds.clear();
      _status = context.t.identityRemoved;
      _error = null;
    });
    _onlinePresenceController.setActiveContact(null);
  }

  Future<void> _setIdentity(
    ClientIdentitySummary identity, {
    String? pendingCreatedExportBundle,
  }) async {
    await _refreshNetworkState();

    if (!mounted) {
      return;
    }

    setState(() {
      _identity = identity;
      _pendingCreatedExportBundle = pendingCreatedExportBundle;
      _selectedImportBundle = null;
      _selectedImportBackupBytes = null;
      _isAutomaticFileDownloadScanning = false;
      _hasCompletedInitialAutomaticFileDownloadScan = false;
      _automaticFileDownloadTransferIds.clear();
      _error = null;
    });
    unawaited(widget.notificationService.requestPermissions());
    unawaited(_applyForegroundMailboxSetting());
    _startMailboxSync();
    _startRelayRefresh();
    unawaited(_maybeOpenPendingSystemShare());
  }

  Future<void> _refreshNetworkState() async {
    final bootstrapState = await widget.api.bootstrapState();
    final contacts = await widget.api.listContacts();
    final relays = await widget.api.listRelays();
    final nodes = await widget.api.listNodes();
    final networkState = await widget.api.networkState(
      nowMillis: DateTime.now().millisecondsSinceEpoch,
    );

    if (!mounted) {
      return;
    }

    setState(() {
      _bootstrapState = bootstrapState;
      _contacts = contacts;
      _relays = relays;
      _nodes = nodes;
      _networkState = networkState;
    });
    unawaited(_applyForegroundMailboxSetting());
    unawaited(_maybeOpenPendingSystemShare());
  }

  void _startMailboxSync() {
    if (_identity == null ||
        _pendingCreatedExportBundle != null ||
        !_isBootstrapped ||
        _mailboxSyncCoordinator.isRunning) {
      return;
    }

    _mailboxSyncCoordinator.start();
    unawaited(_applyForegroundMailboxSetting());
  }

  void _startRelayRefresh() {
    if (_identity == null ||
        _pendingCreatedExportBundle != null ||
        _relays.isEmpty ||
        _relayRefreshTimer != null) {
      return;
    }

    _relayRefreshTimer = Timer.periodic(_relayRefreshInterval, (_) {
      unawaited(_refreshRelaysInBackground());
    });
  }

  void _stopMailboxSync() {
    _mailboxSyncCoordinator.stop();
    _isMailboxSyncing = false;
    _pendingMailboxSync = false;
    _pendingMailboxSyncRefreshActiveChat = false;
  }

  void _stopRelayRefresh() {
    _relayRefreshTimer?.cancel();
    _relayRefreshTimer = null;
    _isRelayRefreshing = false;
  }

  void _handleSettingsChanged() {
    unawaited(_applyForegroundMailboxSetting());
    if (_settingsController?.automaticFileDownloads == true) {
      _hasCompletedInitialAutomaticFileDownloadScan = false;
      unawaited(_scanAutomaticFileDownloads());
    }
  }

  Future<void> _applyForegroundMailboxSetting() async {
    if (_isApplyingForegroundMailboxSetting) {
      return;
    }

    final settings = _settingsController;
    if (settings == null) {
      return;
    }

    final shouldRun =
        settings.backgroundConnectionEnabled &&
        widget.foregroundMailboxService.isSupported &&
        _identity != null &&
        _pendingCreatedExportBundle == null &&
        _isBootstrapped;

    _isApplyingForegroundMailboxSetting = true;

    try {
      await widget.foregroundMailboxService.initialize();

      if (shouldRun && !_foregroundMailboxServiceRunning) {
        final databasePath = widget.api.localDatabasePath;
        if (databasePath != null) {
          await widget.foregroundMailboxService.configure(
            databasePath: databasePath,
          );
        }
        await widget.foregroundMailboxService.start();
        _foregroundMailboxServiceRunning = true;
      } else if (!shouldRun) {
        final wasRunning = _foregroundMailboxServiceRunning;
        await widget.foregroundMailboxService.stop();
        _foregroundMailboxServiceRunning = false;
        if (wasRunning || !settings.backgroundConnectionEnabled) {
          await _deleteBackgroundUnlockPassphraseBestEffort();
        }
      }
    } catch (error) {
      _foregroundMailboxServiceRunning = false;
      if (settings.backgroundConnectionEnabled) {
        await settings.setBackgroundConnectionEnabled(false);
      }

      if (mounted) {
        setState(() {
          _error = context.t.backgroundConnectionFailed(
            error: error.toString(),
          );
        });
      }
    } finally {
      _isApplyingForegroundMailboxSetting = false;
    }
  }

  Future<void> _refreshRelaysInBackground() async {
    if (_isRelayRefreshing || _identity == null || _relays.isEmpty) {
      return;
    }

    _isRelayRefreshing = true;

    try {
      await widget.api.refreshRelays(
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );
      await _refreshNetworkState();
    } catch (_) {
      // Background refresh should not interrupt chat usage.
    } finally {
      _isRelayRefreshing = false;
    }
  }

  void _showStatus(
    String status, {
    bool transient = false,
    bool clearError = false,
  }) {
    _cancelStatusTimer();

    if (!mounted) {
      return;
    }

    setState(() {
      _status = status;
      if (clearError) {
        _error = null;
      }
    });

    if (!transient) {
      return;
    }

    _statusTimer = Timer(const Duration(seconds: 3), () {
      if (!mounted || _status != status) {
        return;
      }

      setState(() => _status = null);
      _statusTimer = null;
    });
  }

  void _cancelStatusTimer() {
    _statusTimer?.cancel();
    _statusTimer = null;
  }

  Future<void> _syncMailbox({bool refreshActiveChat = true}) async {
    if (_identity == null || !_isBootstrapped) {
      return;
    }

    if (_isMailboxSyncing) {
      _pendingMailboxSync = true;
      if (refreshActiveChat) {
        _pendingMailboxSyncRefreshActiveChat = true;
      }
      return;
    }

    final previousContacts = _contacts;
    _isMailboxSyncing = true;

    try {
      final summary = await widget.api.syncMailbox(
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );
      _logCallDiagnostics('mailbox', 'sync_completed', {
        'receivedMessages': summary.receivedMessages,
        'joinAcks': summary.joinAcks,
        'acknowledgedMessages': summary.acknowledgedMessages,
        'callApplicationCount': summary.callSignalApplications.length,
        'callSignalCount': summary.callSignalApplications.fold<int>(
          0,
          (count, application) => count + application.signals.length,
        ),
      });
      await _refreshNetworkState();
      await _dispatchCallSignalApplications(summary.callSignalApplications);
      if (refreshActiveChat &&
          _mailboxSyncMayChangeActiveChat(summary) &&
          mounted) {
        setState(() => _chatReloadRevision += 1);
      }
      if (summary.receivedMessages > 0 ||
          !_hasCompletedInitialAutomaticFileDownloadScan) {
        unawaited(_scanAutomaticFileDownloads());
      }

      if (summary.receivedMessages > 0) {
        unawaited(_showMessageNotifications(previousContacts, _contacts));
      }
    } catch (_) {
      // Background sync is best-effort; selected chats surface explicit errors.
    } finally {
      _isMailboxSyncing = false;
      if (_pendingMailboxSync && mounted && _identity != null && _isBootstrapped) {
        final shouldRefresh = _pendingMailboxSyncRefreshActiveChat;
        _pendingMailboxSync = false;
        _pendingMailboxSyncRefreshActiveChat = false;
        unawaited(_syncMailbox(refreshActiveChat: shouldRefresh));
      }
    }
  }

  Future<void> _dispatchCallSignalApplications(
    List<CallSignalApplySummary> applications,
  ) async {
    if (applications.isEmpty || !mounted) {
      return;
    }

    for (final application in applications) {
      _logCallDiagnostics('mailbox', 'call_signal_application', {
        'callId': application.callId,
        'status': application.status,
        'changed': application.changed,
        'buffered': application.buffered,
        'appliedBufferedEvents': application.appliedBufferedEvents,
        'ignoredReason': application.ignoredReason,
        'signalCount': application.signals.length,
      });
      for (final signal in application.signals) {
        await _dispatchCallSignal(signal);
      }
    }
  }

  Future<void> _dispatchCallSignal(AppliedCallSignalSummary signal) async {
    _logCallDiagnostics('mailbox', 'dispatch_call_signal', {
      'kind': signal.kind,
      'callId': signal.callId,
      'contactUserId': signal.contactUserId,
      'mediaKind': signal.mediaKind,
      'revision': signal.revision,
      'hasDescription': signal.sdp != null,
      'descriptionLength': signal.sdp?.length,
      'hasIce': signal.candidate != null,
      'iceLength': signal.candidate?.length,
    });
    switch (signal.kind) {
      case 'invite':
        _handleAppliedCallInvite(signal);
      case 'offer':
        _handleAppliedCallOffer(signal);
      case 'answer':
        await _handleAppliedCallAnswer(signal);
      case 'ice_candidate':
        await _handleAppliedCallIceCandidate(signal);
      case 'decline':
        await _handleAppliedCallEnded(signal, reason: 'declined');
      case 'hangup':
        await _handleAppliedCallEnded(signal, reason: 'remote_hangup');
    }
  }

  void _handleAppliedCallInvite(AppliedCallSignalSummary signal) {
    final contactUserId = signal.contactUserId;
    final mediaKind = _callMediaKind(signal.mediaKind);
    if (contactUserId == null || mediaKind == null) {
      return;
    }

    final incoming = IncomingCallInvite(
      callId: signal.callId,
      contactUserId: contactUserId,
      mediaKind: mediaKind,
      startedAtMillis:
          signal.startedAtMillis ?? DateTime.now().millisecondsSinceEpoch,
    );

    final existingController = _activeCallController;
    if (existingController != null) {
      existingController.handleIncomingInvite(
        incoming,
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );
      return;
    }

    final adapterFactory = widget.callWebRtcAdapterFactory;
    final contact = _contactByUserId(contactUserId);
    if (adapterFactory == null || contact == null) {
      return;
    }

    final controller = CallController(
      api: widget.api,
      webRtc: adapterFactory(),
      diagnosticsLog: widget.callDiagnosticsLog,
      soundService: _callSoundService,
    );
    controller.handleIncomingInvite(
      incoming,
      nowMillis: DateTime.now().millisecondsSinceEpoch,
    );
    _activeCallController = controller;
    unawaited(
      _openVoiceCall(contact, controller: controller, startOutgoing: false),
    );
  }

  void _handleAppliedCallOffer(AppliedCallSignalSummary signal) {
    final sdp = signal.sdp;
    final revision = signal.revision;
    final controller = _activeControllerForCall(signal.callId);
    if (sdp == null || revision == null || controller == null) {
      return;
    }

    controller.bufferRemoteOffer(
      BufferedCallOffer(callId: signal.callId, sdp: sdp, revision: revision),
    );
  }

  Future<void> _handleAppliedCallAnswer(AppliedCallSignalSummary signal) async {
    final sdp = signal.sdp;
    final controller = _activeControllerForCall(signal.callId);
    if (sdp == null || controller == null) {
      return;
    }

    await controller.applyRemoteAnswer(callId: signal.callId, sdp: sdp);
  }

  Future<void> _handleAppliedCallIceCandidate(
    AppliedCallSignalSummary signal,
  ) async {
    final candidate = signal.candidate;
    final controller = _activeControllerForCall(signal.callId);
    if (candidate == null || controller == null) {
      return;
    }

    await controller.addRemoteCandidate(
      CallIceCandidate(
        callId: signal.callId,
        candidate: candidate,
        sdpMid: signal.sdpMid,
        sdpMLineIndex: signal.sdpMLineIndex,
        revision: signal.revision,
      ),
    );
  }

  Future<void> _handleAppliedCallEnded(
    AppliedCallSignalSummary signal, {
    required String reason,
  }) async {
    final controller = _activeControllerForCall(signal.callId);
    if (controller == null) {
      return;
    }

    await controller.endFromRemote(
      callId: signal.callId,
      endedAtMillis: DateTime.now().millisecondsSinceEpoch,
      reason: reason,
    );
    if (identical(_activeCallController, controller) &&
        _minimizedCallContact != null &&
        !_voiceCallRouteOpen) {
      _clearActiveCallController(controller);
    }
  }

  CallController? _activeControllerForCall(String callId) {
    final controller = _activeCallController;
    if (controller == null || controller.viewModel.callId != callId) {
      return null;
    }

    return controller;
  }

  Future<void> _hangUpMinimizedCall(CallController controller) async {
    try {
      await controller.hangUp(nowMillis: DateTime.now().millisecondsSinceEpoch);
    } catch (_) {
      // Strip hang up is best-effort; cleanup still hides stale minimized UI.
    } finally {
      _clearActiveCallController(controller);
    }
  }

  void _clearActiveCallController(CallController controller) {
    if (!identical(_activeCallController, controller)) {
      return;
    }

    controller.dispose();
    unawaited(_callWakeLockService.dispose().catchError((_) {}));
    _activeCallController = null;
    if (mounted) {
      setState(() {
        _minimizedCallContact = null;
      });
    } else {
      _minimizedCallContact = null;
    }
  }

  ContactSummary? _contactByUserId(String userId) {
    for (final contact in _contacts) {
      if (contact.userId == userId) {
        return contact;
      }
    }

    return null;
  }

  CallMediaKind? _callMediaKind(String? mediaKind) {
    return switch (mediaKind) {
      'audio' => CallMediaKind.audio,
      'audio_video' => CallMediaKind.audioVideo,
      _ => null,
    };
  }

  bool _mailboxSyncMayChangeActiveChat(MailboxSyncSummary summary) {
    return _activeContactUserId != null &&
        (summary.receivedMessages > 0 ||
            summary.joinAcks > 0 ||
            summary.acknowledgedMessages > 0);
  }

  Future<void> _showMessageNotifications(
    List<ContactSummary> previousContacts,
    List<ContactSummary> nextContacts,
  ) async {
    final previousByUserId = {
      for (final contact in previousContacts) contact.userId: contact,
    };

    for (final contact in nextContacts) {
      final previous = previousByUserId[contact.userId];
      final previousUnread = previous?.unreadCount ?? 0;

      final notification = messageNotificationCandidate(
        contact,
        contactLabel: _contactLabel,
        threadSummary: (count) => context.t.newMessages(n: count),
      );

      if (contact.unreadCount <= previousUnread ||
          notification == null ||
          _isNotificationSuppressedFor(contact) ||
          !await widget.notificationDedupeStore.shouldNotify(
            contactUserId: notification.contactUserId,
            messageId: notification.messageId,
          )) {
        continue;
      }

      await widget.notificationService.showMessage(notification);
      await widget.notificationDedupeStore.markNotified(
        contactUserId: notification.contactUserId,
        messageId: notification.messageId,
      );
    }
  }

  bool _isNotificationSuppressedFor(ContactSummary contact) {
    return _canInteractWithActiveChat && _activeContactUserId == contact.userId;
  }

  void _setActiveContact(String? userId) {
    _activeContactUserId = userId;
    _onlinePresenceController.setActiveContact(userId);
    _syncForegroundActivity();

    if (userId != null) {
      unawaited(widget.notificationService.clearMessages(userId));
    }
  }

  void _openNotificationTarget(HognetNotificationTarget target) {
    if (!mounted) {
      return;
    }

    setState(() => _notificationTarget = target);
  }

  void _markNotificationTargetHandled() {
    if (!mounted || _notificationTarget == null) {
      return;
    }

    setState(() => _notificationTarget = null);
  }

  Future<void> _runAction(Future<void> Function() action) async {
    setState(() => _error = null);

    try {
      await action();
    } catch (error) {
      if (!mounted) {
        return;
      }

      setState(() => _error = error.toString());
    }
  }

  @override
  Widget build(BuildContext context) {
    return FutureBuilder<_InitialLoad>(
      future: _initialLoad,
      builder: (context, snapshot) {
        final data = snapshot.data;

        if (data == null) {
          return const HognetAppFrame(
            child: Center(child: CircularProgressIndicator()),
          );
        }

        final identity = _identity;
        final startupState = _startupStateOverride ?? data.startupState;
        final settings = _settingsController ?? AppSettingsScope.of(context);
        final quickUnlockAvailable =
            startupState.hasIdentityVault &&
            data.quickUnlockAvailability.supported;
        final quickUnlockEnabled =
            quickUnlockAvailable &&
            data.hasQuickUnlockPassphrase &&
            settings.quickUnlockEnabled;

        if (identity == null) {
          return _buildFramed(
            footer: 'Rust SDK ${data.version}',
            child: IdentityGateScreen(
              hasIdentityVault: startupState.hasIdentityVault,
              hasSelectedImportFile: _selectedImportBundle != null,
              hasSelectedImportBackup: _selectedImportBackupBytes != null,
              quickUnlockAvailable: quickUnlockAvailable,
              quickUnlockEnabled: quickUnlockEnabled,
              onCreateIdentity: _createIdentity,
              onChooseImportFile: _chooseImportFile,
              onChooseBackupFile: _chooseImportBackupFile,
              onImportIdentity: _importIdentity,
              onUnlockIdentity: _unlockIdentity,
              onQuickUnlock: _quickUnlockIdentity,
            ),
          );
        }

        if (_pendingCreatedExportBundle != null) {
          return _buildFramed(
            footer: 'Rust SDK ${data.version}',
            child: PostCreateExportScreen(
              identity: identity,
              onSaveExport: _saveCreatedExport,
              onSkip: _skipCreatedExport,
            ),
          );
        }

        if (!_isBootstrapped) {
          return _buildFramed(
            footer: 'Rust SDK ${data.version}',
            child: BootstrapScreen(
              identity: identity,
              onAcceptInvite: _acceptInvite,
              onAddNode: _addNode,
            ),
          );
        }

        return _buildMainShell(identity);
      },
    );
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _onlinePresenceController.dispose();
    _activeCallController?.dispose();
    _activeCallController = null;
    _minimizedCallContact = null;
    unawaited(_callSoundService.dispose().catchError((_) {}));
    unawaited(_callWakeLockService.dispose().catchError((_) {}));
    _settingsController?.removeListener(_handleSettingsChanged);
    unawaited(_systemShareSubscription?.cancel());
    _systemShareUploadTracker.dispose();
    // ClientSession owns the share service for the same lifecycle as other
    // injected platform services passed through HognetApp.
    unawaited(widget.androidShareIntentService.dispose());
    widget.foregroundMailboxService.setSyncRequestHandler(null);
    widget.foregroundMailboxService.dispose();
    _mailboxSyncCoordinator.dispose();
    _stopRelayRefresh();
    _cancelStatusTimer();
    super.dispose();
  }

  Widget _buildMainShell(ClientIdentitySummary identity) {
    final minimizedCallStrip = _buildMinimizedCallStrip();

    return Stack(
      children: [
        Column(
          children: [
            ?minimizedCallStrip,
            Expanded(
              child: MainShellScreen(
                identity: identity,
                contacts: _contacts,
                relays: _relays,
                networkState: _networkState,
                onLoadChatMessages: _listChatMessagePage,
                onLoadChatMessagesByIds: _listChatMessagesByIds,
                onMarkConversationRead: _markConversationRead,
                canMarkConversationRead: _canInteractWithActiveChat,
                onSearchChatMessages: _searchChatMessages,
                onSearchAllMessages: _searchAllChatMessages,
                onLoadChatMessageWindow: _loadChatMessageWindow,
                onLoadChatMessageWindowById: _loadChatMessageWindowById,
                onLoadCallHistory: _listCallHistory,
                onSendChatMessage: _saveLocalChatMessage,
                onForwardChatMessage: _forwardMessage,
                onEditChatMessageText: _editChatMessageText,
                onEditFileOfferCaption: _editFileOfferCaption,
                onFindLastEditableSentMessage: _findLastEditableSentMessage,
                onHideChatMessage: _hideChatMessage,
                onDeleteChatMessageForEveryone: _deleteChatMessageForEveryone,
                onPickAttachments: _pickAttachments,
                onPasteAttachments: _pasteAttachments,
                onSendDroppedAttachments: _sendAttachmentFiles,
                onSendVoiceMessage: _sendVoiceMessage,
                onSendVideoNoteMessage: _sendVideoNoteMessage,
                voiceRecordingService: widget.voiceRecordingService,
                voicePlaybackService: widget.voicePlaybackService,
                videoNotePlaybackService: widget.videoNotePlaybackService,
                videoNoteRecordingService: widget.videoNoteRecordingService,
                onSetMessageReaction: _setMessageReaction,
                onClearMessageReaction: _clearMessageReaction,
                onRetryFileTransfer: _retryFileTransfer,
                onDownloadFileTransfer: _downloadFileTransfer,
                onSaveFile: _saveFileAs,
                onShowFileInFolder: _showFileInFolder,
                onOpenFile: _openFile,
                onRetryChatMessage: _retryChatMessage,
                onOpenSettings: _openSettings,
                onOpenIdentitySettings: _openIdentitySettings,
                onOpenInvite: _openInviteShare,
                onOpenAddContact: _openAddContact,
                onOpenContactDetails: _openContactDetails,
                onStartVoiceCall: widget.callWebRtcAdapterFactory == null
                    ? null
                    : _openVoiceCall,
                onShareContactInChat: _shareContactInChat,
                chatReloadRevision: _chatReloadRevision,
                isMailboxPushActive: () => _mailboxSyncCoordinator.isPushActive,
                onActiveContactChanged: _setActiveContact,
                notificationTarget: _notificationTarget,
                onNotificationTargetHandled: _markNotificationTargetHandled,
                onPreviewContactCode: _previewContactCode,
                onAddContactCode: (code) async {
                  await _addContactCode(code);
                },
                canShowFileInFolder:
                    widget.fileDownloadService.supportsShowInFolder,
              ),
            ),
          ],
        ),
        if (_status case final status?) _FloatingMessage(status: status),
        if (_error case final error?) _FloatingMessage(error: error),
      ],
    );
  }

  Widget? _buildMinimizedCallStrip() {
    final controller = _activeCallController;
    final contact = _minimizedCallContact;
    if (controller == null || contact == null || _voiceCallRouteOpen) {
      return null;
    }

    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final call = controller.viewModel;
        if (_callStripHiddenFor(call.state)) {
          WidgetsBinding.instance.addPostFrameCallback((_) {
            _clearActiveCallController(controller);
          });
          return const SizedBox.shrink();
        }

        return CallMinimizedStrip(
          contact: contact,
          call: call,
          onRestore: () => unawaited(
            _openVoiceCall(
              contact,
              controller: controller,
              startOutgoing: false,
            ),
          ),
          onHangUp: () => unawaited(_hangUpMinimizedCall(controller)),
        );
      },
    );
  }

  Widget _buildFramed({required Widget child, String? footer}) {
    return HognetAppFrame(
      footer: footer,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          child,
          if (_status case final status?) ...[
            const SizedBox(height: 16),
            StatusMessage(message: status),
          ],
          if (_error case final error?) ...[
            const SizedBox(height: 16),
            ErrorMessage(message: error),
          ],
        ],
      ),
    );
  }
}

String _contactLabel(ContactSummary contact) {
  return contact.displayName.isEmpty ? contact.userId : contact.displayName;
}

bool _callStripHiddenFor(CallUiState state) {
  return switch (state) {
    CallUiState.idle || CallUiState.ended || CallUiState.failed => true,
    CallUiState.incoming ||
    CallUiState.outgoing ||
    CallUiState.connecting ||
    CallUiState.connected ||
    CallUiState.reconnecting => false,
  };
}

class _InitialLoad {
  const _InitialLoad({
    required this.version,
    required this.startupState,
    required this.quickUnlockAvailability,
    required this.hasQuickUnlockPassphrase,
  });

  final String version;
  final ClientStartupState startupState;
  final QuickUnlockAvailability quickUnlockAvailability;
  final bool hasQuickUnlockPassphrase;
}

String _backupFileName(ClientIdentitySummary identity) {
  final safeUserId = identity.userId.replaceAll(
    RegExp(r'[^a-zA-Z0-9_-]+'),
    '-',
  );

  return 'hognet-backup-$safeUserId.hognet-backup';
}

class _FloatingMessage extends StatelessWidget {
  const _FloatingMessage({this.status, this.error});

  final String? status;
  final String? error;

  @override
  Widget build(BuildContext context) {
    final message = status ?? error;

    if (message == null) {
      return const SizedBox.shrink();
    }

    return Positioned(
      left: 16,
      right: 16,
      bottom: 16,
      child: IgnorePointer(
        child: Material(
          elevation: 4,
          borderRadius: BorderRadius.circular(8),
          child: error == null
              ? StatusMessage(message: message)
              : ErrorMessage(message: message),
        ),
      ),
    );
  }
}
