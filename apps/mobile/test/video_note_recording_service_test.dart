import 'dart:async';
import 'dart:io';

import 'package:camera/camera.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:easy_video_editor/easy_video_editor.dart';
import 'package:hognet_mobile/src/video_note/default_video_note_services.dart';
import 'package:hognet_mobile/src/video_note/video_note_recording_service.dart';
import 'package:image/image.dart' as image;

void main() {
  test('disabled service reports unavailable and refuses to start', () async {
    const service = DisabledVideoNoteRecordingService();

    expect(await service.isAvailable(), isFalse);
    expect(service.start, throwsStateError);
  });

  test('recorded video note builds video note file transfer input', () {
    final thumbnailBytes = Uint8List.fromList([1, 2, 3, 4]);
    final recorded = RecordedVideoNoteMessage(
      path: '/tmp/hognet-video-note.mp4',
      fileName: 'hognet-video-note.mp4',
      mimeType: videoNoteMimeType,
      sizeBytes: 4096,
      durationMillis: 2500,
      width: videoNoteThumbnailDimension,
      height: videoNoteThumbnailDimension,
      thumbnailMimeType: videoNoteThumbnailJpegMimeType,
      thumbnailBytes: thumbnailBytes,
    );

    final input = recorded.toFileTransferInput();

    expect(input.path, recorded.path);
    expect(input.fileName, recorded.fileName);
    expect(input.mimeType, videoNoteMimeType);
    expect(input.presentation, 'video_note');
    expect(input.videoNote?.durationMillis, recorded.durationMillis);
    expect(input.videoNote?.width, recorded.width);
    expect(input.videoNote?.height, recorded.height);
    expect(input.videoNoteThumbnail?.mimeType, recorded.thumbnailMimeType);
    expect(input.videoNoteThumbnail?.width, videoNoteThumbnailDimension);
    expect(input.videoNoteThumbnail?.height, videoNoteThumbnailDimension);
    expect(input.videoNoteThumbnail?.bytes, same(thumbnailBytes));
    expect(input.voice, isNull);
  });

  test('desktop factory disables video note recording', () async {
    for (final platform in [
      TargetPlatform.linux,
      TargetPlatform.macOS,
      TargetPlatform.windows,
    ]) {
      final service = createVideoNoteRecordingServiceForPlatform(
        platform: platform,
      );

      expect(service, isA<DisabledVideoNoteRecordingService>());
      expect(await service.isAvailable(), isFalse);
    }
  });

  test('video note metadata dimension uses square crop side', () {
    expect(normalizedVideoNoteSquareDimensionForMetadata(480, 480), 480);
    expect(normalizedVideoNoteSquareDimensionForMetadata(1920, 1080), 1080);
    expect(normalizedVideoNoteSquareDimensionForMetadata(720, 1280), 720);
    expect(normalizedVideoNoteSquareDimensionForMetadata(0, 480), 0);
  });

  test('thumbnail encoding center-crops raw frames instead of stretching', () {
    final frame = VideoFrame(
      width: 4,
      height: 2,
      positionMs: 0,
      bytes: Uint8List.fromList([
        255, 0, 0, 255, // cropped out
        0, 255, 0, 255,
        0, 0, 255, 255,
        255, 255, 0, 255, // cropped out
        255, 0, 0, 255, // cropped out
        0, 255, 0, 255,
        0, 0, 255, 255,
        255, 255, 0, 255, // cropped out
      ]),
    );

    final bytes = encodeSquareVideoNoteThumbnailForTest(frame, quality: 100);
    final decoded = image.decodeJpg(bytes)!;
    final left = decoded.getPixel(32, 64);
    final right = decoded.getPixel(96, 64);

    expect(decoded.width, videoNoteThumbnailDimension);
    expect(decoded.height, videoNoteThumbnailDimension);
    expect(left.g, greaterThan(left.r));
    expect(left.g, greaterThan(left.b));
    expect(right.b, greaterThan(right.r));
    expect(right.b, greaterThan(right.g));
  });

  test('auto stopping session stops delegate at max duration', () async {
    void Function()? triggerAutoStop;
    final delegate = _FakeVideoNoteRecordingSession(
      recorded: _recordedVideoNote(path: '/tmp/auto-stop.mp4'),
    );
    final session = AutoStoppingVideoNoteRecordingSession(
      delegate: delegate,
      maxDuration: const Duration(milliseconds: 60),
      timerFactory: (duration, callback) {
        expect(duration, const Duration(milliseconds: 60));
        triggerAutoStop = callback;
        return _FakeVideoNoteTimer();
      },
    );

    triggerAutoStop!();
    final recorded = await session.finished;

    expect(recorded?.path, '/tmp/auto-stop.mp4');
    expect(delegate.stopCount, 1);
    expect(delegate.cancelCount, 0);
  });

  test('auto stopping session routes stop errors through finished', () async {
    void Function()? triggerAutoStop;
    final stopError = StateError('normalization failed');
    final delegate = _FakeVideoNoteRecordingSession(stopError: stopError);
    final session = AutoStoppingVideoNoteRecordingSession(
      delegate: delegate,
      maxDuration: const Duration(milliseconds: 60),
      timerFactory: (_, callback) {
        triggerAutoStop = callback;
        return _FakeVideoNoteTimer();
      },
    );

    final finishedExpectation = expectLater(
      session.finished,
      throwsA(same(stopError)),
    );

    triggerAutoStop!();

    await finishedExpectation;
    expect(delegate.stopCount, 1);
  });

  test(
    'camera session closes elapsed stream when stop recording fails',
    () async {
      final directory = await Directory.systemTemp.createTemp(
        'hognet-video-note-test-',
      );
      addTearDown(() async {
        if (await directory.exists()) {
          await directory.delete(recursive: true);
        }
      });
      final stopError = StateError('camera stop failed');
      final controller = _FakeVideoNoteRecordingController(
        stopError: stopError,
      );
      final session = CameraVideoNoteRecordingSession(
        controller,
        const [],
        directory,
        _UnusedVideoNoteRecordingNormalizer(),
      )..begin();

      final finishedExpectation = expectLater(
        session.finished,
        throwsA(same(stopError)),
      );
      final elapsedDoneExpectation = expectLater(
        session.elapsedMillis,
        emitsDone,
      );

      await expectLater(session.stop(), throwsA(same(stopError)));
      await finishedExpectation;
      await elapsedDoneExpectation;

      expect(controller.disposed, isTrue);
    },
  );

  test('camera session exposes and invokes live camera switching', () async {
    final directory = await Directory.systemTemp.createTemp(
      'hognet-video-note-test-',
    );
    addTearDown(() async {
      if (await directory.exists()) {
        await directory.delete(recursive: true);
      }
    });
    final controller = _FakeVideoNoteRecordingController(
      lensDirection: CameraLensDirection.front,
    );
    final session = CameraVideoNoteRecordingSession(
      controller,
      const [
        CameraDescription(
          name: 'front',
          lensDirection: CameraLensDirection.front,
          sensorOrientation: 0,
        ),
        CameraDescription(
          name: 'back',
          lensDirection: CameraLensDirection.back,
          sensorOrientation: 0,
        ),
      ],
      directory,
      _UnusedVideoNoteRecordingNormalizer(),
    )..begin();
    addTearDown(session.cancel);

    expect(session.canSwitchCamera, isTrue);

    await session.switchCamera();

    expect(controller.setDescriptions.single.name, 'back');
  });

  test('front camera recording asks normalizer to mirror output', () async {
    final directory = await Directory.systemTemp.createTemp(
      'hognet-video-note-test-',
    );
    addTearDown(() async {
      if (await directory.exists()) {
        await directory.delete(recursive: true);
      }
    });
    final recordedFile = File('${directory.path}/raw-video-note.mp4')
      ..writeAsBytesSync([1, 2, 3]);
    final controller = _FakeVideoNoteRecordingController(
      lensDirection: CameraLensDirection.front,
      recordedPath: recordedFile.path,
    );
    final normalizer = _RecordingVideoNoteNormalizer();
    final session = CameraVideoNoteRecordingSession(
      controller,
      const [],
      directory,
      normalizer,
    )..begin();
    await Future<void>.delayed(
      const Duration(milliseconds: minVideoNoteDurationMillis + 20),
    );

    await session.stop();

    expect(normalizer.mirrorHorizontally, isTrue);
  });

  test(
    'recorded video note ownership deletes file when transfer returns null',
    () async {
      final directory = await Directory.systemTemp.createTemp(
        'hognet-video-note-test-',
      );
      addTearDown(() async {
        if (await directory.exists()) {
          await directory.delete(recursive: true);
        }
      });
      final file = File('${directory.path}/video-note.mp4')
        ..writeAsBytesSync([1, 2, 3]);
      final recorded = _recordedVideoNote(path: file.path);

      final result = await transferRecordedVideoNoteOwnership<int>(
        recorded: recorded,
        transfer: () async => null,
      );

      expect(result, isNull);
      expect(await file.exists(), isFalse);
    },
  );

  test(
    'recorded video note ownership deletes file when transfer throws',
    () async {
      final directory = await Directory.systemTemp.createTemp(
        'hognet-video-note-test-',
      );
      addTearDown(() async {
        if (await directory.exists()) {
          await directory.delete(recursive: true);
        }
      });
      final file = File('${directory.path}/video-note.mp4')
        ..writeAsBytesSync([1, 2, 3]);
      final recorded = _recordedVideoNote(path: file.path);

      await expectLater(
        transferRecordedVideoNoteOwnership<int>(
          recorded: recorded,
          transfer: () async => throw StateError('offer failed'),
        ),
        throwsStateError,
      );

      expect(await file.exists(), isFalse);
    },
  );

  test(
    'recorded video note ownership keeps file when transfer succeeds',
    () async {
      final directory = await Directory.systemTemp.createTemp(
        'hognet-video-note-test-',
      );
      addTearDown(() async {
        if (await directory.exists()) {
          await directory.delete(recursive: true);
        }
      });
      final file = File('${directory.path}/video-note.mp4')
        ..writeAsBytesSync([1, 2, 3]);
      final recorded = _recordedVideoNote(path: file.path);

      final result = await transferRecordedVideoNoteOwnership<int>(
        recorded: recorded,
        transfer: () async => 1,
      );

      expect(result, 1);
      expect(await file.exists(), isTrue);
    },
  );
}

