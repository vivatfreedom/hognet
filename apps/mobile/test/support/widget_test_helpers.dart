import 'dart:convert';
import 'dart:io';

// ignore: depend_on_referenced_packages
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/main.dart';
import 'package:hognet_mobile/src/android_share_intent_service.dart';
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/attachment_file_service.dart';
import 'package:hognet_mobile/src/avatar_image_service.dart';
import 'package:hognet_mobile/src/background/foreground_mailbox_service.dart';
import 'package:hognet_mobile/src/calls/call_diagnostics_log.dart';
import 'package:hognet_mobile/src/calls/call_webrtc_adapter.dart';
import 'package:hognet_mobile/src/clipboard_attachment_service.dart';
import 'package:hognet_mobile/src/desktop_tray_lifecycle_service.dart';
import 'package:hognet_mobile/src/file_download_service.dart';
import 'package:hognet_mobile/src/file_open_service.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/identity_file_service.dart';
import 'package:hognet_mobile/src/notifications/hognet_notification_service.dart';
import 'package:hognet_mobile/src/notifications/message_notification_dedupe_store.dart';
import 'package:hognet_mobile/src/security/background_unlock_service.dart';
import 'package:hognet_mobile/src/security/quick_unlock_service.dart';
import 'package:hognet_mobile/src/voice/voice_playback_service.dart';
import 'package:hognet_mobile/src/voice/voice_recording_service.dart';
// ignore: depend_on_referenced_packages

import 'fake_hognet_api.dart';
import 'fake_quick_unlock.dart';

Future<void> unlock(WidgetTester tester) async {
  await tester.enterText(
    find.byKey(const Key('unlock-passphrase')),
    'correct horse battery staple',
  );
  await tester.pump();
  await tester.tap(find.byKey(const Key('unlock-identity')));
  await tester.pumpAndSettle();
}

Finder identitySettingsScrollable() {
  return find
      .descendant(
        of: find.byKey(const Key('identity-settings-list')),
        matching: find.byType(Scrollable),
      )
      .first;
}

Future<void> openFriendChat(
  WidgetTester tester,
  FakeHognetApi api, {
  AppSettingsStore? settingsStore,
}) async {
  await tester.pumpWidget(buildTestApp(api: api, settingsStore: settingsStore));
  await tester.pumpAndSettle();
  await unlock(tester);
  await tester.tap(find.text('Friend').first);
  await tester.pumpAndSettle();
}

bool unlockPassphraseHasFocus(WidgetTester tester) {
  final editableText = tester.widget<EditableText>(
    find.descendant(
      of: find.byKey(const Key('unlock-passphrase')),
      matching: find.byType(EditableText),
    ),
  );

  return editableText.focusNode.hasFocus;
}

bool chatComposerHasFocus(WidgetTester tester) {
  final editableText = tester.widget<EditableText>(
    find.descendant(
      of: find.byKey(const Key('chat-composer-field')),
      matching: find.byType(EditableText),
    ),
  );

  return editableText.focusNode.hasFocus;
}

double chatSidebarPaneWidth(WidgetTester tester) {
  return tester.getSize(find.byKey(const Key('chat-sidebar-pane'))).width;
}

Future<void> addRelayFromBootstrap(WidgetTester tester) async {
  await tester.enterText(
    find.byKey(const Key('bootstrap-node-endpoint')),
    'https://node.example.com',
  );
  await tester.pump();
  await tester.tap(find.byKey(const Key('bootstrap-add-own-node')));
  await tester.pumpAndSettle();
}

Future<void> openSinglePhotoViewer(WidgetTester tester) async {
  await openPhotoViewerWithFiles(tester, ['dismiss.png']);
}

Future<void> openPhotoViewerWithFiles(
  WidgetTester tester,
  List<String> fileNames,
) async {
  final files = [
    for (final fileName in fileNames)
      FileItemSummary(
        fileId: 'file:${fileName.split('.').first}',
        fileName: fileName,
        mimeType: 'image/png',
        presentation: 'image',
        size: 2048,
        localPath: writeTestPng(fileName),
        status: 'stored_local',
      ),
  ];
  final transfer = FileTransferSummary(
    transferId: 'transfer:dismiss-photo',
    messageId: 'message:dismiss-photo',
    contactUserId: 'user:friend',
    direction: 'incoming',
    status: 'stored_local',
    presentation: 'image',
    totalSize: 2048,
    createdAtMillis: 50,
    readyAtMillis: 60,
    expiresAtMillis: 4000000000000,
    files: files,
  );
  final api = FakeHognetApi(hasIdentityVault: true)
    ..seedBootstrap(
      contacts: const [
        ContactSummary(
          userId: 'user:friend',
          displayName: 'Friend',
          publicKey: [1, 2, 3],
          encryptionPublicKey: [4, 5, 6],
        ),
      ],
      relays: const [
        RelaySummary(
          relayId: 'relay:seed',
          endpointCount: 1,
          endpoints: ['https://relay.seed'],
          capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
          expiresAtMillis: 4000000000000,
        ),
      ],
      messages: [
        ChatMessageSummary(
          messageId: 'message:dismiss-photo',
          senderUserId: 'user:friend',
          recipientUserId: 'user:fake',
          text: 'File: ${fileNames.join(', ')}',
          createdAtMillis: 50,
          isOutgoing: false,
          fileTransfer: transfer,
        ),
      ],
    );

  await tester.pumpWidget(buildTestApp(api: api));
  await tester.pumpAndSettle();
  await unlock(tester);
  await tester.tap(find.text('Friend').first);
  await tester.pumpAndSettle();
  await tester.tap(find.byKey(Key('photo-thumbnail-${files.first.fileId}')));
  await tester.pumpAndSettle();

  expect(find.byKey(const Key('photo-viewer')), findsOneWidget);
}

