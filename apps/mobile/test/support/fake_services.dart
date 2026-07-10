import 'dart:async';

// ignore: depend_on_referenced_packages
import 'package:hognet_mobile/src/android_share_intent_service.dart';
import 'package:hognet_mobile/src/attachment_file_service.dart';
import 'package:hognet_mobile/src/avatar_image_service.dart';
import 'package:hognet_mobile/src/background/foreground_mailbox_service.dart';
import 'package:hognet_mobile/src/clipboard_attachment_service.dart';
import 'package:hognet_mobile/src/file_download_service.dart';
import 'package:hognet_mobile/src/file_open_service.dart';
import 'package:hognet_mobile/src/identity_file_service.dart';
import 'package:hognet_mobile/src/notifications/hognet_notification_service.dart';
import 'package:hognet_mobile/src/voice/voice_playback_service.dart';
import 'package:hognet_mobile/src/voice/voice_recording_service.dart';
// ignore: depend_on_referenced_packages

class FakeIdentityFileService implements IdentityFileService {
  FakeIdentityFileService({this.bundleToOpen, this.backupBytesToOpen});

  final String? bundleToOpen;
  final List<int>? backupBytesToOpen;
  String? savedBundle;
  String? savedSuggestedName;
  List<int>? savedBackupBytes;
  String? savedBackupSuggestedName;

  @override
  Future<String?> openIdentityBundle() async => bundleToOpen;

  @override
  Future<List<int>?> openBackupBytes() async => backupBytesToOpen;

  @override
  Future<String?> saveIdentityBundle({
    required String suggestedName,
    required String bundleJson,
  }) async {
    savedSuggestedName = suggestedName;
    savedBundle = bundleJson;
    return '/tmp/$suggestedName';
  }

  @override
  Future<String?> saveBackupBytes({
    required String suggestedName,
    required List<int> bytes,
  }) async {
    savedBackupSuggestedName = suggestedName;
    savedBackupBytes = List.of(bytes);
    return '/tmp/$suggestedName';
  }
}

class FakeAttachmentFileService implements AttachmentFileService {
  FakeAttachmentFileService({this.files = const []});

  final List<PickedAttachment> files;
  AttachmentPickKind? pickedKind;

  @override
  Future<List<PickedAttachment>> pickAttachments(
    AttachmentPickKind kind,
  ) async {
    pickedKind = kind;
    return files;
  }
}

class FakeAvatarImageService implements AvatarImageService {
  FakeAvatarImageService({this.avatar});

  final PickedAvatarImage? avatar;
  int pickCount = 0;

  @override
  Future<PickedAvatarImage?> pickAvatar() async {
    pickCount += 1;
    return avatar;
  }
}

class FakeClipboardAttachmentService implements ClipboardAttachmentService {
  FakeClipboardAttachmentService({this.files = const []});

  List<PickedAttachment> files;
  int pasteCount = 0;
  String? lastOutputDirectory;

  @override
  Future<List<PickedAttachment>> pasteAttachments({
    String? outputDirectory,
  }) async {
    pasteCount += 1;
    lastOutputDirectory = outputDirectory;
    return files;
  }
}

class FakeVoiceRecordingService implements VoiceRecordingService {
  FakeVoiceRecordingService({
    required this.available,
    required this.recorded,
    this.session,
  });

  final bool available;
  final RecordedVoiceMessage? recorded;
  final VoiceRecordingSession? session;

  @override
  Future<bool> isAvailable() async => available;

  @override
  Future<VoiceRecordingSession> start() async {
    return session ?? FakeVoiceRecordingSession(recorded);
  }
}

class ThrowingVoiceRecordingService implements VoiceRecordingService {
  @override
  Future<bool> isAvailable() async => true;

  @override
  Future<VoiceRecordingSession> start() {
    throw StateError('record start failed');
  }
}

class FakeVoiceRecordingSession implements VoiceRecordingSession {
  FakeVoiceRecordingSession(this.recorded);

  final RecordedVoiceMessage? recorded;

  @override
  Stream<int> get elapsedMillis => const Stream<int>.empty();

  @override
  Stream<List<int>> get liveWaveform => const Stream<List<int>>.empty();

  @override
  Future<void> cancel() async {}

  @override
  Future<RecordedVoiceMessage?> stop() async => recorded;
}

class DeferredVoiceRecordingService implements VoiceRecordingService {
  DeferredVoiceRecordingService({this.recorded});

