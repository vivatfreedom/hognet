import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/app.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/video_note/video_note_playback_service.dart';
import 'package:hognet_mobile/src/video_note/video_note_playback_visibility.dart';

void main() {
  test(
    'initial speed is exposed and applied to opened video handles',
    () async {
      final service = FakeVideoNotePlaybackService();
      final controller = VideoNotePlaybackController(
        service: service,
        initialSpeed: 1.5,
      );

      expect(controller.value.speed, 1.5);

      await controller.playOrToggle(
        fileId: 'file:video-note',
        localPath: '/tmp/video-note.mp4',
        duration: const Duration(seconds: 5),
      );

      expect(service.handles.single.speed, 1.5);
      expect(controller.value.speed, 1.5);
    },
  );

  test('video note speed cycles on the active handle', () async {
    final service = FakeVideoNotePlaybackService();
    final savedSpeeds = <double>[];
    final controller = VideoNotePlaybackController(
      service: service,
      onSpeedChanged: (speed) async {
        savedSpeeds.add(speed);
      },
    );

    await controller.playOrToggle(
      fileId: 'file:video-note',
      localPath: '/tmp/video-note.mp4',
      duration: const Duration(seconds: 5),
    );

    await controller.cycleSpeed();

    expect(service.handles.single.speed, 1.5);
    expect(controller.value.speed, 1.5);
    expect(savedSpeeds, [1.5]);
  });

  test('stopPlayback stops current handle and resets state', () async {
    final service = FakeVideoNotePlaybackService();
    final controller = VideoNotePlaybackController(service: service);

    await controller.playOrToggle(
      fileId: 'file:video-note',
      localPath: '/tmp/video-note.mp4',
      duration: const Duration(seconds: 5),
    );

    expect(controller.value.activeFileId, 'file:video-note');
    expect(controller.value.playing, isTrue);

    await controller.stopPlayback();

    expect(controller.value.activeFileId, isNull);
    expect(controller.value.playing, isFalse);
    expect(service.handles.single.stopCount, 1);
    expect(service.handles.single.disposeCount, 1);
  });

  test('seek moves active video note playback to requested progress', () async {
    final service = FakeVideoNotePlaybackService();
    final controller = VideoNotePlaybackController(service: service);

    await controller.playOrToggle(
      fileId: 'file:video-note',
      localPath: '/tmp/video-note.mp4',
      duration: const Duration(seconds: 8),
    );

    await controller.seek(fileId: 'file:video-note', progress: 0.375);

    expect(service.handles.single.seekPositions, [
      const Duration(milliseconds: 3000),
    ]);
    expect(controller.value.position, const Duration(milliseconds: 3000));
  });

  test(
    'disposing one controller keeps shared playback service usable',
    () async {
      final service = FakeVideoNotePlaybackService();
      final firstController = VideoNotePlaybackController(service: service);

      await firstController.playOrToggle(
        fileId: 'file:video-note',
        localPath: '/tmp/video-note.mp4',
        duration: const Duration(seconds: 5),
      );
      firstController.dispose();
      await Future<void>.delayed(Duration.zero);

      final secondController = VideoNotePlaybackController(service: service);
      addTearDown(secondController.dispose);

      expect(service.disposeCount, 0);
      expect(await secondController.isAvailable(), isTrue);
    },
  );

  test('app owner disposal disposes shared playback service', () async {
    final service = FakeVideoNotePlaybackService();

    await disposeAppVideoNotePlaybackService(service);

    expect(service.disposeCount, 1);
    expect(await service.isAvailable(), isFalse);
  });

  test('visible message helper only matches active file ids still present', () {
    const visibleVideoNote = ChatMessageSummary(
      messageId: 'message:1',
      senderUserId: 'alice',
      recipientUserId: 'bob',
      text: '',
      createdAtMillis: 1,
      isOutgoing: false,
      deliveryStatus: 'delivered',
      fileTransfer: FileTransferSummary(
        transferId: 'transfer:1',
        messageId: 'message:1',
        contactUserId: 'alice',
        direction: 'incoming',
        status: 'ready',
        presentation: 'video_note',
        totalSize: 10,
        createdAtMillis: 1,
        readyAtMillis: 1,
        expiresAtMillis: null,
        files: [
          FileItemSummary(
            fileId: 'file:visible',
            fileName: 'note.mp4',
            mimeType: 'video/mp4',
            presentation: 'video_note',
            size: 10,
            status: 'ready',
          ),
        ],
      ),
    );

    expect(
      visibleMessagesContainFileId([visibleVideoNote], 'file:visible'),
      isTrue,
    );
    expect(
      visibleMessagesContainFileId([visibleVideoNote], 'file:hidden'),
      isFalse,
    );
  });
}

class FakeVideoNotePlaybackService
    implements VideoNotePlaybackService, DisposableVideoNotePlaybackService {
  final List<FakeVideoNotePlaybackHandle> handles = [];
  int disposeCount = 0;
  bool disposed = false;

  @override
  Future<bool> isAvailable() async => !disposed;

  @override
  Future<VideoNotePlaybackHandle> open(String path) async {
    if (disposed) {
      throw StateError('disposed');
    }
    final handle = FakeVideoNotePlaybackHandle();
    handles.add(handle);
    return handle;
  }

  @override
  Future<void> disposePlaybackService() async {
    disposeCount += 1;
    disposed = true;
  }
}

class FakeVideoNotePlaybackHandle implements VideoNotePlaybackHandle {
  final positionController = StreamController<Duration>.broadcast();
  final playingController = StreamController<bool>.broadcast();
  final completedController = StreamController<void>.broadcast();
  int stopCount = 0;
  int disposeCount = 0;
  double speed = 1.0;
  final List<Duration> seekPositions = [];

  @override
  Stream<Duration> get position => positionController.stream;

  @override
  Stream<bool> get playing => playingController.stream;

  @override
  Stream<void> get completed => completedController.stream;

  @override
  Widget buildView({BoxFit fit = BoxFit.cover}) {
    return const SizedBox.shrink();
  }

  @override
  Future<void> play() async {}

  @override
  Future<void> pause() async {}

  @override
  Future<void> setSpeed(double speed) async {
    this.speed = speed;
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
    await positionController.close();
    await playingController.close();
    await completedController.close();
  }
}
