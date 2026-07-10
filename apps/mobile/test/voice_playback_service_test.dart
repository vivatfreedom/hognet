import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/voice/voice_playback_service.dart';
import 'package:just_audio_media_kit/just_audio_media_kit.dart';

void main() {
  test('disabled playback service reports unavailable', () async {
    const service = DisabledVoicePlaybackService();

    expect(await service.isAvailable(), isFalse);
  });

  test('just audio service caps media kit voice buffer size', () async {
    JustAudioMediaKit.bufferSize = 32 * 1024 * 1024;
    final service = JustAudioVoicePlaybackService(
      playerFactory: FakeVoiceAudioPlayer.new,
    );

    await service.open('/tmp/voice.m4a');

    expect(JustAudioMediaKit.bufferSize, 512 * 1024);

    await service.disposePlaybackService();
  });

  test('just audio service disposes player when opening file fails', () async {
    final player = FakeVoiceAudioPlayer(error: StateError('open failed'));
    final service = JustAudioVoicePlaybackService(playerFactory: () => player);

    await expectLater(service.open('/tmp/missing.m4a'), throwsStateError);

    expect(player.disposed, isTrue);
  });

  test('just audio service forwards playback lifecycle calls', () async {
    final player = FakeVoiceAudioPlayer();
    final service = JustAudioVoicePlaybackService(playerFactory: () => player);

    final handle = await service.open('/tmp/voice.m4a');
    await handle.play();
    await handle.pause();
    await handle.seek(const Duration(milliseconds: 1200));
    await handle.setSpeed(1.5);
    await handle.stop();
    await handle.dispose();

    expect(player.filePath, '/tmp/voice.m4a');
    expect(player.playCount, 1);
    expect(player.pauseCount, 1);
    expect(player.seekPosition, const Duration(milliseconds: 1200));
    expect(player.speed, 1.5);
    expect(player.stopCount, 1);
    expect(player.disposed, isTrue);

    await service.disposePlaybackService();
  });

  test(
    'just audio service disposes previous player before opening next file',
    () async {
      final firstPlayer = FakeVoiceAudioPlayer();
      final secondPlayer = FakeVoiceAudioPlayer();
      final players = [firstPlayer, secondPlayer];
      final service = JustAudioVoicePlaybackService(
        playerFactory: () => players.removeAt(0),
      );

      final firstHandle = await service.open('/tmp/first.m4a');
      final secondHandle = await service.open('/tmp/second.m4a');
      await secondHandle.play();

      expect(firstPlayer.filePaths, ['/tmp/first.m4a']);
      expect(firstPlayer.stopCount, 1);
      expect(firstPlayer.disposed, isTrue);
      expect(secondPlayer.filePaths, ['/tmp/second.m4a']);
      expect(secondPlayer.playCount, 1);

      await firstHandle.play();

      expect(firstPlayer.playCount, 0);

      await service.disposePlaybackService();
    },
  );

  test('stale just audio handles cannot control the active player', () async {
    final firstPlayer = FakeVoiceAudioPlayer();
    final secondPlayer = FakeVoiceAudioPlayer();
    final players = [firstPlayer, secondPlayer];
    final service = JustAudioVoicePlaybackService(
      playerFactory: () => players.removeAt(0),
    );

    final firstHandle = await service.open('/tmp/first.m4a');
    final secondHandle = await service.open('/tmp/second.m4a');

    await firstHandle.play();
    await firstHandle.stop();
    await secondHandle.play();

    expect(firstPlayer.playCount, 0);
    expect(firstPlayer.stopCount, 1);
    expect(secondPlayer.playCount, 1);

    await service.disposePlaybackService();
  });

  test('just audio service exposes completion events', () async {
    final player = FakeVoiceAudioPlayer();
    final service = JustAudioVoicePlaybackService(playerFactory: () => player);

    final handle = await service.open('/tmp/voice.m4a');
    final completion = expectLater(handle.completed, emits(null));

    player.complete();

    await completion;
    await service.disposePlaybackService();
  });

  test('media kit service reuses one player between files', () async {
    final player = FakeVoiceAudioPlayer();
    var createdPlayers = 0;
    final service = MediaKitVoicePlaybackService(
      playerFactory: () {
        createdPlayers += 1;
        return player;
      },
    );

    final firstHandle = await service.open('/tmp/first.m4a');
    final secondHandle = await service.open('/tmp/second.m4a');
    await secondHandle.play();
    await firstHandle.play();

    expect(createdPlayers, 1);
    expect(player.filePaths, ['/tmp/first.m4a', '/tmp/second.m4a']);
    expect(player.playCount, 1);
    expect(player.disposed, isFalse);

    await service.disposePlaybackService();

    expect(player.disposed, isTrue);
  });

  test('media kit service stops handle without disposing reused player', () async {
    final player = FakeVoiceAudioPlayer();
    final service = MediaKitVoicePlaybackService(playerFactory: () => player);

    final handle = await service.open('/tmp/voice.m4a');
    await handle.dispose();

    expect(player.stopCount, 2);
    expect(player.disposed, isFalse);

    await service.disposePlaybackService();

    expect(player.disposed, isTrue);
  });

  test('media kit service filters stale handle stream events', () async {
    final player = FakeVoiceAudioPlayer();
    final service = MediaKitVoicePlaybackService(playerFactory: () => player);

    final firstHandle = await service.open('/tmp/first.m4a');
    var staleEventCount = 0;
    final subscription = firstHandle.completed.listen((_) {
      staleEventCount += 1;
    });

    await service.open('/tmp/second.m4a');
    player.complete();
    await Future<void>.delayed(Duration.zero);

    expect(staleEventCount, 0);

    await subscription.cancel();
    await service.disposePlaybackService();
  });

  test('media kit service disposes player when opening file fails', () async {
    final player = FakeVoiceAudioPlayer(error: StateError('open failed'));
    final service = MediaKitVoicePlaybackService(playerFactory: () => player);

    await expectLater(service.open('/tmp/missing.m4a'), throwsStateError);

    expect(player.disposed, isTrue);
  });
}

class FakeVoiceAudioPlayer implements VoiceAudioPlayer {
  FakeVoiceAudioPlayer({this.error});

  final Object? error;
  final _completedController = StreamController<void>.broadcast();
  String? filePath;
  int playCount = 0;
  int pauseCount = 0;
  int stopCount = 0;
  final List<String> filePaths = [];
  Duration? seekPosition;
  double? speed;
  bool disposed = false;

  @override
  Stream<Duration> get positionStream => const Stream<Duration>.empty();

  @override
  Stream<bool> get playingStream => const Stream<bool>.empty();

  @override
  Stream<void> get completedStream => _completedController.stream;

  @override
  Future<void> setFilePath(String path) async {
    final error = this.error;
    if (error != null) {
      throw error;
    }
    filePath = path;
    filePaths.add(path);
  }

  @override
  Future<void> play() async {
    playCount += 1;
  }

  @override
  Future<void> pause() async {
    pauseCount += 1;
  }

  @override
  Future<void> seek(Duration position) async {
    seekPosition = position;
  }

  @override
  Future<void> setSpeed(double speed) async {
    this.speed = speed;
  }

  @override
  Future<void> stop() async {
    stopCount += 1;
  }

  @override
  Future<void> dispose() async {
    disposed = true;
    await _completedController.close();
  }

  void complete() {
    _completedController.add(null);
  }
}