  final RecordedVoiceMessage? recorded;
  final Completer<bool> availability = Completer<bool>();

  @override
  Future<bool> isAvailable() async => availability.future;

  @override
  Future<VoiceRecordingSession> start() async {
    return FakeVoiceRecordingSession(recorded);
  }
}

class DeferredStartVoiceRecordingService implements VoiceRecordingService {
  DeferredStartVoiceRecordingService({required this.session});

  final TrackingVoiceRecordingSession session;
  final Completer<VoiceRecordingSession> startCompleter =
      Completer<VoiceRecordingSession>();
  var startCount = 0;

  @override
  Future<bool> isAvailable() async => true;

  @override
  Future<VoiceRecordingSession> start() async {
    startCount += 1;
    if (startCount > 1) {
      return Completer<VoiceRecordingSession>().future;
    }
    return startCompleter.future;
  }
}

class TrackingVoiceRecordingSession implements VoiceRecordingSession {
  TrackingVoiceRecordingSession({this.recorded});

  final RecordedVoiceMessage? recorded;
  var cancelCount = 0;
  var stopCount = 0;

  @override
  Stream<int> get elapsedMillis => const Stream<int>.empty();

  @override
  Stream<List<int>> get liveWaveform => const Stream<List<int>>.empty();

  @override
  Future<void> cancel() async {
    cancelCount += 1;
  }

  @override
  Future<RecordedVoiceMessage?> stop() async {
    stopCount += 1;
    return recorded;
  }
}

class BlockingCancelVoiceRecordingSession implements VoiceRecordingSession {
  final cancelCompleter = Completer<void>();
  var cancelCount = 0;

  @override
  Stream<int> get elapsedMillis => const Stream<int>.empty();

  @override
  Stream<List<int>> get liveWaveform => const Stream<List<int>>.empty();

  @override
  Future<void> cancel() {
    cancelCount += 1;
    return cancelCompleter.future;
  }

  @override
  Future<RecordedVoiceMessage?> stop() async => null;
}

class FakeVoicePlaybackService implements VoicePlaybackService {
  FakeVoicePlaybackHandle handle = FakeVoicePlaybackHandle();
  final List<FakeVoicePlaybackHandle> handles = [];
  final List<String> openedPaths = [];
  Object? nextPlayError;
  Object? nextSetSpeedError;

  String? get openedPath => openedPaths.isEmpty ? null : openedPaths.last;

  @override
  Future<bool> isAvailable() async => true;

  @override
  Future<VoicePlaybackHandle> open(String path) async {
    openedPaths.add(path);
    handle = FakeVoicePlaybackHandle(
      playError: nextPlayError,
      setSpeedError: nextSetSpeedError,
    );
    nextPlayError = null;
    nextSetSpeedError = null;
    handles.add(handle);
    return handle;
  }
}

class FakeVoicePlaybackHandle implements VoicePlaybackHandle {
  FakeVoicePlaybackHandle({this.playError, this.setSpeedError});

  final _positionController = StreamController<Duration>.broadcast();
  final _playingController = StreamController<bool>.broadcast();
  final _completedController = StreamController<void>.broadcast();
  Object? playError;
  Object? setSpeedError;
  var playCount = 0;
  var pauseCount = 0;
  var stopCount = 0;
  var disposeCount = 0;
  Duration? seekPosition;
  double? speed;

  @override
  Stream<Duration> get position => _positionController.stream;

  @override
  Stream<bool> get playing => _playingController.stream;

  @override
  Stream<void> get completed => _completedController.stream;

  @override
  Future<void> play() async {
    playCount += 1;
    final error = playError;
    if (error != null) {
      throw error;
    }
    _playingController.add(true);
  }

  @override
  Future<void> pause() async {
    pauseCount += 1;
    _playingController.add(false);
  }

  @override
  Future<void> stop() async {
    stopCount += 1;
    _playingController.add(false);
  }

  @override
  Future<void> seek(Duration position) async {
    seekPosition = position;
    _positionController.add(position);
  }

  @override
  Future<void> setSpeed(double speed) async {
    final error = setSpeedError;
    if (error != null) {
      throw error;
    }
    this.speed = speed;
  }

  @override
  Future<void> dispose() async {
    disposeCount += 1;
    await _positionController.close();
    await _playingController.close();
    await _completedController.close();
  }

  void complete() {
    _completedController.add(null);
  }
}

class FakeFileOpenService implements FileOpenService {
  String? openedPath;
  String? openedMimeType;

