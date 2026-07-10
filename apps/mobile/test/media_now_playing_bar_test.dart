import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/media/media_playback_coordinator.dart';
import 'package:hognet_mobile/src/widgets/media_now_playing_bar.dart';

void main() {
  testWidgets('media now playing bar renders voice controls and speed', (
    tester,
  ) async {
    var playPauseCount = 0;
    var speedCount = 0;
    var closeCount = 0;
    MediaPlaybackItem? opened;

    final item = mediaItem(MediaPlaybackKind.voice);

    await tester.pumpWidget(
      buildSubject(
        MediaNowPlayingBar(
          state: MediaPlaybackState(
            item: item,
            playing: true,
            position: const Duration(seconds: 2),
            duration: const Duration(seconds: 5),
            speed: 1.5,
          ),
          onPlayPause: () async {
            playPauseCount += 1;
          },
          onChangeSpeed: () async {
            speedCount += 1;
          },
          onClose: () async {
            closeCount += 1;
          },
          onOpenItem: (item) {
            opened = item;
          },
        ),
      ),
    );

    expect(find.byKey(const Key('media-now-playing-bar')), findsOneWidget);
    expect(find.byIcon(Icons.pause), findsOneWidget);
    expect(find.text('1.5x'), findsOneWidget);
    expect(find.text('Alice'), findsOneWidget);

    await tester.tap(find.byKey(const Key('media-now-playing-play-pause')));
    await tester.tap(find.byKey(const Key('media-now-playing-speed')));
    await tester.tap(find.byKey(const Key('media-now-playing-open-item')));
    await tester.tap(find.byKey(const Key('media-now-playing-close')));
    await tester.pump();

    expect(playPauseCount, 1);
    expect(speedCount, 1);
    expect(opened, item);
    expect(closeCount, 1);
  });

  testWidgets('media now playing bar renders video note with speed control', (
    tester,
  ) async {
    final item = mediaItem(MediaPlaybackKind.videoNote);

    await tester.pumpWidget(
      buildSubject(
        MediaNowPlayingBar(
          state: MediaPlaybackState(
            item: item,
            playing: false,
            position: const Duration(seconds: 1),
            duration: const Duration(seconds: 8),
            speed: 2.0,
          ),
          onPlayPause: () async {},
          onChangeSpeed: () async {},
          onClose: () async {},
          onOpenItem: (_) {},
        ),
      ),
    );

    expect(find.byKey(const Key('media-now-playing-bar')), findsOneWidget);
    expect(find.byIcon(Icons.play_arrow), findsOneWidget);
    expect(find.text('2x'), findsOneWidget);
    expect(find.text('Alice'), findsOneWidget);
  });

  testWidgets('media now playing bar hides without an active item', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        MediaNowPlayingBar(
          state: const MediaPlaybackState.idle(),
          onPlayPause: () async {},
          onChangeSpeed: () async {},
          onClose: () async {},
          onOpenItem: (_) {},
        ),
      ),
    );

    expect(find.byKey(const Key('media-now-playing-bar')), findsNothing);
  });
}

Widget buildSubject(Widget child) {
  return MaterialApp(home: Scaffold(body: child));
}

MediaPlaybackItem mediaItem(MediaPlaybackKind kind) {
  final file = FileItemSummary(
    fileId: kind == MediaPlaybackKind.voice ? 'file:voice' : 'file:video',
    fileName: kind == MediaPlaybackKind.voice ? 'voice.m4a' : 'video.mp4',
    mimeType: kind == MediaPlaybackKind.voice ? 'audio/mp4' : 'video/mp4',
    presentation: kind == MediaPlaybackKind.voice ? 'voice' : 'video_note',
    size: 100,
    localPath: '/tmp/media',
    status: 'ready',
    voiceDurationMillis: kind == MediaPlaybackKind.voice ? 5000 : null,
    videoNoteDurationMillis: kind == MediaPlaybackKind.videoNote ? 8000 : null,
  );

  return kind == MediaPlaybackKind.voice
      ? MediaPlaybackItem.voice(
          contactUserId: 'user:alice',
          contactDisplayName: 'Alice',
          messageId: 'message:1',
          messageCreatedAtMillis: 1710000000000,
          file: file,
        )
      : MediaPlaybackItem.videoNote(
          contactUserId: 'user:alice',
          contactDisplayName: 'Alice',
          messageId: 'message:1',
          messageCreatedAtMillis: 1710000000000,
          file: file,
        );
}
