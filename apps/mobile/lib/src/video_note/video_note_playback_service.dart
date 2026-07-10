import 'dart:async';

import 'package:flutter/material.dart';
import 'package:media_kit/media_kit.dart' as media_kit;
import 'package:media_kit_video/media_kit_video.dart' as media_kit_video;

import '../voice/voice_playback_controller.dart';

abstract class VideoNotePlaybackHandle {
  Stream<Duration> get position;
  Stream<bool> get playing;
  Stream<void> get completed;
  Widget buildView({BoxFit fit});
  Future<void> play();
  Future<void> pause();
  Future<void> setSpeed(double speed);
  Future<void> seek(Duration position);
  Future<void> stop();
  Future<void> dispose();
}

abstract class VideoNotePlaybackService {
  Future<bool> isAvailable();
  Future<VideoNotePlaybackHandle> open(String path);
}

abstract class DisposableVideoNotePlaybackService {
  Future<void> disposePlaybackService();
}

class DisabledVideoNotePlaybackService implements VideoNotePlaybackService {
  const DisabledVideoNotePlaybackService();

  @override
  Future<bool> isAvailable() async => false;

  @override
  Future<VideoNotePlaybackHandle> open(String path) {
    throw StateError('video note playback is unavailable');
  }
}

class MediaKitVideoNotePlaybackService
    implements VideoNotePlaybackService, DisposableVideoNotePlaybackService {
  MediaKitVideoNotePlaybackService({this.playerFactory = _createVideoPlayer});

  final VideoNotePlayerFactory playerFactory;
  VideoNotePlayer? _player;
  Future<void> _openQueue = Future<void>.value();
  int _generation = 0;
  bool _disposed = false;

  static bool _initialized = false;

  @override
  Future<bool> isAvailable() async {
    if (_disposed) {
      return false;
    }
    try {
      _ensureInitialized();
      return true;
    } catch (_) {
      return false;
    }
  }

  @override
  Future<VideoNotePlaybackHandle> open(String path) async {
    if (_disposed) {
      throw StateError('video note playback service is disposed');
    }
    _ensureInitialized();
    final generation = ++_generation;
    final previousOpen = _openQueue.catchError((_) {});
    final openFuture = previousOpen.then((_) async {
      if (!_isCurrentGeneration(generation)) {
        return null;
      }
      final player = _player ??= playerFactory();
      try {
        await player.stop();
        if (!_isCurrentGeneration(generation)) {
          return null;
        }
        await player.setFilePath(path);
      } catch (_) {
        if (identical(_player, player)) {
          _player = null;
        }
        await player.dispose();
        rethrow;
      }
      if (!_isCurrentGeneration(generation)) {
        await player.stop();
        return null;
      }
      return player;
    });
    _openQueue = openFuture.then<void>((_) {}, onError: (_) {});
    final player = await openFuture;
    return _MediaKitVideoNotePlaybackHandle(this, generation, player);
  }

  static void _ensureInitialized() {
    if (_initialized) {
      return;
    }
    media_kit.MediaKit.ensureInitialized();
    _initialized = true;
  }

  bool _isCurrentGeneration(int generation) {
    return !_disposed && generation == _generation;
  }

  bool _isCurrentPlayer(int generation, VideoNotePlayer? player) {
    return _isCurrentGeneration(generation) &&
        player != null &&
        identical(_player, player);
  }

  Future<void> _stopCurrentHandlePlayer(
    int generation,
    VideoNotePlayer? player,
  ) async {
    if (!_isCurrentPlayer(generation, player)) {
      return;
    }
    await player!.stop();
  }

  @override
  Future<void> disposePlaybackService() async {
    _disposed = true;
    _generation += 1;
    await _openQueue.catchError((_) {});
    final player = _player;
    _player = null;
    if (player == null) {
      return;
    }
    try {
      await player.stop();
    } catch (_) {
      // Native video resources still need to be released.
    } finally {
      await player.dispose();
    }
  }
}

typedef VideoNotePlayerFactory = VideoNotePlayer Function();

abstract class VideoNotePlayer {
  Stream<Duration> get positionStream;
  Stream<bool> get playingStream;
  Stream<void> get completedStream;
  Future<void> setFilePath(String path);
  Widget buildView({BoxFit fit});
  Future<void> play();
  Future<void> pause();
  Future<void> setSpeed(double speed);
  Future<void> seek(Duration position);
  Future<void> stop();
  Future<void> dispose();
}