  @override
  Future<void> openFile(String path, {String? mimeType}) async {
    openedPath = path;
    openedMimeType = mimeType;
  }
}

class FakeFileDownloadService implements FileDownloadService {
  FakeFileDownloadService({
    this.directory = '/tmp/hognet-downloads',
    this.chosenDirectory,
  });

  final String directory;
  final String? chosenDirectory;
  String? savedSourcePath;
  String? savedSuggestedName;
  String? savedMimeType;
  String? shownInFolderPath;

  @override
  bool get supportsShowInFolder => true;

  @override
  Future<String> defaultDownloadDirectory() async => directory;

  @override
  Future<String?> chooseDownloadDirectory() async => chosenDirectory;

  @override
  Future<String?> saveFileAs({
    required String sourcePath,
    required String suggestedName,
    required String mimeType,
  }) async {
    savedSourcePath = sourcePath;
    savedSuggestedName = suggestedName;
    savedMimeType = mimeType;

    return '$directory/$suggestedName';
  }

  @override
  Future<void> showFileInFolder(String path) async {
    shownInFolderPath = path;
  }
}

class FakeNotificationService implements HognetNotificationService {
  var initialized = false;
  NotificationTapHandler? _onTap;
  final shownMessages = <HognetMessageNotification>[];
  final clearedContactUserIds = <String>[];

  @override
  Future<void> initialize({required NotificationTapHandler onTap}) async {
    initialized = true;
    _onTap = onTap;
  }

  @override
  Future<void> requestPermissions() async {}

  @override
  Future<void> showMessage(HognetMessageNotification notification) async {
    shownMessages.add(notification);
  }

  @override
  Future<void> clearMessages(String contactUserId) async {
    clearedContactUserIds.add(contactUserId);
  }

  void tapLast() {
    final notification = shownMessages.last;
    _onTap?.call(
      HognetNotificationTarget(
        contactUserId: notification.contactUserId,
        messageId: notification.messageId,
      ),
    );
  }
}

class FakeForegroundMailboxService implements ForegroundMailboxService {
  FakeForegroundMailboxService({this.supported = true});

  final bool supported;
  int initializeCount = 0;
  int startCount = 0;
  int stopCount = 0;
  bool running = false;
  String? configuredDatabasePath;
  ForegroundMailboxSyncHandler? _handler;

  @override
  bool get isSupported => supported;

  @override
  void setSyncRequestHandler(ForegroundMailboxSyncHandler? handler) {
    _handler = handler;
  }

  @override
  Future<void> initialize() async {
    initializeCount += 1;
  }

  @override
  Future<void> configure({required String databasePath}) async {
    configuredDatabasePath = databasePath;
  }

  @override
  Future<void> start() async {
    if (running) {
      return;
    }

    running = true;
    startCount += 1;
  }

  @override
  Future<void> stop() async {
    if (!running) {
      return;
    }

    running = false;
    stopCount += 1;
  }

  @override
  void dispose() {}

  Future<void> triggerSyncRequest() async {
    await _handler?.call();
  }
}

class FakeAndroidShareIntentService implements AndroidShareIntentService {
  FakeAndroidShareIntentService({this.initialShare, this.copyError});

  final PendingSystemShare? initialShare;
  final Object? copyError;
  final StreamController<PendingSystemShare> _incoming =
      StreamController<PendingSystemShare>.broadcast();
  final List<SharedContentUri> copiedSharedUris = [];
  final List<int?> copiedMaxBytes = [];

  @override
  Stream<PendingSystemShare> get incomingShares => _incoming.stream;

  @override
  Future<PendingSystemShare?> takeInitialShare() async => initialShare;

  void emit(PendingSystemShare share) {
    _incoming.add(share);
  }

  @override
  Future<PickedAttachment> copySharedUriToAttachment(
    SharedContentUri uri, {
    int? maxBytes,
  }) async {
    if (copyError case final error?) {
      throw error;
    }
    copiedSharedUris.add(uri);
    copiedMaxBytes.add(maxBytes);
    return pickedAttachmentFromSharedFile(
      path: '/tmp/${uri.displayName ?? 'shared-file'}',
      fileName: uri.displayName ?? 'shared-file',
      mimeType: uri.mimeType ?? 'application/octet-stream',
      sizeBytes: uri.sizeBytes,
    );
  }

  @override
  Future<void> dispose() async {
    await _incoming.close();
  }
}