RecordedVideoNoteMessage _recordedVideoNote({required String path}) {
  return RecordedVideoNoteMessage(
    path: path,
    fileName: 'video-note.mp4',
    mimeType: videoNoteMimeType,
    sizeBytes: 3,
    durationMillis: minVideoNoteDurationMillis,
    width: videoNoteThumbnailDimension,
    height: videoNoteThumbnailDimension,
    thumbnailMimeType: videoNoteThumbnailJpegMimeType,
    thumbnailBytes: Uint8List.fromList([1, 2, 3]),
  );
}

class _FakeVideoNoteRecordingSession implements VideoNoteRecordingSession {
  _FakeVideoNoteRecordingSession({this.recorded, this.stopError});

  final RecordedVideoNoteMessage? recorded;
  final Object? stopError;
  final _elapsedMillis = StreamController<int>.broadcast();
  final _finished = Completer<RecordedVideoNoteMessage?>();
  int stopCount = 0;
  int cancelCount = 0;

  @override
  Stream<int> get elapsedMillis => _elapsedMillis.stream;

  @override
  Future<RecordedVideoNoteMessage?> get finished => _finished.future;

  @override
  Widget get preview => const SizedBox.shrink();

  @override
  double get previewAspectRatio => 1;

  @override
  bool get canSwitchCamera => false;

