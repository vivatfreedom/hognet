import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/attachment_file_service.dart';
import 'package:hognet_mobile/src/calls/fake_call_webrtc_adapter.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/i18n/strings.g.dart';
import 'package:hognet_mobile/src/media/media_playback_coordinator.dart';
import 'package:hognet_mobile/src/screens/chat_screen.dart';
import 'package:hognet_mobile/src/video_note/video_note_playback_service.dart';
import 'package:hognet_mobile/src/video_note/video_note_recording_service.dart';
import 'package:hognet_mobile/src/voice/voice_playback_controller.dart';
import 'package:hognet_mobile/src/voice/voice_playback_service.dart';
import 'package:hognet_mobile/src/voice/voice_recording_service.dart';
import 'package:hognet_mobile/src/widgets/call_event_row.dart';

import 'support/hognet_test_harness.dart';

void main() {
  testWidgets('chat screen disables voice call button without adapter', (
    tester,
  ) async {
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
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('chat-start-voice-call-button')),
      findsOneWidget,
    );
    final button = tester.widget<IconButton>(
      find.byKey(const Key('chat-start-voice-call-button')),
    );
    expect(button.onPressed, isNull);
    expect(api.startVoiceCallCount, 0);
  });

  testWidgets('chat screen starts voice call with injected adapter', (
    tester,
  ) async {
    final adapters = <FakeCallWebRtcAdapter>[];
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
      );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        callWebRtcAdapterFactory: () {
          final adapter = FakeCallWebRtcAdapter();
          adapters.add(adapter);
          return adapter;
        },
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('chat-start-voice-call-button')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('call-screen')), findsOneWidget);
    expect(api.startedVoiceCallContactUserId, 'user:friend');
    expect(api.callCommandLog, contains('startVoiceCall:call:1'));
    expect(adapters.single.operationLog, contains('createAudioOffer'));

    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('call-minimized-strip')), findsOneWidget);
    expect(find.byKey(const Key('main-shell-screen')), findsOneWidget);
    final stripBottom = tester
        .getBottomLeft(find.byKey(const Key('call-minimized-strip')))
        .dy;
    final shellTop = tester
        .getTopLeft(find.byKey(const Key('main-shell-screen')))
        .dy;
    expect(shellTop, greaterThanOrEqualTo(stripBottom));
  });

  testWidgets('chat screen renders call history event rows', (tester) async {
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
      )
      ..callHistoryToReturn = const [
        CallSessionSummary(
          callId: 'call:chat-history',
          contactUserId: 'user:friend',
          direction: 'incoming',
          mediaKind: 'audio',
          status: 'ended',
          startedAtMillis: 1000,
          endedAtMillis: 2000,
          endReason: 'timeout',
        ),
      ];

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(find.text('Missed voice call'), findsOneWidget);
  });

  testWidgets('missed voice call row uses product language', (tester) async {
    await tester.pumpWidget(
      TranslationProvider(
        child: const MaterialApp(
          home: Scaffold(
            body: CallEventRow(
              session: CallSessionSummary(
                callId: 'call:missed',
                contactUserId: 'user:friend',
                direction: 'incoming',
                mediaKind: 'audio',
                status: 'ended',
                startedAtMillis: 1000,
                endedAtMillis: 2000,
                endReason: 'timeout',
                selectedCandidateType: 'relay',
                usedRelayNodeId: 'node:hidden',
                usedTurnTransport: 'udp',
              ),
            ),
          ),
        ),
      ),
    );

    expect(find.text('Missed voice call'), findsOneWidget);
    expect(find.textContaining(RegExp('STUN|TURN|ICE|SDP')), findsNothing);
    expect(find.textContaining('descriptor'), findsNothing);
    expect(find.textContaining('candidate'), findsNothing);
    expect(find.textContaining('route purpose'), findsNothing);
  });

  testWidgets('call event row renders distinct call outcomes', (tester) async {
    await tester.pumpWidget(
      TranslationProvider(
        child: const MaterialApp(
          home: Scaffold(
            body: Column(
              children: [
                CallEventRow(
                  session: CallSessionSummary(
                    callId: 'call:declined',
                    contactUserId: 'user:friend',
                    direction: 'incoming',
                    mediaKind: 'audio',
                    status: 'ended',
                    startedAtMillis: 1000,
                    endedAtMillis: 2000,
                    endReason: 'declined',
                  ),
                ),
                CallEventRow(
                  session: CallSessionSummary(
                    callId: 'call:no-answer',
                    contactUserId: 'user:friend',
                    direction: 'outgoing',
                    mediaKind: 'audio',
                    status: 'ended',
                    startedAtMillis: 3000,
                    endedAtMillis: 4000,
                    endReason: 'timeout',
                  ),
                ),
                CallEventRow(
                  session: CallSessionSummary(
                    callId: 'call:completed',
                    contactUserId: 'user:friend',
                    direction: 'outgoing',
                    mediaKind: 'audio',
                    status: 'ended',
                    startedAtMillis: 5000,
                    answeredAtMillis: 6000,
                    endedAtMillis: 71000,
                    endReason: 'completed',
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );

    expect(find.text('Declined voice call'), findsOneWidget);
    expect(find.text('No answer'), findsOneWidget);
    expect(find.text('Voice call - 01:05'), findsOneWidget);
    expect(find.text('Call ended'), findsNothing);
  });

  testWidgets('call event row uses real SDK end reasons', (tester) async {
    await tester.pumpWidget(
      TranslationProvider(
        child: const MaterialApp(
          home: Scaffold(
            body: Column(
              children: [
                CallEventRow(
                  session: CallSessionSummary(
                    callId: 'call:incoming-timeout',
                    contactUserId: 'user:friend',
                    direction: 'incoming',
                    mediaKind: 'audio',
                    status: 'ended',
                    startedAtMillis: 1000,
                    endedAtMillis: 2000,
                    endReason: 'timeout',
                  ),
                ),
                CallEventRow(
                  session: CallSessionSummary(
                    callId: 'call:busy',
                    contactUserId: 'user:friend',
                    direction: 'incoming',
                    mediaKind: 'audio',
                    status: 'ended',
                    startedAtMillis: 3000,
                    endedAtMillis: 4000,
                    endReason: 'busy',
                  ),
                ),
                CallEventRow(
                  session: CallSessionSummary(
                    callId: 'call:network-lost',
                    contactUserId: 'user:friend',
                    direction: 'outgoing',
                    mediaKind: 'audio',
                    status: 'ended',
                    startedAtMillis: 5000,
                    answeredAtMillis: 6000,
                    endedAtMillis: 7000,
                    endReason: 'network_lost',
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );

    expect(find.text('Missed voice call'), findsOneWidget);
    expect(find.text('Declined voice call'), findsOneWidget);
    expect(find.text('Could not connect call'), findsOneWidget);
    expect(find.textContaining('00:'), findsNothing);
  });

  testWidgets('chat keeps call rows when history refresh fails', (
    tester,
  ) async {
    var loadCalls = 0;
    var failHistory = false;
    var revision = 0;

    Future<List<CallSessionSummary>> loadCallHistory(ContactSummary _) async {
      loadCalls += 1;
      if (failHistory) {
        throw StateError('call history unavailable');
      }
      return const [
        CallSessionSummary(
          callId: 'call:stable-history',
          contactUserId: 'user:friend',
          direction: 'incoming',
          mediaKind: 'audio',
          status: 'ended',
          startedAtMillis: 1000,
          endedAtMillis: 2000,
          endReason: 'timeout',
        ),
      ];
    }

    await tester.pumpWidget(
      _ChatScreenHarness(
        reloadRevision: revision,
        onLoadCallHistory: loadCallHistory,
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Missed voice call'), findsOneWidget);
    expect(loadCalls, 1);

    failHistory = true;
    revision += 1;
    await tester.pumpWidget(
      _ChatScreenHarness(
        reloadRevision: revision,
        onLoadCallHistory: loadCallHistory,
      ),
    );
    await tester.pumpAndSettle();

    expect(loadCalls, 2);
    expect(find.text('Missed voice call'), findsOneWidget);
    await tester.pump(const Duration(milliseconds: 300));
  });
}

class _ChatScreenHarness extends StatefulWidget {
  const _ChatScreenHarness({
    required this.reloadRevision,
    required this.onLoadCallHistory,
  });

  final int reloadRevision;
  final Future<List<CallSessionSummary>> Function(ContactSummary contact)
  onLoadCallHistory;

  @override
  State<_ChatScreenHarness> createState() => _ChatScreenHarnessState();
}

class _ChatScreenHarnessState extends State<_ChatScreenHarness> {
  late final AppSettingsController _settings;
  late final VoicePlaybackController _voicePlaybackController;
  late final VideoNotePlaybackController _videoNotePlaybackController;
  late final ChatMediaPlaybackCoordinator _mediaPlaybackCoordinator;

  @override
  void initState() {
    super.initState();
    _settings = AppSettingsController(store: MemoryAppSettingsStore());
    _voicePlaybackController = VoicePlaybackController(
      service: const DisabledVoicePlaybackService(),
    );
    _videoNotePlaybackController = VideoNotePlaybackController(
      service: const DisabledVideoNotePlaybackService(),
    );
    _mediaPlaybackCoordinator = ChatMediaPlaybackCoordinator(
      voiceController: _voicePlaybackController,
      videoNoteController: _videoNotePlaybackController,
    );
  }

  @override
  void dispose() {
    _mediaPlaybackCoordinator.dispose();
    _voicePlaybackController.dispose();
    _videoNotePlaybackController.dispose();
    _settings.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return TranslationProvider(
      child: AppSettingsScope(
        controller: _settings,
        child: MaterialApp(
          home: Scaffold(
            body: ChatScreen(
              identity: _identity,
              contact: _contact,
              onLoadMessages:
                  (
                    _, {
                    before,
                    after,
                    required limit,
                    required syncMailbox,
                  }) async => const <ChatMessageSummary>[],
              onLoadMessagesByIds: (_, _) async => const <ChatMessageSummary>[],
              onMarkConversationRead: (_, _) async {},
              canMarkConversationRead: true,
              onLoadMessageWindow: (_, _) async => const <ChatMessageSummary>[],
              onLoadMessageWindowById: (_, _) async =>
                  const <ChatMessageSummary>[],
              onLoadCallHistory: widget.onLoadCallHistory,
              onStartVoiceCall: null,
              onSendMessage: (_, _, {replyToMessageId}) async =>
                  throw UnimplementedError(),
              onForwardMessage: (_, _) async => null,
              onEditMessageText: (_, _, _) async => throw UnimplementedError(),
              onEditFileOfferCaption: (_, _, _) async =>
                  throw UnimplementedError(),
              onFindLastEditableSentMessage: (_) async => null,
              onHideMessage: (_, _) async {},
              onDeleteMessageForEveryone: (_, _) async {},
              onPickAttachments: (_) async => const <PickedAttachment>[],
              onPasteAttachments: () async => const <PickedAttachment>[],
              onSendDroppedAttachments:
                  (_, {caption, replyToMessageId}) async => null,
              onSendVoiceMessage: (_, _, {replyToMessageId}) async => null,
              onSendVideoNoteMessage: (_, _, {replyToMessageId}) async => null,
              voiceRecordingService: const DisabledVoiceRecordingService(),
              videoNoteRecordingService:
                  const DisabledVideoNoteRecordingService(),
              voicePlaybackController: _voicePlaybackController,
              videoNotePlaybackController: _videoNotePlaybackController,
              mediaPlaybackCoordinator: _mediaPlaybackCoordinator,
              onActiveVideoNoteVisibilityChanged: (_) {},
              onSetMessageReaction: (_, _, _) async =>
                  throw UnimplementedError(),
              onClearMessageReaction: (_, _) async =>
                  throw UnimplementedError(),
              onRetryFileTransfer: (_) async => throw UnimplementedError(),
              onDownloadFileTransfer: (_) async => throw UnimplementedError(),
              onSaveFile: (_) async => null,
              onShowFileInFolder: (_) async {},
              onOpenFile: (_) async {},
              onRetryMessage: (_, _) async => throw UnimplementedError(),
              onOpenContactDetails: () {},
              onShareContact: () {},
              onOpenSearchMessages: () {},
              focusComposer: false,
              captureComposerKeyboard: false,
              reloadRevision: widget.reloadRevision,
              onPreviewContactCode: (_) async => throw UnimplementedError(),
              onAddContactCode: (_) async {},
              canShowFileInFolder: false,
            ),
          ),
        ),
      ),
    );
  }
}

const _identity = ClientIdentitySummary(
  userId: 'user:fake',
  displayName: 'Fake',
  publicKey: [9],
  deviceCount: 1,
);

const _contact = ContactSummary(
  userId: 'user:friend',
  displayName: 'Friend',
  publicKey: [1, 2, 3],
  encryptionPublicKey: [4, 5, 6],
);
