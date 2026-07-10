import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/widgets/file_transfer_card.dart';
import 'package:hognet_mobile/src/widgets/swipe_reply_row.dart';
import 'package:hognet_mobile/src/widgets/voice_message_bubble.dart';

void main() {
  const file = FileItemSummary(
    fileId: 'file:voice',
    fileName: 'voice-message.m4a',
    mimeType: 'audio/mp4',
    presentation: 'voice',
    size: 4096,
    localPath: null,
    status: 'ready',
    voiceDurationMillis: 4200,
    voiceWaveform: [0, 64, 128, 255],
  );

  Widget buildSubject(Widget child) {
    return MaterialApp(
      home: Scaffold(body: Center(child: child)),
    );
  }

  testWidgets('voice bubble renders duration and waveform before download', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        VoiceMessageBubble(
          file: file,
          isSentByMe: false,
          timeAndStatus: const SizedBox.shrink(),
        ),
      ),
    );

    expect(
      find.byKey(const Key('voice-message-bubble-file:voice')),
      findsOneWidget,
    );
    expect(find.byKey(const Key('voice-waveform-file:voice')), findsOneWidget);
    expect(find.text('0:05'), findsOneWidget);
    expect(find.byKey(const Key('voice-download-file:voice')), findsOneWidget);
  });

  testWidgets('voice file transfer keeps caption and retry controls', (
    tester,
  ) async {
    const transfer = FileTransferSummary(
      transferId: 'transfer:voice',
      messageId: 'message:voice',
      contactUserId: 'contact:1',
      direction: 'incoming',
      status: 'failed',
      presentation: 'voice',
      caption: 'Signal update',
      totalSize: 4096,
      createdAtMillis: 1,
      readyAtMillis: null,
      expiresAtMillis: null,
      files: [file],
    );

    await tester.pumpWidget(
      buildSubject(
        FileTransferCard(
          transfer: transfer,
          isSentByMe: false,
          timeAndStatus: const Text('10:12'),
          onRetry: () {},
        ),
      ),
    );

    expect(
      find.byKey(const Key('voice-message-bubble-file:voice')),
      findsOneWidget,
    );
    expect(find.byKey(const Key('file-caption-message:voice')), findsOneWidget);
    expect(find.text('Signal update'), findsOneWidget);
    expect(
      find.byKey(const Key('retry-file-transfer-transfer:voice')),
      findsOneWidget,
    );
  });

  testWidgets('voice file transfer forwards local playback action', (
    tester,
  ) async {
    var playCount = 0;
    const localFile = FileItemSummary(
      fileId: 'file:local-voice',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 4096,
      localPath: '/tmp/voice-message.m4a',
      status: 'ready',
      voiceDurationMillis: 4200,
      voiceWaveform: [0, 64, 128, 255],
    );
    const transfer = FileTransferSummary(
      transferId: 'transfer:voice',
      messageId: 'message:voice',
      contactUserId: 'contact:1',
      direction: 'incoming',
      status: 'ready',
      presentation: 'voice',
      totalSize: 4096,
      createdAtMillis: 1,
      readyAtMillis: null,
      expiresAtMillis: null,
      files: [localFile],
    );

    await tester.pumpWidget(
      buildSubject(
        FileTransferCard(
          transfer: transfer,
          isSentByMe: false,
          timeAndStatus: const Text('10:12'),
          onPlayVoice: (_) async {
            playCount += 1;
          },
          playingVoiceFileId: 'file:local-voice',
          voicePlaybackProgress: 0.5,
        ),
      ),
    );

    await tester.tap(find.byKey(const Key('voice-play-file:local-voice')));
    await tester.pump();

    expect(playCount, 1);
    expect(find.byIcon(Icons.pause), findsOneWidget);
    final cardHeight = tester.getSize(find.byType(FileTransferCard)).height;
    expect(cardHeight, lessThanOrEqualTo(76));
  });

  testWidgets('voice bubble seeks from waveform tap', (tester) async {
    double? seekProgress;
    const localFile = FileItemSummary(
      fileId: 'file:local-voice',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 4096,
      localPath: '/tmp/voice-message.m4a',
      status: 'ready',
      voiceDurationMillis: 4200,
      voiceWaveform: [0, 64, 128, 255],
    );

    await tester.pumpWidget(
      buildSubject(
        VoiceMessageBubble(
          file: localFile,
          isSentByMe: false,
          timeAndStatus: const SizedBox.shrink(),
          onPlay: () async {},
          onSeek: (progress) async {
            seekProgress = progress;
          },
        ),
      ),
    );

    final waveformFinder = find.byKey(
      const Key('voice-waveform-file:local-voice'),
    );
    final waveformBox = tester.getRect(waveformFinder);
    await tester.tapAt(
      Offset(
        waveformBox.left + waveformBox.width * 0.75,
        waveformBox.center.dy,
      ),
    );
    await tester.pump();

    expect(seekProgress, closeTo(0.75, 0.05));
  });

  testWidgets(
    'voice bubble seeks from waveform pointer down before drag wins',
    (tester) async {
      final seekProgresses = <double>[];
      var parentHorizontalDrags = 0;
      const localFile = FileItemSummary(
        fileId: 'file:local-voice',
        fileName: 'voice-message.m4a',
        mimeType: 'audio/mp4',
        presentation: 'voice',
        size: 4096,
        localPath: '/tmp/voice-message.m4a',
        status: 'ready',
        voiceDurationMillis: 4200,
        voiceWaveform: [0, 64, 128, 255],
      );

      await tester.pumpWidget(
        buildSubject(
          GestureDetector(
            behavior: HitTestBehavior.translucent,
            onHorizontalDragUpdate: (_) => parentHorizontalDrags += 1,
            child: VoiceMessageBubble(
              file: localFile,
              isSentByMe: false,
              timeAndStatus: const SizedBox.shrink(),
              onPlay: () async {},
              onSeek: (progress) async {
                seekProgresses.add(progress);
              },
            ),
          ),
        ),
      );

      final waveformBox = tester.getRect(
        find.byKey(const Key('voice-waveform-file:local-voice')),
      );
      final gesture = await tester.startGesture(
        Offset(
          waveformBox.left + waveformBox.width * 0.3,
          waveformBox.center.dy,
        ),
      );
      await tester.pump();

      expect(seekProgresses.single, closeTo(0.3, 0.05));

      await gesture.moveBy(Offset(waveformBox.width * 0.4, 0));
      await tester.pump();
      await gesture.up();
      await tester.pump();

      expect(seekProgresses.last, closeTo(0.7, 0.05));
      expect(parentHorizontalDrags, 0);
    },
  );

  testWidgets('voice waveform drag seeks without triggering swipe reply', (
    tester,
  ) async {
    var replyCount = 0;
    final seekProgresses = <double>[];
    const localFile = FileItemSummary(
      fileId: 'file:local-voice',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 4096,
      localPath: '/tmp/voice-message.m4a',
      status: 'ready',
      voiceDurationMillis: 4200,
      voiceWaveform: [0, 64, 128, 255],
    );

    await tester.pumpWidget(
      buildSubject(
        SwipeReplyRow(
          alignment: Alignment.centerLeft,
          onReply: () => replyCount += 1,
          indicatorKey: const Key('voice-reply-indicator'),
          child: VoiceMessageBubble(
            file: localFile,
            isSentByMe: false,
            timeAndStatus: const SizedBox.shrink(),
            onPlay: () async {},
            onSeek: (progress) async {
              seekProgresses.add(progress);
            },
          ),
        ),
      ),
    );

    final waveformBox = tester.getRect(
      find.byKey(const Key('voice-waveform-file:local-voice')),
    );
    final gesture = await tester.startGesture(waveformBox.center);
    await tester.pump();
    await gesture.moveBy(const Offset(-90, 0));
    await tester.pump();
    await gesture.up();
    await tester.pump();

    expect(seekProgresses, isNotEmpty);
    expect(replyCount, 0);
  });

  testWidgets('voice bubble keeps swipe reply outside waveform', (
    tester,
  ) async {
    var replyCount = 0;
    const localFile = FileItemSummary(
      fileId: 'file:local-voice',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 4096,
      localPath: '/tmp/voice-message.m4a',
      status: 'ready',
      voiceDurationMillis: 4200,
      voiceWaveform: [0, 64, 128, 255],
    );

    await tester.pumpWidget(
      buildSubject(
        SwipeReplyRow(
          alignment: Alignment.centerLeft,
          onReply: () => replyCount += 1,
          indicatorKey: const Key('voice-reply-indicator'),
          child: VoiceMessageBubble(
            file: localFile,
            isSentByMe: false,
            timeAndStatus: const SizedBox.shrink(),
            onPlay: () async {},
            onSeek: (_) async {},
          ),
        ),
      ),
    );

    final playBox = tester.getRect(
      find.byKey(const Key('voice-play-file:local-voice')),
    );
    await tester.timedDragFrom(
      playBox.center,
      const Offset(-90, 0),
      const Duration(milliseconds: 200),
    );
    await tester.pumpAndSettle();

    expect(replyCount, 1);
  });

  testWidgets('voice bubble coalesces seek gestures while seek is running', (
    tester,
  ) async {
    final seekProgresses = <double>[];
    final seekCompleters = <Completer<void>>[];
    const localFile = FileItemSummary(
      fileId: 'file:local-voice',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 4096,
      localPath: '/tmp/voice-message.m4a',
      status: 'ready',
      voiceDurationMillis: 4200,
      voiceWaveform: [0, 64, 128, 255],
    );

    await tester.pumpWidget(
      buildSubject(
        VoiceMessageBubble(
          file: localFile,
          isSentByMe: false,
          timeAndStatus: const SizedBox.shrink(),
          onPlay: () async {},
          onSeek: (progress) {
            seekProgresses.add(progress);
            final completer = Completer<void>();
            seekCompleters.add(completer);
            return completer.future;
          },
        ),
      ),
    );

    final waveformBox = tester.getRect(
      find.byKey(const Key('voice-waveform-file:local-voice')),
    );
    await tester.tapAt(
      Offset(waveformBox.left + waveformBox.width * 0.2, waveformBox.center.dy),
    );
    await tester.tapAt(
      Offset(waveformBox.left + waveformBox.width * 0.5, waveformBox.center.dy),
    );
    await tester.tapAt(
      Offset(waveformBox.left + waveformBox.width * 0.8, waveformBox.center.dy),
    );
    await tester.pump();

    expect(seekProgresses, hasLength(1));
    expect(seekProgresses.single, closeTo(0.2, 0.05));

    seekCompleters.single.complete();
    await tester.pump();

    expect(seekProgresses, hasLength(2));
    expect(seekProgresses.last, closeTo(0.8, 0.05));

    seekCompleters.last.complete();
  });

  testWidgets('voice bubble does not render playback speed control', (
    tester,
  ) async {
    const localFile = FileItemSummary(
      fileId: 'file:local-voice',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 4096,
      localPath: '/tmp/voice-message.m4a',
      status: 'ready',
      voiceDurationMillis: 4200,
      voiceWaveform: [0, 64, 128, 255],
    );

    await tester.pumpWidget(
      buildSubject(
        VoiceMessageBubble(
          file: localFile,
          isSentByMe: false,
          timeAndStatus: const SizedBox.shrink(),
          onPlay: () async {},
        ),
      ),
    );

    expect(find.text('1x'), findsNothing);
    expect(find.text('1.5x'), findsNothing);
    expect(find.byKey(const Key('voice-speed-file:local-voice')), findsNothing);
  });

  testWidgets('voice bubble counts elapsed duration while playing', (
    tester,
  ) async {
    const localFile = FileItemSummary(
      fileId: 'file:local-voice',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 4096,
      localPath: '/tmp/voice-message.m4a',
      status: 'ready',
      voiceDurationMillis: 4200,
      voiceWaveform: [0, 64, 128, 255],
    );

    await tester.pumpWidget(
      buildSubject(
        VoiceMessageBubble(
          file: localFile,
          isSentByMe: false,
          timeAndStatus: const SizedBox.shrink(),
          onPlay: () async {},
          playing: true,
          progress: 0.5,
        ),
      ),
    );

    expect(find.text('0:02 / 0:05'), findsOneWidget);
    final waveformRect = tester.getRect(
      find.byKey(const Key('voice-waveform-file:local-voice')),
    );
    final durationRect = tester.getRect(
      find.byKey(const Key('voice-duration-file:local-voice')),
    );
    expect(durationRect.top, greaterThanOrEqualTo(waveformRect.bottom));
  });

  testWidgets('voice bubble keeps elapsed duration while paused active', (
    tester,
  ) async {
    const localFile = FileItemSummary(
      fileId: 'file:local-voice',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 4096,
      localPath: '/tmp/voice-message.m4a',
      status: 'ready',
      voiceDurationMillis: 4200,
      voiceWaveform: [0, 64, 128, 255],
    );

    await tester.pumpWidget(
      buildSubject(
        VoiceMessageBubble(
          file: localFile,
          isSentByMe: false,
          timeAndStatus: const SizedBox.shrink(),
          onPlay: () async {},
          active: true,
          playing: false,
          progress: 0.5,
        ),
      ),
    );

    expect(find.text('0:02 / 0:05'), findsOneWidget);
    expect(find.byIcon(Icons.play_arrow), findsOneWidget);
  });

  testWidgets('voice file transfer keeps elapsed duration while paused', (
    tester,
  ) async {
    const localFile = FileItemSummary(
      fileId: 'file:local-voice',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 4096,
      localPath: '/tmp/voice-message.m4a',
      status: 'ready',
      voiceDurationMillis: 4200,
      voiceWaveform: [0, 64, 128, 255],
    );
    const transfer = FileTransferSummary(
      transferId: 'transfer:voice',
      messageId: 'message:voice',
      contactUserId: 'contact:1',
      direction: 'incoming',
      status: 'ready',
      presentation: 'voice',
      totalSize: 4096,
      createdAtMillis: 1,
      readyAtMillis: null,
      expiresAtMillis: null,
      files: [localFile],
    );

    await tester.pumpWidget(
      buildSubject(
        FileTransferCard(
          transfer: transfer,
          isSentByMe: false,
          timeAndStatus: const Text('10:12'),
          onPlayVoice: (_) async {},
          activeVoiceFileId: 'file:local-voice',
          voicePlaybackProgress: 0.5,
        ),
      ),
    );

    expect(find.text('0:02 / 0:05'), findsOneWidget);
    expect(find.byIcon(Icons.play_arrow), findsOneWidget);
  });

  testWidgets('voice bubble keeps waveform width stable while timer expands', (
    tester,
  ) async {
    const localFile = FileItemSummary(
      fileId: 'file:local-voice',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 4096,
      localPath: '/tmp/voice-message.m4a',
      status: 'ready',
      voiceDurationMillis: 4200,
      voiceWaveform: [0, 64, 128, 255],
    );

    Widget bubble({required bool playing}) {
      return buildSubject(
        SizedBox(
          width: 260,
          child: VoiceMessageBubble(
            file: localFile,
            isSentByMe: false,
            timeAndStatus: const SizedBox.shrink(),
            onPlay: () async {},
            playing: playing,
            progress: 0.5,
          ),
        ),
      );
    }

    await tester.pumpWidget(bubble(playing: false));
    final idleWidth = tester
        .getSize(find.byKey(const Key('voice-waveform-file:local-voice')))
        .width;

    await tester.pumpWidget(bubble(playing: true));
    final playingWidth = tester
        .getSize(find.byKey(const Key('voice-waveform-file:local-voice')))
        .width;

    expect(playingWidth, idleWidth);
    expect(idleWidth, greaterThan(190));
  });

  testWidgets('voice bubble does not overflow with footer in narrow width', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        SizedBox(
          width: 220,
          child: VoiceMessageBubble(
            file: file,
            isSentByMe: false,
            timeAndStatus: const Text('10:12 sent'),
          ),
        ),
      ),
    );

    final bubbleHeight = tester
        .getSize(find.byKey(const Key('voice-message-bubble-file:voice')))
        .height;
    expect(bubbleHeight, lessThanOrEqualTo(64));
    expect(tester.takeException(), isNull);
  });

  testWidgets('local voice file without play callback disables play button', (
    tester,
  ) async {
    const localFile = FileItemSummary(
      fileId: 'file:local-voice',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 4096,
      localPath: '/tmp/voice-message.m4a',
      status: 'ready',
      voiceDurationMillis: -1,
      voiceWaveform: [0, 64, 128, 255],
    );

    await tester.pumpWidget(
      buildSubject(
        VoiceMessageBubble(
          file: localFile,
          isSentByMe: false,
          timeAndStatus: const SizedBox.shrink(),
        ),
      ),
    );

    final playButton = tester.widget<IconButton>(
      find.byKey(const Key('voice-play-file:local-voice')),
    );
    expect(playButton.onPressed, isNull);
    expect(find.text('0:00'), findsOneWidget);
  });
}