VideoNotePlayer _createVideoPlayer() {
  final player = media_kit.Player();
  return _MediaKitVideoPlayerAdapter(
    player,
    media_kit_video.VideoController(player),
  );
}

class _MediaKitVideoNotePlaybackHandle implements VideoNotePlaybackHandle {
  _MediaKitVideoNotePlaybackHandle(
    this._service,
    this._generation,
    this._player,
  );

  final MediaKitVideoNotePlaybackService _service;
  final int _generation;
  final VideoNotePlayer? _player;
  bool _disposed = false;
  bool _stopped = false;

  VideoNotePlayer? get _currentPlayer {
    if (_disposed) {
      return null;
    }
    if (!_service._isCurrentPlayer(_generation, _player)) {
      return null;
    }
    return _player;
  }

  @override
  Stream<Duration> get position {
    final player = _currentPlayer;
    return player == null
        ? const Stream<Duration>.empty()
        : player.positionStream.where(
            (_) => _service._isCurrentPlayer(_generation, _player),
          );
  }

  @override
  Stream<bool> get playing {
    final player = _currentPlayer;
    return player == null
        ? const Stream<bool>.empty()
        : player.playingStream.where(
            (_) => _service._isCurrentPlayer(_generation, _player),
          );
  }

  @override
  Stream<void> get completed {
    final player = _currentPlayer;
    return player == null
        ? const Stream<void>.empty()
        : player.completedStream.where(
            (_) => _service._isCurrentPlayer(_generation, _player),
          );
  }

  @override
  Widget buildView({BoxFit fit = BoxFit.cover}) {
    return _currentPlayer?.buildView(fit: fit) ?? const SizedBox.shrink();
  }

  @override
  Future<void> play() async {
    await _currentPlayer?.play();
  }

  @override
  Future<void> pause() async {
    await _currentPlayer?.pause();
  }

  @override
  Future<void> setSpeed(double speed) async {
    await _currentPlayer?.setSpeed(speed);
  }

  @override
  Future<void> seek(Duration position) async {
    await _currentPlayer?.seek(position);
  }

  @override
  Future<void> stop() async {
    final player = _currentPlayer;
    if (player == null) {
      return;
    }
    await player.stop();
    _stopped = true;
  }

  @override
  Future<void> dispose() async {
    _disposed = true;
    if (!_stopped) {
      await _service._stopCurrentHandlePlayer(_generation, _player);
    }
  }
}

class _MediaKitVideoPlayerAdapter implements VideoNotePlayer {
  _MediaKitVideoPlayerAdapter(this._player, this._controller);

  final media_kit.Player _player;
  final media_kit_video.VideoController _controller;

  @override
  Stream<Duration> get positionStream => _player.stream.position;

  @override
  Stream<bool> get playingStream => _player.stream.playing;

  @override
  Stream<void> get completedStream =>
      _player.stream.completed.where((completed) => completed).map((_) {});

  @override
  Future<void> setFilePath(String path) =>
      _player.open(media_kit.Media(path), play: false);

  @override
  Widget buildView({BoxFit fit = BoxFit.cover}) {
    return media_kit_video.Video(
      controller: _controller,
      fit: fit,
      controls: media_kit_video.NoVideoControls,
      wakelock: false,
    );
  }

  @override
  Future<void> play() => _player.play();

  @override
  Future<void> pause() => _player.pause();

  @override
  Future<void> setSpeed(double speed) => _player.setRate(speed);

  @override
  Future<void> seek(Duration position) => _player.seek(position);

  @override
  Future<void> stop() => _player.stop();

  @override
  Future<void> dispose() => _player.dispose();
}

@immutable
class VideoNotePlaybackState {
  const VideoNotePlaybackState({
    this.fileId,
    this.duration = Duration.zero,
    this.position = Duration.zero,
    this.playing = false,
    this.speed = 1.0,
    this.view,
  });

  const VideoNotePlaybackState.idle({double speed = 1.0}) : this(speed: speed);

  final String? fileId;
  final Duration duration;
  final Duration position;
  final bool playing;
  final double speed;
  final VideoNotePlaybackViewBuilder? view;

  String? get activeFileId => fileId;

  double get progress {
    if (duration <= Duration.zero) {
      return 0;
    }
    return (position.inMilliseconds / duration.inMilliseconds).clamp(0.0, 1.0);
  }
}

typedef VideoNotePlaybackViewBuilder = Widget Function({BoxFit fit});