  @override
  Future<void> switchCamera() async {}

  @override
  Future<void> setScreenLightEnabled(bool enabled) async {}

  @override
  Future<RecordedVideoNoteMessage?> stop() async {
    stopCount += 1;
    final error = stopError;
    if (error != null) {
      throw error;
    }
    if (!_finished.isCompleted) {
      _finished.complete(recorded);
    }
    return recorded;
  }

  @override
  Future<void> cancel() async {
    cancelCount += 1;
    if (!_finished.isCompleted) {
      _finished.complete(null);
    }
  }
}

class _FakeVideoNoteTimer implements VideoNoteTimer {
  @override
  void cancel() {}
}

class _FakeVideoNoteRecordingController
    implements VideoNoteRecordingController {
  _FakeVideoNoteRecordingController({
    this.stopError,
    this.recordedPath = '/tmp/video-note.mp4',
    this.lensDirection = CameraLensDirection.back,
  });

  final Object? stopError;
  final String recordedPath;
  CameraLensDirection lensDirection;
  final List<CameraDescription> setDescriptions = [];
  bool disposed = false;

  @override
  Widget get preview => const SizedBox.shrink();

  @override
  double get previewAspectRatio => 1;

  @override
  bool get isRecordingVideo => true;

  @override
  CameraLensDirection get cameraLensDirection => lensDirection;

  @override
  Future<void> initialize() async {}

  @override
  Future<void> prepareForVideoRecording() async {}

  @override
  Future<void> startVideoRecording() async {}

  @override
  Future<void> setDescription(CameraDescription description) async {
    setDescriptions.add(description);
    lensDirection = description.lensDirection;
  }

  @override
  Future<VideoNoteRecordingFile> stopVideoRecording() async {
    final error = stopError;
    if (error != null) {
      throw error;
    }
    return VideoNoteRecordingFile(path: recordedPath);
  }

  @override
  Future<void> dispose() async {
    disposed = true;
  }
}

class _UnusedVideoNoteRecordingNormalizer
    implements VideoNoteRecordingNormalizer {
  @override
  Future<RecordedVideoNoteMessage?> normalize({
    required String sourcePath,
    required String outputPath,
    required int durationMillis,
    required bool mirrorHorizontally,
  }) {
    throw StateError('normalizer should not be called');
  }
}

class _RecordingVideoNoteNormalizer implements VideoNoteRecordingNormalizer {
  bool? mirrorHorizontally;

  @override
  Future<RecordedVideoNoteMessage?> normalize({
    required String sourcePath,
    required String outputPath,
    required int durationMillis,
    required bool mirrorHorizontally,
  }) async {
    this.mirrorHorizontally = mirrorHorizontally;
    return _recordedVideoNote(path: outputPath);
  }
}