String writeTestPng(String fileName) {
  final directory = Directory.systemTemp.createTempSync('hognet-image-test-');
  addTearDown(() => directory.deleteSync(recursive: true));
  final file = File('${directory.path}/$fileName');
  file.writeAsBytesSync(
    base64Decode(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/p9sAAAAASUVORK5CYII=',
    ),
  );

  return file.path;
}

Future<void> withTargetPlatform(
  TargetPlatform platform,
  Future<void> Function() body,
) async {
  final previous = debugDefaultTargetPlatformOverride;
  debugDefaultTargetPlatformOverride = platform;
  try {
    await body();
  } finally {
    debugDefaultTargetPlatformOverride = previous;
  }
}

var shareIntentTestChannelCount = 0;

MethodChannel shareIntentTestChannel(String suffix) {
  shareIntentTestChannelCount += 1;
  return MethodChannel(
    'hognet/share_intent_test/$suffix/$shareIntentTestChannelCount',
  );
}

Future<void> sendShareReceived(
  WidgetTester tester,
  MethodChannel channel,
  Object? arguments,
) async {
  final response = TestDefaultBinaryMessengerBinding
      .instance
      .defaultBinaryMessenger
      .handlePlatformMessage(
        channel.name,
        channel.codec.encodeMethodCall(MethodCall('shareReceived', arguments)),
        (_) {},
      );
  await tester.pump();
  await response;
}

class ClipboardSpy {
  String? text;

  void install() {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, (call) async {
          switch (call.method) {
            case 'Clipboard.setData':
              text =
                  (call.arguments as Map<dynamic, dynamic>)['text'] as String?;
              return null;
            case 'Clipboard.getData':
              return {'text': text};
          }

          return null;
        });
    addTearDown(() {
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(SystemChannels.platform, null);
    });
  }
}

void setSurfaceSize(WidgetTester tester, Size size) {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = size;

  addTearDown(() {
    tester.view.resetPhysicalSize();
    tester.view.resetDevicePixelRatio();
  });
}

class FailingAppSettingsStore implements AppSettingsStore {
  FailingAppSettingsStore([this.snapshot = const AppSettingsSnapshot()]);

  final AppSettingsSnapshot snapshot;
  int saveCount = 0;

  @override
  Future<AppSettingsSnapshot> load() async => snapshot;

  @override
  Future<void> save(AppSettingsSnapshot snapshot) async {
    saveCount += 1;
    throw StateError('settings save failed');
  }
}

class FakeDesktopWindowLifecycleService
    implements DesktopWindowLifecycleService {
  AppSettingsController? settings;
  var initializeCount = 0;
  var disposeCount = 0;

  @override
  Future<void> initialize(AppSettingsController settings) async {
    initializeCount += 1;
    this.settings = settings;
  }

  @override
  Future<void> dispose() async {
    disposeCount += 1;
  }
}

HognetApp buildTestApp({
  required HognetApi api,
  IdentityFileService? fileService,
  AvatarImageService? avatarImageService,
  AttachmentFileService? attachmentFileService,
  ClipboardAttachmentService? clipboardAttachmentService,
  FileDownloadService? fileDownloadService,
  FileOpenService? fileOpenService,
  AppSettingsStore? settingsStore,
  HognetNotificationService? notificationService,
  MessageNotificationDedupeStore? notificationDedupeStore,
  ForegroundMailboxService? foregroundMailboxService,
  BackgroundUnlockService? backgroundUnlockService,
  QuickUnlockService? quickUnlockService,
  AndroidShareIntentService? androidShareIntentService,
  DesktopWindowLifecycleService? desktopWindowLifecycleService,
  VoiceRecordingService? voiceRecordingService,
  VoicePlaybackService? voicePlaybackService,
  CallDiagnosticsLog? callDiagnosticsLog,
  CallWebRtcAdapterFactory? callWebRtcAdapterFactory,
}) {
  return HognetApp(
    api: api,
    fileService: fileService,
    avatarImageService: avatarImageService,
    attachmentFileService: attachmentFileService,
    clipboardAttachmentService: clipboardAttachmentService,
    fileDownloadService: fileDownloadService,
    fileOpenService: fileOpenService,
    settingsStore: settingsStore,
    notificationService: notificationService,
    notificationDedupeStore:
        notificationDedupeStore ?? MemoryMessageNotificationDedupeStore(),
    foregroundMailboxService: foregroundMailboxService,
    backgroundUnlockService:
        backgroundUnlockService ??
        MemoryBackgroundUnlockService(supported: false),
    quickUnlockService:
        quickUnlockService ?? FakeQuickUnlockService(supported: false),
    androidShareIntentService: androidShareIntentService,
    desktopWindowLifecycleService:
        desktopWindowLifecycleService ??
        const DisabledDesktopWindowLifecycleService(),
    voiceRecordingService: voiceRecordingService,
    voicePlaybackService: voicePlaybackService,
    callDiagnosticsLog: callDiagnosticsLog,
    callWebRtcAdapterFactory: callWebRtcAdapterFactory,
  );
}
