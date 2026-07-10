import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/voice/voice_playback_controller.dart';
import 'package:hognet_mobile/src/voice/voice_playback_service.dart';

void main() {
  const firstFile = FileItemSummary(
    fileId: 'file:first',
    fileName: 'first.m4a',
    mimeType: 'audio/mp4',
    presentation: 'voice',
    size: 1024,
    localPath: '/tmp/first.m4a',
    status: 'ready',
    voiceDurationMillis: 4000,
  );
  const secondFile = FileItemSummary(
    fileId: 'file:second',
    fileName: 'second.m4a',
    mimeType: 'audio/mp4',
    presentation: 'voice',
    size: 1024,
    localPath: '/tmp/second.m4a',
    status: 'ready',
    voiceDurationMillis: 3000,
  );
  const firstTrack = VoicePlaybackTrack(
    contactUserId: 'user:friend',
    contactDisplayName: 'Friend',
    messageId: 'message:first',
    messageCreatedAtMillis: 1,
    file: firstFile,
  );
  const secondTrack = VoicePlaybackTrack(
    contactUserId: 'user:friend',
    contactDisplayName: 'Friend',
    messageId: 'message:second',
    messageCreatedAtMillis: 2,
    file: secondFile,
  );

  test('stop and hide disposes handle when stop fails', () async {
    final service = FakeVoicePlaybackService();
    final controller = VoicePlaybackController(service: service);

    await controller.playOrToggle(track: firstTrack, queue: const [firstTrack]);
    final handle = service.handles.single
      ..stopError = StateError('stop failed');

    await expectLater(controller.stopAndHide(), throwsStateError);

    expect(controller.value.track, isNull);
    expect(handle.stopCount, 1);
    expect(handle.disposeCount, 1);
  });

  test('initial speed is exposed and applied to opened handles', () async {
    final service = FakeVoicePlaybackService();
    final controller = VoicePlaybackController(
      service: service,
      initialSpeed: 1.5,
    );

    expect(controller.value.speed, 1.5);

    await controller.playOrToggle(track: firstTrack, queue: const [firstTrack]);

    expect(service.handles.single.speed, 1.5);
    expect(controller.value.speed, 1.5);
  });

  test('speed changes notify persistence callback', () async {
    final savedSpeeds = <double>[];
    final service = FakeVoicePlaybackService();
    final controller = VoicePlaybackController(
      service: service,
      onSpeedChanged: (speed) async {
        savedSpeeds.add(speed);
      },
    );

    await controller.cycleSpeed();
    await Future<void>.delayed(Duration.zero);

    expect(controller.value.speed, 1.5);
    expect(savedSpeeds, [1.5]);

    await controller.playOrToggle(track: firstTrack, queue: const [firstTrack]);
    await controller.cycleSpeed();
    await Future<void>.delayed(Duration.zero);

    expect(service.handles.single.speed, 2.0);
    expect(savedSpeeds, [1.5, 2.0]);
  });

  test('completion hides player when next voice fails to open', () async {
    final service = FakeVoicePlaybackService()
      ..openErrors['/tmp/second.m4a'] = StateError('open failed');
    final controller = VoicePlaybackController(service: service);

    await controller.playOrToggle(
      track: firstTrack,
      queue: const [firstTrack, secondTrack],
    );

    service.handles.single.complete();
    await Future<void>.delayed(Duration.zero);
    await Future<void>.delayed(Duration.zero);

    expect(service.openedPaths, ['/tmp/first.m4a', '/tmp/second.m4a']);
    expect(controller.value.track, isNull);
    expect(service.handles.single.disposeCount, 1);
  });

  test(
    'completion waits for previous handle disposal before next voice',
    () async {
      final service = FakeVoicePlaybackService();
      final controller = VoicePlaybackController(service: service);

      await controller.playOrToggle(
        track: firstTrack,
        queue: const [firstTrack, secondTrack],
      );
      final firstHandle = service.handles.single;
      final disposeCompleter = Completer<void>();
      firstHandle.disposeCompleters.add(disposeCompleter);

      firstHandle.complete();
      await Future<void>.delayed(Duration.zero);
      await Future<void>.delayed(Duration.zero);

      expect(service.openedPaths, ['/tmp/first.m4a']);
      expect(firstHandle.stopCount, 1);
      expect(firstHandle.disposeCount, 1);

      disposeCompleter.complete();
      await Future<void>.delayed(Duration.zero);
      await Future<void>.delayed(Duration.zero);

      expect(service.openedPaths, ['/tmp/first.m4a', '/tmp/second.m4a']);
    },
  );

  test(
    'overlapping seek start opens one player and uses latest position',
    () async {
      final service = FakeVoicePlaybackService();
      final controller = VoicePlaybackController(service: service);

      await controller.playOrToggle(
        track: secondTrack,
        queue: const [firstTrack, secondTrack],
      );
      final originalHandle = service.handles.single;

      final pendingOpen = Completer<FakeVoicePlaybackHandle>();
      service.openCompleters.add(pendingOpen);

      final firstSeek = controller.seek(
        track: firstTrack,
        queue: const [firstTrack, secondTrack],
        progress: 0.25,
      );
      await Future<void>.delayed(Duration.zero);

      final latestSeek = controller.seek(
        track: firstTrack,
        queue: const [firstTrack, secondTrack],
        progress: 0.5,
      );
      await Future<void>.delayed(Duration.zero);

      expect(service.openedPaths, ['/tmp/second.m4a', '/tmp/first.m4a']);

      final latestHandle = FakeVoicePlaybackHandle();
      pendingOpen.complete(latestHandle);
      await Future.wait([firstSeek, latestSeek]);

      expect(originalHandle.stopCount, 1);
      expect(originalHandle.disposeCount, 1);
      expect(latestHandle.playCount, 1);
      expect(latestHandle.seekPositions, [const Duration(milliseconds: 2000)]);
      expect(controller.value.track?.fileId, 'file:first');
    },
  );

  test('active voice seek keeps only one backend seek in flight', () async {
    final service = FakeVoicePlaybackService();
    final controller = VoicePlaybackController(service: service);

    await controller.playOrToggle(
      track: firstTrack,
      queue: const [firstTrack, secondTrack],
    );
    final handle = service.handles.single;
    final pendingSeek = Completer<void>();
    handle.seekCompleters.add(pendingSeek);

    final firstSeek = controller.seek(
      track: firstTrack,
      queue: const [firstTrack, secondTrack],
      progress: 0.25,
    );
    await Future<void>.delayed(Duration.zero);

    final latestSeek = controller.seek(
      track: firstTrack,
      queue: const [firstTrack, secondTrack],
      progress: 0.5,
    );
    await Future<void>.delayed(Duration.zero);

    expect(handle.seekPositions, [const Duration(milliseconds: 1000)]);
    expect(controller.value.position, const Duration(milliseconds: 2000));

    pendingSeek.complete();
    await Future.wait([firstSeek, latestSeek]);

    expect(handle.seekPositions, [
      const Duration(milliseconds: 1000),
      const Duration(milliseconds: 2000),
    ]);
    expect(controller.value.position, const Duration(milliseconds: 2000));
  });

  test('stale start cannot play after another voice is requested', () async {
    final service = FakeVoicePlaybackService();
    final controller = VoicePlaybackController(service: service);
    final staleOpen = Completer<FakeVoicePlaybackHandle>();
    final latestOpen = Completer<FakeVoicePlaybackHandle>();
    service.openCompleters.addAll([staleOpen, latestOpen]);

    final staleStart = controller.playOrToggle(
      track: firstTrack,
      queue: const [firstTrack, secondTrack],
    );
    await Future<void>.delayed(Duration.zero);

    final latestStart = controller.playOrToggle(
      track: secondTrack,
      queue: const [firstTrack, secondTrack],
    );
    await Future<void>.delayed(Duration.zero);

    final staleHandle = FakeVoicePlaybackHandle();
    staleOpen.complete(staleHandle);
    await staleStart;

    expect(staleHandle.playCount, 0);
    expect(staleHandle.stopCount, 1);
    expect(staleHandle.disposeCount, 1);

    final latestHandle = FakeVoicePlaybackHandle();
    latestOpen.complete(latestHandle);
    await latestStart;

    expect(latestHandle.playCount, 1);
    expect(controller.value.track?.fileId, 'file:second');
  });
}

