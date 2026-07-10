import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/media/media_playback_coordinator.dart';
import 'package:hognet_mobile/src/widgets/video_note_floating_player.dart';

void main() {
  testWidgets('floating player starts in the top-right corner', (tester) async {
    await tester.pumpWidget(
      buildSubject(
        VideoNoteFloatingPlayerOverlay(
          state: MediaPlaybackState(
            item: videoItem(),
            playing: true,
            position: const Duration(seconds: 1),
            duration: const Duration(seconds: 4),
          ),
          visible: true,
          onOpenItem: (_) {},
          onDismiss: () async {},
        ),
      ),
    );

    final rect = tester.getRect(
      find.byKey(const Key('video-note-floating-player')),
    );

    expect(rect.top, closeTo(18, 0.1));
    expect(rect.right, closeTo(800 - 18, 0.1));
  });

  testWidgets('floating player renders active video note and opens it on tap', (
    tester,
  ) async {
    var opened = false;
    var dismissed = false;
    final item = videoItem();

    await tester.pumpWidget(
      buildSubject(
        VideoNoteFloatingPlayerOverlay(
          state: MediaPlaybackState(
            item: item,
            playing: true,
            position: const Duration(seconds: 1),
            duration: const Duration(seconds: 4),
            videoView: ({fit = BoxFit.cover}) => const ColoredBox(
              key: Key('floating-video-view'),
              color: Colors.teal,
            ),
          ),
          visible: true,
          onOpenItem: (openedItem) {
            expect(openedItem, item);
            opened = true;
          },
          onDismiss: () async {
            dismissed = true;
          },
        ),
      ),
    );

    expect(find.byKey(const Key('video-note-floating-player')), findsOneWidget);
    expect(find.byKey(const Key('floating-video-view')), findsOneWidget);

    await tester.tap(find.byKey(const Key('video-note-floating-player')));
    await tester.pump();

    expect(opened, isTrue);
    expect(dismissed, isFalse);
  });

  testWidgets('floating player hides for voice, idle, and invisible state', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        VideoNoteFloatingPlayerOverlay(
          state: MediaPlaybackState(
            item: voiceItem(),
            playing: true,
            position: const Duration(seconds: 1),
            duration: const Duration(seconds: 4),
          ),
          visible: true,
          onOpenItem: (_) {},
          onDismiss: () async {},
        ),
      ),
    );
    expect(find.byKey(const Key('video-note-floating-player')), findsNothing);

    await tester.pumpWidget(
      buildSubject(
        VideoNoteFloatingPlayerOverlay(
          state: MediaPlaybackState(
            item: videoItem(),
            playing: true,
            position: const Duration(seconds: 1),
            duration: const Duration(seconds: 4),
          ),
          visible: false,
          onOpenItem: (_) {},
          onDismiss: () async {},
        ),
      ),
    );
    expect(find.byKey(const Key('video-note-floating-player')), findsNothing);

    await tester.pumpWidget(
      buildSubject(
        VideoNoteFloatingPlayerOverlay(
          state: const MediaPlaybackState.idle(),
          visible: true,
          onOpenItem: (_) {},
          onDismiss: () async {},
        ),
      ),
    );
    expect(find.byKey(const Key('video-note-floating-player')), findsNothing);
  });

  testWidgets('floating player can be dragged and dismissed off screen', (
    tester,
  ) async {
    var dismissCount = 0;

    await tester.pumpWidget(
      buildSubject(
        VideoNoteFloatingPlayerOverlay(
          state: MediaPlaybackState(
            item: videoItem(),
            playing: true,
            position: const Duration(seconds: 1),
            duration: const Duration(seconds: 4),
            videoView: ({fit = BoxFit.cover}) =>
                const ColoredBox(color: Colors.teal),
          ),
          visible: true,
          onOpenItem: (_) {},
          onDismiss: () async {
            dismissCount += 1;
          },
        ),
      ),
    );

    final player = find.byKey(const Key('video-note-floating-player'));
    expect(player, findsOneWidget);

    final start = tester.getCenter(player);
    await tester.dragFrom(start, const Offset(500, 0));
    await tester.pump();

    expect(dismissCount, 1);
  });

  testWidgets('floating player keeps dragged position across active items', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        VideoNoteFloatingPlayerOverlay(
          state: MediaPlaybackState(
            item: videoItem(fileId: 'file:first', messageId: 'message:first'),
            playing: true,
            position: const Duration(seconds: 1),
            duration: const Duration(seconds: 4),
            videoView: ({fit = BoxFit.cover}) =>
                const ColoredBox(color: Colors.teal),
          ),
          visible: true,
          onOpenItem: (_) {},
          onDismiss: () async {},
        ),
      ),
    );

    final player = find.byKey(const Key('video-note-floating-player'));
    await tester.dragFrom(tester.getCenter(player), const Offset(-120, 140));
    await tester.pump();
    final draggedRect = tester.getRect(player);

    await tester.pumpWidget(
      buildSubject(
        VideoNoteFloatingPlayerOverlay(
          state: MediaPlaybackState(
            item: videoItem(fileId: 'file:next', messageId: 'message:next'),
            playing: true,
            position: Duration.zero,
            duration: const Duration(seconds: 6),
            videoView: ({fit = BoxFit.cover}) =>
                const ColoredBox(color: Colors.indigo),
          ),
          visible: true,
          onOpenItem: (_) {},
          onDismiss: () async {},
        ),
      ),
    );
    await tester.pump();

    final nextRect = tester.getRect(player);
    expect(nextRect.left, closeTo(draggedRect.left, 0.1));
    expect(nextRect.top, closeTo(draggedRect.top, 0.1));
  });
}

Widget buildSubject(Widget child) {
  return MaterialApp(
    home: Scaffold(
      body: SizedBox.expand(child: Stack(children: [child])),
    ),
  );
}

MediaPlaybackItem videoItem({
  String fileId = 'file:video',
  String messageId = 'message:video',
}) {
  return MediaPlaybackItem.videoNote(
    contactUserId: 'user:alice',
    contactDisplayName: 'Alice',
    messageId: messageId,
    messageCreatedAtMillis: 1710000000000,
    file: FileItemSummary(
      fileId: fileId,
      fileName: 'video.mp4',
      mimeType: 'video/mp4',
      presentation: 'video_note',
      size: 100,
      localPath: '/tmp/video.mp4',
      status: 'ready',
      videoNoteDurationMillis: 4000,
    ),
  );
}

MediaPlaybackItem voiceItem() {
  return MediaPlaybackItem.voice(
    contactUserId: 'user:alice',
    contactDisplayName: 'Alice',
    messageId: 'message:voice',
    messageCreatedAtMillis: 1710000000000,
    file: const FileItemSummary(
      fileId: 'file:voice',
      fileName: 'voice.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 100,
      localPath: '/tmp/voice.m4a',
      status: 'ready',
      voiceDurationMillis: 4000,
    ),
  );
}