class VideoNotePlaybackController
    extends ValueNotifier<VideoNotePlaybackState> {
  VideoNotePlaybackController({
    required this.service,
    double initialSpeed = 1.0,
    this.onSpeedChanged,
  }) : _speed = normalizeVoicePlaybackSpeed(initialSpeed),
       super(
         VideoNotePlaybackState.idle(
           speed: normalizeVoicePlaybackSpeed(initialSpeed),
         ),
       );

  final VideoNotePlaybackService service;
  final Future<void> Function(double speed)? onSpeedChanged;
  VideoNotePlaybackHandle? _handle;
  StreamSubscription<Duration>? _positionSubscription;
  StreamSubscription<bool>? _playingSubscription;
  StreamSubscription<void>? _completionSubscription;
  int _startRequestId = 0;
  double _speed;
  bool _disposed = false;

  Future<bool> isAvailable() => service.isAvailable();

  Future<void> playOrToggle({
    required String fileId,
    required String localPath,
    required Duration duration,
  }) async {
    final currentHandle = _handle;
    if (currentHandle != null && value.fileId == fileId) {
      if (value.playing) {
        await currentHandle.pause();
        _setState(
          VideoNotePlaybackState(
            fileId: fileId,
            duration: value.duration,
            position: value.position,
            speed: _speed,
            view: value.view,
          ),
        );
      } else {
        await _playHandle(currentHandle);
      }
      return;
    }

    await _start(fileId: fileId, localPath: localPath, duration: duration);
  }

  Future<void> seek({required String fileId, required double progress}) async {
    final currentHandle = _handle;
    final duration = value.duration;
    if (currentHandle == null ||
        value.fileId != fileId ||
        duration <= Duration.zero) {
      return;
    }
    final clampedProgress = progress.clamp(0.0, 1.0);
    final position = Duration(
      milliseconds: (duration.inMilliseconds * clampedProgress).round(),
    );
    await currentHandle.seek(position);
    if (identical(_handle, currentHandle)) {
      _setState(
        VideoNotePlaybackState(
          fileId: value.fileId,
          duration: value.duration,
          position: position,
          playing: value.playing,
          speed: _speed,
          view: value.view,
        ),
      );
    }
  }

  Future<void> stopPlayback() async {
    _startRequestId += 1;
    final handle = await _detachPlayback();
    _setState(VideoNotePlaybackState.idle(speed: _speed));
    if (handle != null) {
      await _stopAndDisposeDetachedHandle(handle);
    }
  }

  Future<void> cycleSpeed() async {
    final previousSpeed = _speed;
    final nextSpeed = nextVoicePlaybackSpeed(_speed);
    final handle = _handle;
    if (handle == null) {
      _speed = nextSpeed;
      _setState(VideoNotePlaybackState.idle(speed: _speed));
      _notifySpeedChanged(previousSpeed);
      return;
    }

    await handle.setSpeed(nextSpeed);
    _speed = nextSpeed;
    _setCurrentStateWithSpeed();
    _notifySpeedChanged(previousSpeed);
  }

  Future<void> setPreferredSpeed(double speed) async {
    final nextSpeed = normalizeVoicePlaybackSpeed(speed);
    if ((nextSpeed - _speed).abs() < 0.01) {
      return;
    }

    final handle = _handle;
    if (handle != null) {
      await handle.setSpeed(nextSpeed);
    }

    _speed = nextSpeed;
    _setCurrentStateWithSpeed();
  }

  Future<void> _start({
    required String fileId,
    required String localPath,
    required Duration duration,
  }) async {
    final requestId = ++_startRequestId;
    final previousHandle = await _detachPlayback();
    if (previousHandle != null) {
      await _stopAndDisposeDetachedHandle(previousHandle);
    }
    if (!_isCurrentStartRequest(requestId)) {
      return;
    }
    try {
      final handle = await service.open(localPath);
      if (!_isCurrentStartRequest(requestId)) {
        await _stopAndDisposeDetachedHandle(handle);
        return;
      }
      _handle = handle;
      await handle.setSpeed(_speed);
      if (!_isCurrentStartRequest(requestId)) {
        return;
      }
      _setState(
        VideoNotePlaybackState(
          fileId: fileId,
          duration: _safeDuration(duration),
          speed: _speed,
          view: handle.buildView,
        ),
      );
      _positionSubscription = handle.position.listen((position) {
        if (identical(_handle, handle)) {
          _setState(
            VideoNotePlaybackState(
              fileId: value.fileId,
              duration: value.duration,
              position: position,
              playing: value.playing,
              speed: _speed,
              view: value.view,
            ),
          );
        }
      });
      _playingSubscription = handle.playing.listen((playing) {
        if (identical(_handle, handle)) {
          _setState(
            VideoNotePlaybackState(
              fileId: value.fileId,
              duration: value.duration,
              position: value.position,
              playing: playing,
              speed: _speed,
              view: value.view,
            ),
          );
        }
      });
      _completionSubscription = handle.completed.listen((_) {
        unawaited(_complete(handle));
      });
      await _playHandle(handle);
    } catch (_) {
      if (!_isCurrentStartRequest(requestId)) {
        return;
      }
      final failedHandle = await _detachPlayback();
      _setState(VideoNotePlaybackState.idle(speed: _speed));
      if (failedHandle != null) {
        await _stopAndDisposeDetachedHandle(failedHandle);
      }
      rethrow;
    }
  }

  Future<void> _playHandle(VideoNotePlaybackHandle handle) async {
    try {
      await handle.play();
      if (identical(_handle, handle)) {
        _setState(
          VideoNotePlaybackState(
            fileId: value.fileId,
            duration: value.duration,
            position: value.position,
            playing: true,
            speed: _speed,
            view: value.view,
          ),
        );
      }
    } catch (_) {
      if (identical(_handle, handle)) {
        final failedHandle = await _detachPlayback();
        _setState(VideoNotePlaybackState.idle(speed: _speed));
        if (failedHandle != null) {
          await _stopAndDisposeDetachedHandle(failedHandle);
        }
      }
      rethrow;
    }
  }

  Future<void> _complete(VideoNotePlaybackHandle handle) async {
    if (!identical(_handle, handle)) {
      return;
    }
    final completedHandle = await _detachPlayback();
    _setState(VideoNotePlaybackState.idle(speed: _speed));
    if (completedHandle != null) {
      await _stopAndDisposeDetachedHandle(completedHandle);
    }
  }

  Future<VideoNotePlaybackHandle?> _detachPlayback() async {
    final handle = _handle;
    _handle = null;
    await _positionSubscription?.cancel();
    await _playingSubscription?.cancel();
    await _completionSubscription?.cancel();
    _positionSubscription = null;
    _playingSubscription = null;
    _completionSubscription = null;
    return handle;
  }

  Future<void> _stopAndDisposeDetachedHandle(
    VideoNotePlaybackHandle handle,
  ) async {
    try {
      await handle.stop();
    } catch (_) {
      // Replacing playback should still release the current handle.
    } finally {
      await handle.dispose();
    }
  }

  bool _isCurrentStartRequest(int requestId) {
    return !_disposed && requestId == _startRequestId;
  }

  void _setState(VideoNotePlaybackState state) {
    if (!_disposed) {
      value = state;
    }
  }

  void _setCurrentStateWithSpeed() {
    final fileId = value.fileId;
    if (fileId == null) {
      _setState(VideoNotePlaybackState.idle(speed: _speed));
      return;
    }

    _setState(
      VideoNotePlaybackState(
        fileId: fileId,
        duration: value.duration,
        position: value.position,
        playing: value.playing,
        speed: _speed,
        view: value.view,
      ),
    );
  }

  void _notifySpeedChanged(double previousSpeed) {
    if ((previousSpeed - _speed).abs() < 0.01) {
      return;
    }

    final onSpeedChanged = this.onSpeedChanged;
    if (onSpeedChanged == null) {
      return;
    }

    unawaited(
      Future<void>.sync(() => onSpeedChanged(_speed)).catchError((_) {}),
    );
  }

  @override
  void dispose() {
    _disposed = true;
    _startRequestId += 1;
    final handle = _handle;
    _handle = null;
    unawaited(_positionSubscription?.cancel());
    unawaited(_playingSubscription?.cancel());
    unawaited(_completionSubscription?.cancel());
    _positionSubscription = null;
    _playingSubscription = null;
    _completionSubscription = null;
    if (handle != null) {
      unawaited(handle.dispose());
    }
    super.dispose();
  }
}

Duration videoNoteDurationForMillis(int? durationMillis) {
  final safeMillis = durationMillis ?? 0;
  return Duration(milliseconds: safeMillis < 0 ? 0 : safeMillis);
}

Duration _safeDuration(Duration duration) {
  if (duration < Duration.zero) {
    return Duration.zero;
  }
  return duration;
}