class FakeVoicePlaybackService implements VoicePlaybackService {
  final List<String> openedPaths = [];
  final List<FakeVoicePlaybackHandle> handles = [];
  final Map<String, Object> openErrors = {};
  final List<Completer<FakeVoicePlaybackHandle>> openCompleters = [];

  @override
  Future<bool> isAvailable() async => true;

  @override
  Future<VoicePlaybackHandle> open(String path) async {
    openedPaths.add(path);
    final error = openErrors[path];
    if (error != null) {
      throw error;
    }
    if (openCompleters.isNotEmpty) {
      final handle = await openCompleters.removeAt(0).future;
      handles.add(handle);
      return handle;
    }
    final handle = FakeVoicePlaybackHandle();
    handles.add(handle);
    return handle;
  }
}

class FakeVoicePlaybackHandle implements VoicePlaybackHandle {
  final _positionController = StreamController<Duration>.broadcast();
  final _playingController = StreamController<bool>.broadcast();
  final _completedController = StreamController<void>.broadcast();
  Object? stopError;
  int playCount = 0;
  int stopCount = 0;
  int disposeCount = 0;
  double speed = 1.0;
  final List<Duration> seekPositions = [];
  final List<Completer<void>> seekCompleters = [];
  final List<Completer<void>> disposeCompleters = [];

  @override
  Stream<Duration> get position => _positionController.stream;

  @override
  Stream<bool> get playing => _playingController.stream;

  @override
  Stream<void> get completed => _completedController.stream;

  @override
  Future<void> play() async {
    playCount += 1;
    _playingController.add(true);
  }

  @override
  Future<void> pause() async {
    _playingController.add(false);
  }

  @override
  Future<void> seek(Duration position) async {
    seekPositions.add(position);
    if (seekCompleters.isNotEmpty) {
      await seekCompleters.removeAt(0).future;
    }
    _positionController.add(position);
  }

  @override
  Future<void> setSpeed(double speed) async {
    this.speed = speed;
  }

  @override
  Future<void> stop() async {
    stopCount += 1;
    final error = stopError;
    if (error != null) {
      throw error;
    }
    _playingController.add(false);
  }

  @override
  Future<void> dispose() async {
    disposeCount += 1;
    if (disposeCompleters.isNotEmpty) {
      await disposeCompleters.removeAt(0).future;
    }
    await _positionController.close();
    await _playingController.close();
    await _completedController.close();
  }

  void complete() {
    _completedController.add(null);
  }
}
