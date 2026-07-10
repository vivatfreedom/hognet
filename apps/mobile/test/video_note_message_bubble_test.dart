import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/widgets/file_transfer_card.dart';
import 'package:hognet_mobile/src/widgets/swipe_reply_row.dart';
import 'package:hognet_mobile/src/widgets/video_note_message_bubble.dart';

void main() {
  final thumbnailBytes = Uint8List.fromList(_onePixelPng);

  FileItemSummary videoNoteFile({
    String fileId = 'file:video-note',
    String? localPath,
    List<int>? thumbnail,
  }) {
    return FileItemSummary(
      fileId: fileId,
      fileName: 'video-note.mp4',
      mimeType: 'video/mp4',
      presentation: 'video_note',
      size: 8192,
      localPath: localPath,
      status: 'ready',
      videoNoteDurationMillis: 4200,
      videoNoteWidth: 480,
      videoNoteHeight: 480,
      videoNoteThumbnailMimeType: thumbnail == null ? null : 'image/jpeg',
      videoNoteThumbnailWidth: thumbnail == null ? null : 1,
      videoNoteThumbnailHeight: thumbnail == null ? null : 1,
      videoNoteThumbnailBytes: thumbnail,
    );
  }

  FileTransferSummary transferFor(
    FileItemSummary file, {
    String? presentation,
  }) {
    return FileTransferSummary(
      transferId: 'transfer:${file.fileId}',
      messageId: 'message:${file.fileId}',
      contactUserId: 'contact:1',
      direction: 'incoming',
      status: 'ready',
      presentation: presentation ?? file.presentation,
      totalSize: file.size,
      createdAtMillis: 1,
      readyAtMillis: 2,
      expiresAtMillis: null,
      files: [file],
    );
  }

  Widget buildSubject(Widget child) {
    return MaterialApp(
      home: Scaffold(body: Center(child: child)),
    );
  }

  String writeTempVideoNoteFile() {
    final directory = Directory.systemTemp.createTempSync('hognet-video-note-');
    addTearDown(() {
      if (directory.existsSync()) {
        directory.deleteSync(recursive: true);
      }
    });
    final file = File('${directory.path}${Platform.pathSeparator}note.mp4')
      ..writeAsBytesSync([1, 2, 3, 4]);
    return file.path;
  }

  testWidgets(
    'bubble blurs enlarged thumbnail before download and shows duration with download affordance',
    (tester) async {
      final file = videoNoteFile(thumbnail: thumbnailBytes);

      await tester.pumpWidget(
        buildSubject(
          VideoNoteMessageBubble(
            file: file,
            isSentByMe: false,
            timeAndStatus: const Text('10:12'),
            onDownload: () async {},
          ),
        ),
      );

      expect(
        find.byKey(const Key('video-note-bubble-file:video-note')),
        findsOneWidget,
      );
      expect(
        find.byKey(const Key('video-note-thumbnail-file:video-note')),
        findsOneWidget,
      );
      expect(find.byType(ImageFiltered), findsOneWidget);
      final transform = tester.widget<Transform>(find.byType(Transform).first);
      expect(transform.transform.getMaxScaleOnAxis(), greaterThan(1));
      expect(find.text('0:05'), findsOneWidget);
      expect(find.text('10:12'), findsOneWidget);
      expect(
        find.byKey(const Key('video-note-duration-file:video-note')),
        findsOneWidget,
      );
      expect(
        find.byKey(const Key('video-note-status-file:video-note')),
        findsOneWidget,
      );
      final circleBottom = tester
          .getBottomLeft(
            find.byKey(const Key('video-note-circle-file:video-note')),
          )
          .dy;
      final durationTop = tester
          .getTopLeft(
            find.byKey(const Key('video-note-duration-file:video-note')),
          )
          .dy;
      final statusTop = tester
          .getTopLeft(
            find.byKey(const Key('video-note-status-file:video-note')),
          )
          .dy;
      final bubbleCenter = tester
          .getCenter(find.byKey(const Key('video-note-bubble-file:video-note')))
          .dx;

      expect(durationTop, greaterThanOrEqualTo(circleBottom));
      expect(statusTop, greaterThanOrEqualTo(circleBottom));
      expect(
        tester
            .getCenter(
              find.byKey(const Key('video-note-duration-file:video-note')),
            )
            .dx,
        lessThan(bubbleCenter),
      );
      expect(
        tester
            .getCenter(
              find.byKey(const Key('video-note-status-file:video-note')),
            )
            .dx,
        greaterThan(bubbleCenter),
      );
      expect(
        find.byKey(const Key('video-note-download-file:video-note')),
        findsOneWidget,
      );
    },
  );

  testWidgets(
    'file transfer delegates video_note to circular bubble and leaves generic video as row',
    (tester) async {
      final videoNote = videoNoteFile(thumbnail: thumbnailBytes);
      const genericVideo = FileItemSummary(
        fileId: 'file:generic-video',
        fileName: 'clip.mp4',
        mimeType: 'video/mp4',
        presentation: 'video',
        size: 8192,
        status: 'ready',
      );

      await tester.pumpWidget(
        buildSubject(
          FileTransferCard(
            transfer: transferFor(videoNote),
            isSentByMe: false,
            timeAndStatus: const Text('10:12'),
            onDownloadFile: (_) async {},
          ),
        ),
      );

      expect(
        find.byKey(const Key('video-note-bubble-file:video-note')),
        findsOneWidget,
      );
      expect(
        find.ancestor(
          of: find.byKey(const Key('video-note-bubble-file:video-note')),
          matching: find.byType(DecoratedBox),
        ),
        findsNothing,
      );

      await tester.pumpWidget(
        buildSubject(
          FileTransferCard(
            transfer: transferFor(genericVideo),
            isSentByMe: false,
            timeAndStatus: const Text('10:12'),
            onDownloadFile: (_) async {},
          ),
        ),
      );

      expect(
        find.byKey(const Key('video-note-bubble-file:generic-video')),
        findsNothing,
      );
      expect(find.text('clip.mp4'), findsOneWidget);
      expect(
        find.byKey(const Key('download-file-file:generic-video')),
        findsOneWidget,
      );
    },
  );

  testWidgets(
    'local file preview has no play affordance but circle tap invokes playback',
    (tester) async {
      var playCount = 0;
      final localPath = writeTempVideoNoteFile();
      final file = videoNoteFile(
        fileId: 'file:local-video-note',
        localPath: localPath,
        thumbnail: thumbnailBytes,
      );

      await tester.pumpWidget(
        buildSubject(
          FileTransferCard(
            transfer: transferFor(file),
            isSentByMe: false,
            timeAndStatus: const Text('10:12'),
            onPlayVideoNote: (_) async {
              playCount += 1;
            },
          ),
        ),
      );

      expect(
        find.byKey(const Key('video-note-play-file:local-video-note')),
        findsNothing,
      );
      await tester.tap(
        find.byKey(const Key('video-note-circle-file:local-video-note')),
      );
      await tester.pump();

      expect(playCount, 1);
    },
  );

  testWidgets(
    'stale local video note path shows download affordance and does not play',
    (tester) async {
      var playCount = 0;
      var downloadCount = 0;
      final missingPath =
          '${Directory.systemTemp.path}${Platform.pathSeparator}'
          'missing-video-note-${DateTime.now().microsecondsSinceEpoch}.mp4';
      final file = videoNoteFile(
        fileId: 'file:stale-video-note',
        localPath: missingPath,
        thumbnail: thumbnailBytes,
      );

      await tester.pumpWidget(
        buildSubject(
          FileTransferCard(
            transfer: transferFor(file),
            isSentByMe: false,
            timeAndStatus: const Text('10:12'),
            onPlayVideoNote: (_) async {
              playCount += 1;
            },
            onDownloadFile: (_) async {
              downloadCount += 1;
            },
          ),
        ),
      );

      expect(
        find.byKey(const Key('video-note-play-file:stale-video-note')),
        findsNothing,
      );
      await tester.tap(
        find.byKey(const Key('video-note-download-file:stale-video-note')),
      );
      await tester.pump();

      expect(playCount, 0);
      expect(downloadCount, 1);
    },
  );

  testWidgets(
    'direct bubble construction shows local preview playback and download affordance',
    (tester) async {
      BoxFit? previewFit;
      final localFile = videoNoteFile(
        fileId: 'file:host-playback',
        localPath: '/tmp/video-note.mp4',
        thumbnail: thumbnailBytes,
      );
      final remoteFile = videoNoteFile(
        fileId: 'file:host-download',
        thumbnail: thumbnailBytes,
      );

      await tester.pumpWidget(
        buildSubject(
          Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              VideoNoteMessageBubble(
                file: localFile,
                isSentByMe: false,
                timeAndStatus: const SizedBox.shrink(),
                onPlay: () async {},
                previewPlaybackView: ({fit = BoxFit.cover}) {
                  previewFit = fit;
                  return const ColoredBox(
                    key: Key('video-note-preview-playback-view'),
                    color: Colors.purple,
                  );
                },
              ),
              VideoNoteMessageBubble(
                file: remoteFile,
                isSentByMe: false,
                timeAndStatus: const SizedBox.shrink(),
                onDownload: () async {},
              ),
            ],
          ),
        ),
      );

      expect(
        find.byKey(const Key('video-note-play-file:host-playback')),
        findsNothing,
      );
      expect(
        find.byKey(const Key('video-note-preview-playback-view')),
        findsOneWidget,
      );
      expect(previewFit, BoxFit.cover);
      expect(
        find.byKey(const Key('video-note-download-file:host-download')),
        findsOneWidget,
      );
    },
  );

  testWidgets(
    'file transfer suppresses idle preview playback while another video note is active',
    (tester) async {
      var previewBuildCount = 0;
      final localPath = writeTempVideoNoteFile();
      final file = videoNoteFile(
        fileId: 'file:preview-paused',
        localPath: localPath,
        thumbnail: thumbnailBytes,
      );

      await tester.pumpWidget(
        buildSubject(
          FileTransferCard(
            transfer: transferFor(file),
            isSentByMe: false,
            timeAndStatus: const Text('10:12'),
            onPlayVideoNote: (_) async {},
            activeVideoNoteFileId: 'file:other-active-note',
            videoNotePreviewPlaybackBuilder: (file, paused, fit) {
              previewBuildCount += 1;
              return const ColoredBox(
                key: Key('video-note-preview-playback-view'),
                color: Colors.purple,
              );
            },
          ),
        ),
      );

      await tester.pump();

      expect(previewBuildCount, 0);
      expect(
        find.byKey(const Key('video-note-preview-playback-view')),
        findsNothing,
      );
      expect(
        find.byKey(const Key('video-note-thumbnail-file:preview-paused')),
        findsOneWidget,
      );
    },
  );

  testWidgets(
    'file transfer defers idle preview playback while video note is offscreen',
    (tester) async {
      var previewBuildCount = 0;
      final localPath = writeTempVideoNoteFile();
      final file = videoNoteFile(
        fileId: 'file:offscreen-preview',
        localPath: localPath,
        thumbnail: thumbnailBytes,
      );

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox.expand(
              child: Stack(
                children: [
                  Positioned(
                    top: 1200,
                    child: FileTransferCard(
                      transfer: transferFor(file),
                      isSentByMe: false,
                      timeAndStatus: const Text('10:12'),
                      onPlayVideoNote: (_) async {},
                      videoNotePreviewPlaybackBuilder: (file, paused, fit) {
                        previewBuildCount += 1;
                        return const ColoredBox(
                          key: Key('video-note-preview-playback-view'),
                          color: Colors.purple,
                        );
                      },
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      );
      await tester.pump();

      expect(previewBuildCount, 0);
      expect(
        find.byKey(const Key('video-note-preview-playback-view')),
        findsNothing,
      );
      expect(
        find.byKey(const Key('video-note-thumbnail-file:offscreen-preview')),
        findsOneWidget,
      );
    },
  );

  testWidgets('active video note grows from idle preview size', (tester) async {
    final file = videoNoteFile(
      fileId: 'file:resizing-video-note',
      localPath: '/tmp/video-note.mp4',
      thumbnail: thumbnailBytes,
    );

    BoxFit? playbackFit;
    await tester.pumpWidget(
      buildSubject(
        VideoNoteMessageBubble(
          file: file,
          isSentByMe: false,
          timeAndStatus: const Text('10:12'),
          onPlay: () async {},
          localFileAvailable: true,
        ),
      ),
    );

    final idleSize = tester.getSize(
      find.byKey(const Key('video-note-bubble-file:resizing-video-note')),
    );

    await tester.pumpWidget(
      buildSubject(
        VideoNoteMessageBubble(
          file: file,
          isSentByMe: false,
          timeAndStatus: const Text('10:12'),
          onPlay: () async {},
          active: true,
          playing: true,
          playbackView: ({fit = BoxFit.cover}) {
            playbackFit = fit;
            return const ColoredBox(
              key: Key('video-note-playback-view'),
              color: Colors.blue,
            );
          },
          localFileAvailable: true,
        ),
      ),
    );

    final activeSize = tester.getSize(
      find.byKey(const Key('video-note-bubble-file:resizing-video-note')),
    );

    expect(activeSize.width, greaterThan(idleSize.width));
    expect(activeSize.height, greaterThan(idleSize.height));
    expect(playbackFit, BoxFit.cover);
    expect(find.byKey(const Key('video-note-playback-view')), findsOneWidget);
  });

  testWidgets(
    'playing active video note hides pause icon but tap still toggles playback',
    (tester) async {
      var playTapCount = 0;
      final seekProgress = <double>[];
      final file = videoNoteFile(
        fileId: 'file:playing-video-note',
        localPath: '/tmp/video-note.mp4',
        thumbnail: thumbnailBytes,
      );

      await tester.pumpWidget(
        buildSubject(
          VideoNoteMessageBubble(
            file: file,
            isSentByMe: false,
            timeAndStatus: const Text('10:12'),
            onPlay: () async {
              playTapCount += 1;
            },
            onSeek: (progress) async {
              seekProgress.add(progress);
            },
            active: true,
            playing: true,
            progress: 0.25,
            playbackView: ({fit = BoxFit.cover}) {
              return const ColoredBox(
                key: Key('video-note-playback-view'),
                color: Colors.blue,
              );
            },
            localFileAvailable: true,
          ),
        ),
      );

      expect(find.byIcon(Icons.pause), findsNothing);

      await tester.tap(
        find.byKey(const Key('video-note-circle-file:playing-video-note')),
      );
      await tester.pump();

      expect(playTapCount, 1);

      final center = tester.getCenter(
        find.byKey(const Key('video-note-circle-file:playing-video-note')),
      );
      final gesture = await tester.startGesture(center + const Offset(0, -92));
      await gesture.moveTo(center + const Offset(92, 0));
      await gesture.up();
      await tester.pump();

      expect(seekProgress, isNotEmpty);
      expect(seekProgress.last, moreOrLessEquals(0.25, epsilon: 0.04));
    },
  );

  testWidgets('active video note duration counts down from progress', (
    tester,
  ) async {
    final file = videoNoteFile(
      fileId: 'file:countdown-video-note',
      localPath: '/tmp/video-note.mp4',
      thumbnail: thumbnailBytes,
    );

    await tester.pumpWidget(
      buildSubject(
        VideoNoteMessageBubble(
          file: file,
          isSentByMe: false,
          timeAndStatus: const Text('10:12'),
          onPlay: () async {},
          active: true,
          playing: true,
          progress: 0.5,
          playbackView: ({fit = BoxFit.cover}) {
            return const ColoredBox(color: Colors.blue);
          },
          localFileAvailable: true,
        ),
      ),
    );

    expect(
      find.descendant(
        of: find.byKey(
          const Key('video-note-duration-file:countdown-video-note'),
        ),
        matching: find.text('0:02'),
      ),
      findsOneWidget,
    );
  });

  testWidgets('video note seek drag does not trigger swipe reply', (
    tester,
  ) async {
    var replyCount = 0;
    final seekProgresses = <double>[];
    final file = videoNoteFile(
      fileId: 'file:seek-video-note',
      localPath: '/tmp/video-note.mp4',
      thumbnail: thumbnailBytes,
    );

    await tester.pumpWidget(
      buildSubject(
        SwipeReplyRow(
          alignment: Alignment.centerLeft,
          onReply: () => replyCount += 1,
          indicatorKey: const Key('video-note-reply-indicator'),
          child: VideoNoteMessageBubble(
            file: file,
            isSentByMe: false,
            timeAndStatus: const Text('10:12'),
            onPlay: () async {},
            onSeek: (progress) async {
              seekProgresses.add(progress);
            },
            active: true,
            playing: true,
            progress: 0.25,
            playbackView: ({fit = BoxFit.cover}) {
              return const ColoredBox(color: Colors.blue);
            },
            localFileAvailable: true,
          ),
        ),
      ),
    );

    final circleBox = tester.getRect(
      find.byKey(const Key('video-note-circle-file:seek-video-note')),
    );
    final gesture = await tester.startGesture(circleBox.center);
    await tester.pump();
    await gesture.moveBy(const Offset(-90, 0));
    await tester.pump();
    await gesture.up();
    await tester.pump();

    expect(seekProgresses, isNotEmpty);
    expect(replyCount, 0);
  });

  testWidgets('inactive video note swipe triggers reply gesture', (
    tester,
  ) async {
    var replyCount = 0;
    var playTapCount = 0;
    final seekProgresses = <double>[];
    final file = videoNoteFile(
      fileId: 'file:reply-video-note',
      localPath: '/tmp/video-note.mp4',
      thumbnail: thumbnailBytes,
    );

    await tester.pumpWidget(
      buildSubject(
        SwipeReplyRow(
          alignment: Alignment.centerLeft,
          onReply: () => replyCount += 1,
          indicatorKey: const Key('inactive-video-note-reply-indicator'),
          child: VideoNoteMessageBubble(
            file: file,
            isSentByMe: false,
            timeAndStatus: const Text('10:12'),
            onPlay: () async {
              playTapCount += 1;
            },
            onSeek: (progress) async {
              seekProgresses.add(progress);
            },
            localFileAvailable: true,
          ),
        ),
      ),
    );

    final circleBox = tester.getRect(
      find.byKey(const Key('video-note-circle-file:reply-video-note')),
    );
    final gesture = await tester.startGesture(circleBox.center);
    await tester.pump();
    await gesture.moveBy(const Offset(-90, 0));
    await tester.pump();
    await gesture.up();
    await tester.pump();

    expect(replyCount, 1);
    expect(playTapCount, 0);
    expect(seekProgresses, isEmpty);
  });

  testWidgets(
    'paused active video note hides play affordance and draws inset thicker progress',
    (tester) async {
      var playTapCount = 0;
      final file = videoNoteFile(
        fileId: 'file:paused-video-note',
        localPath: '/tmp/video-note.mp4',
        thumbnail: thumbnailBytes,
      );

      await tester.pumpWidget(
        buildSubject(
          VideoNoteMessageBubble(
            file: file,
            isSentByMe: false,
            timeAndStatus: const Text('10:12'),
            onPlay: () async {
              playTapCount += 1;
            },
            active: true,
            playing: false,
            progress: 0.5,
            playbackView: ({fit = BoxFit.cover}) {
              return const ColoredBox(
                key: Key('video-note-playback-view'),
                color: Colors.blue,
              );
            },
            localFileAvailable: true,
          ),
        ),
      );

      expect(find.byIcon(Icons.play_arrow), findsNothing);
      await tester.tap(
        find.byKey(const Key('video-note-circle-file:paused-video-note')),
      );
      await tester.pump();

      expect(playTapCount, 1);
      final circleSize = tester.getSize(
        find.byKey(const Key('video-note-circle-file:paused-video-note')),
      );
      final ringSize = tester.getSize(
        find.byKey(
          const Key('video-note-progress-ring-file:paused-video-note'),
        ),
      );
      final indicator = tester.widget<CircularProgressIndicator>(
        find.byKey(
          const Key('video-note-progress-indicator-file:paused-video-note'),
        ),
      );

      expect(ringSize.width, lessThan(circleSize.width));
      expect(indicator.strokeWidth, greaterThan(3));
    },
  );
}

const _onePixelPng = <int>[
  0x89,
  0x50,
  0x4E,
  0x47,
  0x0D,
  0x0A,
  0x1A,
  0x0A,
  0x00,
  0x00,
  0x00,
  0x0D,
  0x49,
  0x48,
  0x44,
  0x52,
  0x00,
  0x00,
  0x00,
  0x01,
  0x00,
  0x00,
  0x00,
  0x01,
  0x08,
  0x06,
  0x00,
  0x00,
  0x00,
  0x1F,
  0x15,
  0xC4,
  0x89,
  0x00,
  0x00,
  0x00,
  0x0A,
  0x49,
  0x44,
  0x41,
  0x54,
  0x78,
  0x9C,
  0x63,
  0x00,
  0x01,
  0x00,
  0x00,
  0x05,
  0x00,
  0x01,
  0x0D,
  0x0A,
  0x2D,
  0xB4,
  0x00,
  0x00,
  0x00,
  0x00,
  0x49,
  0x45,
  0x4E,
  0x44,
  0xAE,
  0x42,
  0x60,
  0x82,
];
