import 'dart:async';

// ignore: depend_on_referenced_packages
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/attachment_file_service.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/voice/voice_recording_service.dart';
import 'package:hognet_mobile/src/widgets/linkified_text.dart';
// ignore: depend_on_referenced_packages

import 'support/hognet_test_harness.dart';

void main() {
  testWidgets('chat sends local message and renders it', (tester) async {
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
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.enterText(find.byType(TextField).last, 'hello chat');
    await tester.pump();
    await tester.tap(find.byIcon(Icons.send).last);
    await tester.pumpAndSettle();

    expect(api.savedChatSenderUserId, 'user:fake');
    expect(api.savedChatRecipientUserId, 'user:friend');
    expect(api.savedChatText, 'hello chat');
    expect(api.savedChatCreatedAtMillis, isNotNull);
    expect(find.textRange.ofSubstring('hello chat'), findsOneWidget);
  });

  testWidgets('chat shows outgoing text while send is in flight', (
    tester,
  ) async {
    final saveGate = Completer<void>();
    final api = FakeHognetApi(hasIdentityVault: true)
      ..saveChatGate = saveGate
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
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.enterText(find.byType(TextField).last, 'pending hello');
    await tester.pump();
    await tester.tap(find.byKey(const Key('chat-send-button')));
    await tester.pump();

    expect(api.savedChatText, 'pending hello');
    expect(find.textRange.ofSubstring('pending hello'), findsOneWidget);

    await tester.pump(const Duration(seconds: 6));
    await tester.pump();

    expect(find.textRange.ofSubstring('pending hello'), findsOneWidget);

    saveGate.complete();
    await tester.pump();

    expect(find.textRange.ofSubstring('pending hello'), findsOneWidget);

    await tester.pump(const Duration(milliseconds: 250));
    await tester.pumpAndSettle();

    expect(find.textRange.ofSubstring('pending hello'), findsOneWidget);

    await tester.pump(const Duration(seconds: 6));
    await tester.pumpAndSettle();

    expect(find.textRange.ofSubstring('pending hello'), findsOneWidget);
  });

  testWidgets('chat renders links as linkified text', (tester) async {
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:link',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'Open https://example.com',
            createdAtMillis: 50,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(find.byType(LinkifiedText), findsOneWidget);
    expect(find.textRange.ofSubstring('https://example.com'), findsOneWidget);
  });

  testWidgets('chat attachment menu sends selected photo or video', (
    tester,
  ) async {
    final attachments = FakeAttachmentFileService(
      files: const [
        PickedAttachment(
          path: '/tmp/cat.jpg',
          fileName: 'cat.jpg',
          mimeType: 'image/jpeg',
          presentation: 'image',
        ),
      ],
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
      );

    await tester.pumpWidget(
      buildTestApp(api: api, attachmentFileService: attachments),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('chat-attachment-button')));
    await tester.pumpAndSettle();
    expect(
      tester
          .widget<IconButton>(find.byKey(const Key('chat-attachment-button')))
          .tooltip,
      isNull,
    );
    await tester.tap(find.byKey(const Key('chat-attachment-photo-video')));
    await tester.pumpAndSettle();

    expect(attachments.pickedKind, AttachmentPickKind.photoVideo);
    expect(find.byKey(const Key('pending-attachment-0')), findsOneWidget);
    expect(api.createdFileOfferRecipientUserId, isNull);

    await tester.tap(find.byKey(const Key('chat-send-button')));
    await tester.pumpAndSettle();

    expect(api.createdFileOfferRecipientUserId, 'user:friend');
    expect(api.createdFileOfferFiles.single.fileName, 'cat.jpg');
    expect(api.uploadedFileTransferId, 'transfer:1');
    expect(find.byKey(const Key('chat-file-card-message:1')), findsOneWidget);
    expect(find.byKey(const Key('photo-grid-message:1')), findsOneWidget);
    expect(
      find.byKey(const Key('photo-thumbnail-file:cat.jpg')),
      findsOneWidget,
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('pressing voice button sends recorded voice transfer', (
    tester,
  ) async {
    final voiceService = FakeVoiceRecordingService(
      available: true,
      recorded: const RecordedVoiceMessage(
        path: '/tmp/voice-message.m4a',
        fileName: 'voice-message.m4a',
        mimeType: 'audio/mp4',
        sizeBytes: 4096,
        durationMillis: 4200,
        waveform: [0, 128, 255],
      ),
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
        messages: const [],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, voiceRecordingService: voiceService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    final gesture = await tester.startGesture(
      tester.getCenter(find.byKey(const Key('chat-voice-button'))),
    );
    await tester.pump(const Duration(milliseconds: 800));
    await gesture.up();
    await tester.pumpAndSettle();

    expect(api.createdFileOfferFiles.single.presentation, 'voice');
    expect(api.createdFileOfferFiles.single.voice?.durationMillis, 4200);
    expect(api.uploadFileTransferWithProgressCount, 1);

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('voice start failure hides voice button', (tester) async {
    final voiceService = ThrowingVoiceRecordingService();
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
        messages: const [],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, voiceRecordingService: voiceService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('chat-voice-button')), findsOneWidget);

    final gesture = await tester.startGesture(
      tester.getCenter(find.byKey(const Key('chat-voice-button'))),
    );
    await tester.pump();
    await gesture.up();
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('chat-voice-button')), findsNothing);
    expect(find.textContaining('record start failed'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('voice cancel hides recording UI before cleanup completes', (
    tester,
  ) async {
    final session = BlockingCancelVoiceRecordingSession();
    final voiceService = FakeVoiceRecordingService(
      available: true,
      recorded: null,
      session: session,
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
        messages: const [],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, voiceRecordingService: voiceService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    final gesture = await tester.startGesture(
      tester.getCenter(find.byKey(const Key('chat-voice-button'))),
    );
    await tester.pump();

    expect(find.byKey(const Key('voice-recording-strip')), findsOneWidget);

    await gesture.moveBy(const Offset(-112, 0));
    await tester.pump();
    await gesture.up();
    await tester.pump();

    expect(session.cancelCount, 1);
    expect(session.cancelCompleter.isCompleted, isFalse);
    expect(find.byKey(const Key('voice-recording-strip')), findsNothing);

    session.cancelCompleter.complete();
    await tester.pumpAndSettle();
    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets(
    'stale voice capability result is ignored after service changes',
    (tester) async {
      final staleService = DeferredVoiceRecordingService();
      final currentService = FakeVoiceRecordingService(
        available: false,
        recorded: null,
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
          messages: const [],
        );

      await tester.pumpWidget(
        buildTestApp(api: api, voiceRecordingService: staleService),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('chat-voice-button')), findsNothing);

      await tester.pumpWidget(
        buildTestApp(api: api, voiceRecordingService: currentService),
      );
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('chat-voice-button')), findsNothing);

      staleService.availability.complete(true);
      await tester.pump();
      await tester.pump();

      expect(find.byKey(const Key('chat-voice-button')), findsNothing);

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pump(const Duration(milliseconds: 300));
    },
  );

  testWidgets('voice release before start completes sends late session', (
    tester,
  ) async {
    final session = TrackingVoiceRecordingSession(
      recorded: const RecordedVoiceMessage(
        path: '/tmp/voice-message.m4a',
        fileName: 'voice-message.m4a',
        mimeType: 'audio/mp4',
        sizeBytes: 4096,
        durationMillis: 4200,
        waveform: [0, 128, 255],
      ),
    );
    final voiceService = DeferredStartVoiceRecordingService(session: session);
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
        messages: const [],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, voiceRecordingService: voiceService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    final gesture = await tester.startGesture(
      tester.getCenter(find.byKey(const Key('chat-voice-button'))),
    );
    await tester.pump();
    await gesture.up();
    await tester.pump();

    expect(api.createdFileOfferFiles, isEmpty);

    voiceService.startCompleter.complete(session);
    await tester.pump();
    await tester.pump();

    expect(session.cancelCount, 0);
    expect(session.stopCount, 1);
    expect(api.createdFileOfferFiles.single.presentation, 'voice');

    final secondGesture = await tester.startGesture(
      tester.getCenter(find.byKey(const Key('chat-voice-button'))),
    );
    await tester.pump();
    await secondGesture.up();
    await tester.pump();

    expect(voiceService.startCount, 2);
    expect(session.stopCount, 1);

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('local voice message plays through injected playback service', (
    tester,
  ) async {
    const transfer = FileTransferSummary(
      transferId: 'transfer:local-voice',
      messageId: 'message:local-voice',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'ready',
      presentation: 'voice',
      totalSize: 4096,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: [
        FileItemSummary(
          fileId: 'file:local-voice',
          fileName: 'voice-message.m4a',
          mimeType: 'audio/mp4',
          presentation: 'voice',
          size: 4096,
          localPath: '/tmp/voice-message.m4a',
          status: 'ready',
          voiceDurationMillis: 4200,
          voiceWaveform: [0, 128, 255],
        ),
      ],
    );
    final playbackService = FakeVoicePlaybackService();
    final settingsStore = MemoryAppSettingsStore();
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
          ContactSummary(
            userId: 'user:other',
            displayName: 'Other',
            publicKey: [7, 8, 9],
            encryptionPublicKey: [10, 11, 12],
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:local-voice',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: voice-message.m4a',
            createdAtMillis: 50,
            isOutgoing: false,
            fileTransfer: transfer,
          ),
          ChatMessageSummary(
            messageId: 'message:other-text',
            senderUserId: 'user:other',
            recipientUserId: 'user:fake',
            text: 'other chat',
            createdAtMillis: 70,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        settingsStore: settingsStore,
        voicePlaybackService: playbackService,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('voice-play-file:local-voice')));
    await tester.pump();

    expect(playbackService.openedPath, '/tmp/voice-message.m4a');
    expect(playbackService.handle.playCount, 1);
    expect(playbackService.handle.speed, 1.0);
    expect(find.byKey(const Key('media-now-playing-bar')), findsOneWidget);
    expect(find.text('Friend'), findsWidgets);
    expect(
      find.descendant(
        of: find.byKey(const Key('voice-play-file:local-voice')),
        matching: find.byIcon(Icons.pause),
      ),
      findsOneWidget,
    );

    final waveformRect = tester.getRect(
      find.byKey(const Key('voice-waveform-file:local-voice')),
    );
    await tester.tapAt(
      Offset(
        waveformRect.left + waveformRect.width * 0.5,
        waveformRect.center.dy,
      ),
    );
    await tester.pump();

    expect(
      playbackService.handle.seekPosition?.inMilliseconds,
      closeTo(2100, 120),
    );

    await tester.tap(find.byKey(const Key('media-now-playing-speed')));
    await tester.pump();

    expect(playbackService.handle.speed, 1.5);
    expect(find.text('1.5x'), findsOneWidget);
    expect((await settingsStore.load()).voicePlaybackSpeed, 1.5);

    await tester.tap(find.byKey(const Key('media-now-playing-speed')));
    await tester.pump();

    expect(playbackService.handle.speed, 2.0);
    expect(find.text('2x'), findsOneWidget);
    expect((await settingsStore.load()).voicePlaybackSpeed, 2.0);

    await tester.tap(find.byKey(const Key('media-now-playing-speed')));
    await tester.pump();

    expect(playbackService.handle.speed, 1.0);
    expect(find.text('1x'), findsOneWidget);
    expect((await settingsStore.load()).voicePlaybackSpeed, 1.0);

    await tester.tap(find.byKey(const Key('voice-play-file:local-voice')));
    await tester.pump();

    expect(playbackService.handle.pauseCount, 1);

    final backToChatList = find.byKey(const Key('back-to-chat-list'));
    if (backToChatList.evaluate().isNotEmpty) {
      await tester.tap(backToChatList);
      await tester.pumpAndSettle();
    }

    await tester.tap(find.text('Other').first);
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('chat-message-message:other-text')),
      findsOneWidget,
    );

    await tester.tap(find.byKey(const Key('media-now-playing-open-item')));
    await tester.pumpAndSettle();

    expect(
      api.listChatMessageWindowMessageIds,
      contains('message:local-voice'),
    );
    expect(
      find.byKey(const Key('chat-message-message:local-voice')),
      findsOneWidget,
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('local voice play failure resets playback control', (
    tester,
  ) async {
    const transfer = FileTransferSummary(
      transferId: 'transfer:local-voice',
      messageId: 'message:local-voice',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'ready',
      presentation: 'voice',
      totalSize: 4096,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: [
        FileItemSummary(
          fileId: 'file:local-voice',
          fileName: 'voice-message.m4a',
          mimeType: 'audio/mp4',
          presentation: 'voice',
          size: 4096,
          localPath: '/tmp/voice-message.m4a',
          status: 'ready',
          voiceDurationMillis: 4200,
          voiceWaveform: [0, 128, 255],
        ),
      ],
    );
    final playbackService = FakeVoicePlaybackService()
      ..nextPlayError = StateError('play failed');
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:local-voice',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: voice-message.m4a',
            createdAtMillis: 50,
            isOutgoing: false,
            fileTransfer: transfer,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, voicePlaybackService: playbackService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('voice-play-file:local-voice')));
    await tester.pumpAndSettle();

    expect(playbackService.openedPath, '/tmp/voice-message.m4a');
    expect(playbackService.handle.playCount, 1);

    final playButton = tester.widget<IconButton>(
      find.byKey(const Key('voice-play-file:local-voice')),
    );
    expect((playButton.icon as Icon).icon, Icons.play_arrow);
    await tester.pump(const Duration(milliseconds: 300));
    expect(playbackService.handle.disposeCount, 1);

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('local voice playback restores saved speed', (tester) async {
    const transfer = FileTransferSummary(
      transferId: 'transfer:local-voice',
      messageId: 'message:local-voice',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'ready',
      presentation: 'voice',
      totalSize: 4096,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: [
        FileItemSummary(
          fileId: 'file:local-voice',
          fileName: 'voice-message.m4a',
          mimeType: 'audio/mp4',
          presentation: 'voice',
          size: 4096,
          localPath: '/tmp/voice-message.m4a',
          status: 'ready',
          voiceDurationMillis: 4200,
          voiceWaveform: [0, 128, 255],
        ),
      ],
    );
    final playbackService = FakeVoicePlaybackService();
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(voicePlaybackSpeed: 1.5),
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:local-voice',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: voice-message.m4a',
            createdAtMillis: 50,
            isOutgoing: false,
            fileTransfer: transfer,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        settingsStore: settingsStore,
        voicePlaybackService: playbackService,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('voice-play-file:local-voice')));
    await tester.pump();

    expect(playbackService.handle.speed, 1.5);
    expect(find.text('1.5x'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('local voice speed failure keeps previous playback speed', (
    tester,
  ) async {
    const transfer = FileTransferSummary(
      transferId: 'transfer:local-voice',
      messageId: 'message:local-voice',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'ready',
      presentation: 'voice',
      totalSize: 4096,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: [
        FileItemSummary(
          fileId: 'file:local-voice',
          fileName: 'voice-message.m4a',
          mimeType: 'audio/mp4',
          presentation: 'voice',
          size: 4096,
          localPath: '/tmp/voice-message.m4a',
          status: 'ready',
          voiceDurationMillis: 4200,
          voiceWaveform: [0, 128, 255],
        ),
      ],
    );
    final playbackService = FakeVoicePlaybackService();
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:local-voice',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: voice-message.m4a',
            createdAtMillis: 50,
            isOutgoing: false,
            fileTransfer: transfer,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, voicePlaybackService: playbackService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('voice-play-file:local-voice')));
    await tester.pump();

    playbackService.handle.setSpeedError = StateError('speed failed');
    await tester.tap(find.byKey(const Key('media-now-playing-speed')));
    await tester.pumpAndSettle();

    expect(playbackService.handle.speed, 1.0);
    expect(find.text('1x'), findsOneWidget);
    expect(find.text('1.5x'), findsNothing);

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('local voice completion starts next available voice message', (
    tester,
  ) async {
    const firstTransfer = FileTransferSummary(
      transferId: 'transfer:first-voice',
      messageId: 'message:first-voice',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'ready',
      presentation: 'voice',
      totalSize: 4096,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: [
        FileItemSummary(
          fileId: 'file:first-voice',
          fileName: 'first.m4a',
          mimeType: 'audio/mp4',
          presentation: 'voice',
          size: 4096,
          localPath: '/tmp/first.m4a',
          status: 'ready',
          voiceDurationMillis: 4200,
          voiceWaveform: [0, 128, 255],
        ),
      ],
    );
    const secondTransfer = FileTransferSummary(
      transferId: 'transfer:second-voice',
      messageId: 'message:second-voice',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'ready',
      presentation: 'voice',
      totalSize: 4096,
      createdAtMillis: 70,
      readyAtMillis: 80,
      expiresAtMillis: 4000000000000,
      files: [
        FileItemSummary(
          fileId: 'file:second-voice',
          fileName: 'second.m4a',
          mimeType: 'audio/mp4',
          presentation: 'voice',
          size: 4096,
          localPath: '/tmp/second.m4a',
          status: 'ready',
          voiceDurationMillis: 3100,
          voiceWaveform: [255, 128, 0],
        ),
      ],
    );
    final playbackService = FakeVoicePlaybackService();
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:first-voice',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: first.m4a',
            createdAtMillis: 50,
            isOutgoing: false,
            fileTransfer: firstTransfer,
          ),
          ChatMessageSummary(
            messageId: 'message:second-voice',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: second.m4a',
            createdAtMillis: 70,
            isOutgoing: false,
            fileTransfer: secondTransfer,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, voicePlaybackService: playbackService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('voice-play-file:first-voice')));
    await tester.pump();

    expect(playbackService.openedPaths, ['/tmp/first.m4a']);

    playbackService.handles.first.complete();
    await tester.pumpAndSettle();

    expect(playbackService.openedPaths, ['/tmp/first.m4a', '/tmp/second.m4a']);
    expect(playbackService.handles[1].playCount, 1);

    final firstButton = tester.widget<IconButton>(
      find.byKey(const Key('voice-play-file:first-voice')),
    );
    final secondButton = tester.widget<IconButton>(
      find.byKey(const Key('voice-play-file:second-voice')),
    );
    expect((firstButton.icon as Icon).icon, Icons.play_arrow);
    expect((secondButton.icon as Icon).icon, Icons.pause);

    playbackService.handles[1].complete();
    await tester.pumpAndSettle();

    final finishedSecondButton = tester.widget<IconButton>(
      find.byKey(const Key('voice-play-file:second-voice')),
    );
    expect((finishedSecondButton.icon as Icon).icon, Icons.play_arrow);

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('chat pastes clipboard attachment as pending file with caption', (
    tester,
  ) async {
    final clipboard = FakeClipboardAttachmentService(
      files: const [
        PickedAttachment(
          path: '/tmp/clip.png',
          fileName: 'clip.png',
          mimeType: 'image/png',
          presentation: 'image',
        ),
      ],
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
      );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        clipboardAttachmentService: clipboard,
        fileDownloadService: FakeFileDownloadService(
          directory: '/tmp/hognet-media',
        ),
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('chat-composer-field')));
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.keyV);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.keyV);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    expect(clipboard.pasteCount, 1);
    expect(find.byKey(const Key('pending-attachment-0')), findsOneWidget);
    expect(find.text('clip.png'), findsOneWidget);
    expect(api.createdFileOfferRecipientUserId, isNull);

    await tester.tap(
      find.byKey(const Key('remove-pending-attachment-clip.png')),
    );
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('pending-attachment-0')), findsNothing);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.keyV);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.keyV);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    await tester.enterText(
      find.byKey(const Key('chat-composer-field')),
      'Look at this',
    );
    await tester.tap(find.byKey(const Key('chat-send-button')));
    await tester.pumpAndSettle();

    expect(api.createdFileOfferRecipientUserId, 'user:friend');
    expect(api.createdFileOfferFiles.single.fileName, 'clip.png');
    expect(api.createdFileOfferCaption, 'Look at this');
    expect(api.savedChatTexts, isEmpty);
    expect(find.text('Look at this'), findsOneWidget);
    expect(find.byKey(const Key('pending-attachment-0')), findsNothing);
  });

  testWidgets('chat pastes clipboard attachment into media directory', (
    tester,
  ) async {
    final clipboard = FakeClipboardAttachmentService(
      files: const [
        PickedAttachment(
          path: '/tmp/hognet-clipboard/clip.png',
          fileName: 'clip.png',
          mimeType: 'image/png',
          presentation: 'image',
        ),
      ],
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
      );
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(downloadDirectory: '/tmp/hognet-media'),
    );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        clipboardAttachmentService: clipboard,
        settingsStore: settingsStore,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('chat-composer-field')));
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.keyV);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.keyV);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    expect(clipboard.lastOutputDirectory, '/tmp/hognet-media');
    expect(find.byKey(const Key('pending-attachment-0')), findsOneWidget);
  });

  testWidgets('chat opens pasted pending image in photo viewer', (
    tester,
  ) async {
    final firstPath = writeTestPng('pending-first.png');
    final secondPath = writeTestPng('pending-second.png');
    final clipboard = FakeClipboardAttachmentService(
      files: [
        PickedAttachment(
          path: firstPath,
          fileName: 'pending-first.png',
          mimeType: 'image/png',
          presentation: 'image',
        ),
        PickedAttachment(
          path: secondPath,
          fileName: 'pending-second.png',
          mimeType: 'image/png',
          presentation: 'image',
        ),
      ],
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
      );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        clipboardAttachmentService: clipboard,
        fileDownloadService: FakeFileDownloadService(
          directory: '/tmp/hognet-media',
        ),
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('chat-composer-field')));
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.keyV);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.keyV);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    await tester.tap(
      find.byKey(const Key('pending-attachment-preview-pending-first.png')),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('photo-viewer')), findsOneWidget);
    expect(find.text('pending-first.png'), findsOneWidget);
    expect(find.text('1 / 2'), findsOneWidget);
  });

  testWidgets('chat shows outgoing file upload progress and cancels it', (
    tester,
  ) async {
    final uploadGate = Completer<void>();
    final attachments = FakeAttachmentFileService(
      files: const [
        PickedAttachment(
          path: '/tmp/cat.jpg',
          fileName: 'cat.jpg',
          mimeType: 'image/jpeg',
          presentation: 'image',
        ),
      ],
    );
    final api = FakeHognetApi(hasIdentityVault: true)
      ..uploadGate = uploadGate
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
      );

    await tester.pumpWidget(
      buildTestApp(api: api, attachmentFileService: attachments),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('chat-attachment-button')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('chat-attachment-photo-video')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('pending-attachment-0')), findsOneWidget);

    await tester.tap(find.byKey(const Key('chat-send-button')));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));

    expect(api.createdFileOfferRecipientUserId, 'user:friend');
    expect(api.createdFileOfferFiles.single.fileName, 'cat.jpg');
    expect(api.uploadedFileTransferId, 'transfer:1');
    expect(find.byKey(const Key('chat-file-card-message:1')), findsOneWidget);
    expect(find.text('cat.jpg'), findsOneWidget);
    expect(
      find.byKey(const Key('cancel-upload-file-file:cat.jpg')),
      findsOneWidget,
    );
    expect(find.text('0 B / 123 B'), findsOneWidget);

    api.emitUploadProgress(
      fileId: 'file:cat.jpg',
      fileName: 'cat.jpg',
      uploadedBytes: 61,
      totalBytes: 123,
    );
    await tester.pump();

    expect(find.text('61 B / 123 B'), findsOneWidget);

    await tester.tap(find.byKey(const Key('cancel-upload-file-file:cat.jpg')));
    await tester.pumpAndSettle();

    expect(api.canceledUploadTransferId, 'transfer:1');
    expect(
      find.byKey(const Key('cancel-upload-file-file:cat.jpg')),
      findsNothing,
    );
    expect(
      find.byKey(const Key('retry-file-transfer-transfer:1')),
      findsOneWidget,
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });
}
