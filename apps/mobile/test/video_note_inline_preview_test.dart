import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/widgets/video_note_inline_preview.dart';

void main() {
  testWidgets('inline preview replays from the beginning after completion', (
    tester,
  ) async {
    final player = FakeInlinePreviewPlayer();

    await tester.pumpWidget(
      MaterialApp(
        home: VideoNoteInlinePreview(
          path: '/tmp/video-note.mp4',
          paused: false,
          playerFactory: () => player,
        ),
      ),
    );
    await tester.pump();

    expect(player.openedPaths, ['/tmp/video-note.mp4']);
    expect(player.playCount, 1);

    player.complete();
    await tester.pump();
    await tester.pump();

    expect(player.seekPositions, [Duration.zero]);
    expect(player.playCount, 2);
  });

  testWidgets('inline preview does not replay while paused', (tester) async {
    final player = FakeInlinePreviewPlayer();

    await tester.pumpWidget(
      MaterialApp(
        home: VideoNoteInlinePreview(
          path: '/tmp/video-note.mp4',
          paused: true,
          playerFactory: () => player,
        ),
      ),
    );
    await tester.pump();

    expect(player.pauseCount, 1);

    player.complete();
    await tester.pump();
    await tester.pump();

    expect(player.seekPositions, isEmpty);
    expect(player.playCount, 0);
  });
}

class FakeInlinePreviewPlayer implements VideoNoteInlinePreviewPlayer {
  final completedController = StreamController<void>.broadcast();
  final openedPaths = <String>[];
  final seekPositions = <Duration>[];
  int playCount = 0;
  int pauseCount = 0;
  int stopCount = 0;
  int disposeCount = 0;

  @override
  Stream<void> get completed => completedController.stream;

  @override
  Widget buildView({BoxFit fit = BoxFit.cover}) {
    return const ColoredBox(
      key: Key('inline-preview-view'),
      color: Colors.teal,
    );
  }

  @override
  Future<void> open(String path) async {
    openedPaths.add(path);
  }

  @override
  Future<void> pause() async {
    pauseCount += 1;
  }

  @override
  Future<void> play() async {
    playCount += 1;
  }

  @override
  Future<void> seek(Duration position) async {
    seekPositions.add(position);
  }

  @override
  Future<void> stop() async {
    stopCount += 1;
  }

  @override
  Future<void> dispose() async {
    disposeCount += 1;
    await completedController.close();
  }

  void complete() {
    completedController.add(null);
  }
}
