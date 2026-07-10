import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/voice/voice_playback_controller.dart';
import 'package:hognet_mobile/src/widgets/voice_now_playing_bar.dart';

void main() {
  const file = FileItemSummary(
    fileId: 'file:voice',
    fileName: 'voice-message.m4a',
    mimeType: 'audio/mp4',
    presentation: 'voice',
    size: 4096,
    localPath: '/tmp/voice-message.m4a',
    status: 'ready',
    voiceDurationMillis: 8000,
    voiceWaveform: [0, 128, 255],
  );

  Widget buildSubject(Widget child) {
    return MaterialApp(home: Scaffold(body: child));
  }

  testWidgets('now playing bar shows playback controls and progress', (
    tester,
  ) async {
    var playPauseCount = 0;
    var speedCount = 0;
    var closeCount = 0;
    VoicePlaybackTrack? openedTrack;
    final createdAtMillis = DateTime(
      2026,
      6,
      22,
      12,
      48,
    ).millisecondsSinceEpoch;
    final state = VoicePlaybackState(
      track: VoicePlaybackTrack(
        contactUserId: 'user:friend',
        contactDisplayName: 'Friend',
        messageId: 'message:voice',
        messageCreatedAtMillis: createdAtMillis,
        file: file,
      ),
      playing: true,
      position: const Duration(seconds: 4),
      speed: 1.5,
    );

    await tester.pumpWidget(
      buildSubject(
        VoiceNowPlayingBar(
          state: state,
          onPlayPause: () async {
            playPauseCount += 1;
          },
          onChangeSpeed: () async {
            speedCount += 1;
          },
          onClose: () async {
            closeCount += 1;
          },
          onOpenTrack: (track) {
            openedTrack = track;
          },
        ),
      ),
    );

    final context = tester.element(
      find.byKey(const Key('voice-now-playing-bar')),
    );
    final localizations = MaterialLocalizations.of(context);
    final createdAt = DateTime.fromMillisecondsSinceEpoch(createdAtMillis);
    final expectedTime =
        '${localizations.formatShortDate(createdAt)} '
        '${localizations.formatTimeOfDay(TimeOfDay.fromDateTime(createdAt))}';

    expect(find.text('Friend'), findsOneWidget);
    expect(find.text(expectedTime), findsOneWidget);
    expect(find.text('1.5x'), findsOneWidget);
    expect(find.byIcon(Icons.pause), findsOneWidget);
    expect(find.byKey(const Key('voice-now-playing-progress')), findsOneWidget);
    expect(
      tester
          .widget<LinearProgressIndicator>(
            find.byKey(const Key('voice-now-playing-progress')),
          )
          .value,
      0.5,
    );

    await tester.tap(find.byKey(const Key('voice-now-playing-play-pause')));
    await tester.tap(find.byKey(const Key('voice-now-playing-open-track')));
    await tester.tap(find.byKey(const Key('voice-now-playing-speed')));
    await tester.tap(find.byKey(const Key('voice-now-playing-close')));
    await tester.pump();

    expect(playPauseCount, 1);
    expect(openedTrack?.messageId, 'message:voice');
    expect(speedCount, 1);
    expect(closeCount, 1);
  });

  testWidgets('now playing bar hides without an active track', (tester) async {
    await tester.pumpWidget(
      buildSubject(
        VoiceNowPlayingBar(
          state: VoicePlaybackState.idle(),
          onPlayPause: () async {},
          onChangeSpeed: () async {},
          onClose: () async {},
          onOpenTrack: (_) {},
        ),
      ),
    );

    expect(find.byKey(const Key('voice-now-playing-bar')), findsNothing);
  });
}
