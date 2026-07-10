import 'dart:async';

import 'package:flutter/foundation.dart';

import '../hognet_api.dart';
import 'voice_playback_service.dart';

const List<double> voicePlaybackSpeeds = [1.0, 1.5, 2.0];

@immutable
class VoicePlaybackTrack {
  const VoicePlaybackTrack({
    required this.contactUserId,
    required this.contactDisplayName,
    required this.messageId,
    required this.messageCreatedAtMillis,
    required this.file,
  });

  final String contactUserId;
  final String contactDisplayName;
  final String messageId;
  final int messageCreatedAtMillis;
  final FileItemSummary file;

  String get fileId => file.fileId;

  Duration get duration {
    final durationMillis = file.voiceDurationMillis ?? 0;
    return Duration(milliseconds: durationMillis < 0 ? 0 : durationMillis);
  }
}

@immutable
class VoicePlaybackState {
  const VoicePlaybackState({
    this.track,
    this.playing = false,
    this.position = Duration.zero,
    this.speed = 1.0,
  });

  const VoicePlaybackState.idle({double speed = 1.0}) : this(speed: speed);

  final VoicePlaybackTrack? track;
  final bool playing;
  final Duration position;
  final double speed;

  String? get activeFileId => track?.fileId;

  double get progress {
    final duration = track?.duration ?? Duration.zero;
    if (duration <= Duration.zero) {
      return 0;
    }
    return (position.inMilliseconds / duration.inMilliseconds).clamp(0.0, 1.0);
  }
}

class VoicePlaybackController extends ValueNotifier<VoicePlaybackState> {
  VoicePlaybackController({
    required this.service,
    double initialSpeed = 1.0,
    this.onSpeedChanged,
  }) : _speed = normalizeVoicePlaybackSpeed(initialSpeed),
       super(
         VoicePlaybackState.idle(
           speed: normalizeVoicePlaybackSpeed(initialSpeed),
         ),
       );

  final VoicePlaybackService service;
  final Future<void> Function(double speed)? onSpeedChanged;
  VoicePlaybackHandle? _handle;
  StreamSubscription<Duration>? _positionSubscription;
  StreamSubscription<bool>? _playingSubscription;
  StreamSubscription<void>? _completionSubscription;
  List<VoicePlaybackTrack> _queue = const [];
  double _speed;
  bool _disposed = false;
  int _startRequestId = 0;
  int? _startingRequestId;
  String? _startingFileId;
  Duration? _startingSeekPosition;
  Future<void>? _startingFuture;
  VoicePlaybackHandle? _seekHandle;
  Duration? _pendingSeekPosition;
  Future<void>? _seekFuture;

  Future<bool> isAvailable() => service.isAvailable();

  Future<void> playOrToggle({
    required VoicePlaybackTrack track,
    required List<VoicePlaybackTrack> queue,
    Duration? initialPosition,
  }) async {
    final currentHandle = _handle;
    final currentTrack = value.track;
    if (currentHandle != null && currentTrack?.fileId == track.fileId) {
      _queue = List<VoicePlaybackTrack>.unmodifiable(queue);
      if (value.playing) {
        await currentHandle.pause();
        _setState(
          VoicePlaybackState(
            track: currentTrack,
            playing: false,
            position: value.position,
            speed: _speed,
          ),
        );
      } else {
        await _playHandle(currentHandle);
      }
      return;
    }

    final startingFuture = _startingFuture;
    if (_startingFileId == track.fileId && startingFuture != null) {
      _queue = List<VoicePlaybackTrack>.unmodifiable(queue);
      return startingFuture;
    }

    await _startTrack(
      track: track,
      queue: queue,
      initialPosition: initialPosition,
    );
  }

  Future<void> seek({
    required VoicePlaybackTrack track,
    required List<VoicePlaybackTrack> queue,
    required double progress,
  }) async {
    final duration = track.duration;
    if (duration <= Duration.zero) {
      return;
    }
    final targetPosition = Duration(
      milliseconds: (duration.inMilliseconds * progress.clamp(0.0, 1.0))
          .round(),
    );
    final currentHandle = _handle;
    if (currentHandle == null || value.track?.fileId != track.fileId) {
      final startingFuture = _startingFuture;
      if (_startingFileId == track.fileId && startingFuture != null) {
        _startingSeekPosition = targetPosition;
        return startingFuture;
      }
      await _startTrack(
        track: track,
        queue: queue,
        initialPosition: targetPosition,
      );
      return;
    }

    await _seekAttachedHandle(currentHandle, track, targetPosition);
  }

  Future<void> toggleActivePlayback() async {
    final handle = _handle;
    final track = value.track;
    if (handle == null || track == null) {
      return;
    }
    if (value.playing) {
      await handle.pause();
      _setState(
        VoicePlaybackState(
          track: track,
          playing: false,
          position: value.position,
          speed: _speed,
        ),
      );
      return;
    }
    await _playHandle(handle);
  }

  Future<void> cycleSpeed() async {
    final previousSpeed = _speed;
    final nextSpeed = nextVoicePlaybackSpeed(_speed);
    final handle = _handle;
    if (handle == null) {
      _speed = nextSpeed;
      _setState(VoicePlaybackState.idle(speed: _speed));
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

  Future<void> stopAndHide() async {
    _startRequestId += 1;
    _clearStartingRequest();
    final handle = await _detachPlayback();
    _setState(VoicePlaybackState.idle(speed: _speed));
    if (handle != null) {
      Object? stopError;
      StackTrace? stopStackTrace;
      try {
        await handle.stop();
      } catch (error, stackTrace) {
        stopError = error;
        stopStackTrace = stackTrace;
      } finally {
        await handle.dispose();
      }
      if (stopError != null) {
        Error.throwWithStackTrace(stopError, stopStackTrace!);
      }
    }
  }

  Future<void> _startTrack({
    required VoicePlaybackTrack track,
    required List<VoicePlaybackTrack> queue,
    Duration? initialPosition,
  }) {
    final requestId = ++_startRequestId;
    _startingRequestId = requestId;
    _startingFileId = track.fileId;
    _startingSeekPosition = initialPosition;
    final future = _startTrackRequest(
      requestId: requestId,
      track: track,
      queue: queue,
      initialPosition: initialPosition,
    );
    _startingFuture = future;
    return future;
  }

  Future<void> _startTrackRequest({
    required int requestId,
    required VoicePlaybackTrack track,
    required List<VoicePlaybackTrack> queue,
    Duration? initialPosition,
  }) async {
    final previousHandle = await _detachPlayback();
    if (previousHandle != null) {
      await _stopAndDisposeDetachedHandle(previousHandle);
    }
    if (!_isCurrentStartRequest(requestId)) {
      return;
    }
    _queue = List<VoicePlaybackTrack>.unmodifiable(queue);

    final localPath = track.file.localPath;
    if (localPath == null || localPath.isEmpty) {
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
      if (!_isAttachedStartRequest(requestId, handle)) {
        return;
      }
      final startPosition = _pendingStartPositionFor(
        requestId: requestId,
        fallback: initialPosition,
      );
      _setState(
        VoicePlaybackState(
          track: track,
          position: startPosition ?? Duration.zero,
          speed: _speed,
        ),
      );
      _positionSubscription = handle.position.listen((position) {
        if (identical(_handle, handle)) {
          _setState(
            VoicePlaybackState(
              track: value.track,
              playing: value.playing,
              position: position,
              speed: _speed,
            ),
          );
        }
      });
      _playingSubscription = handle.playing.listen((playing) {
        if (identical(_handle, handle)) {
          _setState(
            VoicePlaybackState(
              track: value.track,
              playing: playing,
              position: value.position,
              speed: _speed,
            ),
          );
        }
      });
      _completionSubscription = handle.completed.listen((_) {
        unawaited(_completeTrack(handle, track));
      });
      if (startPosition != null) {
        await _seekAttachedHandle(
          handle,
          track,
          startPosition,
          requestId: requestId,
        );
        if (!_isAttachedStartRequest(requestId, handle)) {
          return;
        }
      }
      await _playHandle(handle, requestId: requestId);
    } catch (_) {
      if (!_isCurrentStartRequest(requestId)) {
        return;
      }
      final failedHandle = await _detachPlayback();
      _setState(VoicePlaybackState.idle(speed: _speed));
      if (failedHandle != null) {
        await _stopAndDisposeDetachedHandle(failedHandle);
      }
      rethrow;
    } finally {
      if (_startingRequestId == requestId) {
        _startingRequestId = null;
        _startingFileId = null;
        _startingSeekPosition = null;
        _startingFuture = null;
      }
    }
  }

  Future<void> _seekAttachedHandle(
    VoicePlaybackHandle handle,
    VoicePlaybackTrack track,
    Duration targetPosition, {
    int? requestId,
  }) {
    if (!identical(_handle, handle) ||
        (requestId != null && !_isAttachedStartRequest(requestId, handle))) {
      return Future<void>.value();
    }
    _pendingSeekPosition = targetPosition;
    _setState(
      VoicePlaybackState(
        track: track,
        playing: value.playing,
        position: targetPosition,
        speed: _speed,
      ),
    );

    final seekFuture = _seekFuture;
    if (identical(_seekHandle, handle) && seekFuture != null) {
      return seekFuture;
    }

    _seekHandle = handle;
    final future = _drainSeekQueue(handle, track, requestId: requestId);
    _seekFuture = future;
    return future;
  }

  Future<void> _drainSeekQueue(
    VoicePlaybackHandle handle,
    VoicePlaybackTrack fallbackTrack, {
    int? requestId,
  }) async {
    try {
      while (identical(_handle, handle) && !_disposed) {
        if (requestId != null && !_isAttachedStartRequest(requestId, handle)) {
          return;
        }
        final targetPosition = _pendingSeekPosition;
        if (targetPosition == null) {
          return;
        }
        _pendingSeekPosition = null;
        await handle.seek(targetPosition);
        if (!identical(_handle, handle) ||
            (requestId != null &&
                !_isAttachedStartRequest(requestId, handle))) {
          return;
        }
        _setState(
          VoicePlaybackState(
            track: value.track ?? fallbackTrack,
            playing: value.playing,
            position: targetPosition,
            speed: _speed,
          ),
        );
      }
    } finally {
      if (identical(_seekHandle, handle)) {
        _seekHandle = null;
        _pendingSeekPosition = null;
        _seekFuture = null;
      }
    }
  }

  Future<void> _playHandle(VoicePlaybackHandle handle, {int? requestId}) async {
    if (requestId != null && !_isAttachedStartRequest(requestId, handle)) {
      return;
    }
    try {
      await handle.play();
      if (requestId != null && !_isAttachedStartRequest(requestId, handle)) {
        return;
      }
      if (identical(_handle, handle)) {
        _setState(
          VoicePlaybackState(
            track: value.track,
            playing: true,
            position: value.position,
            speed: _speed,
          ),
        );
      }
    } catch (_) {
      if (requestId != null && !_isCurrentStartRequest(requestId)) {
        return;
      }
      if (identical(_handle, handle)) {
        final failedHandle = _detachPlaybackForAsyncCleanup();
        _setState(VoicePlaybackState.idle(speed: _speed));
        if (failedHandle != null) {
          await _stopAndDisposeDetachedHandle(failedHandle);
        }
      }
      rethrow;
    }
  }

  Future<void> _completeTrack(
    VoicePlaybackHandle handle,
    VoicePlaybackTrack track,
  ) async {
    if (!identical(_handle, handle) || value.track?.fileId != track.fileId) {
      return;
    }

    final nextTrack = _nextTrackAfter(track.fileId);
    final completedHandle = _detachPlaybackForAsyncCleanup();
    if (completedHandle != null) {
      await _stopAndDisposeDetachedHandle(completedHandle);
    }
    if (_disposed) {
      return;
    }
    if (nextTrack == null) {
      _setState(VoicePlaybackState.idle(speed: _speed));
      return;
    }
    try {
      await _startTrack(track: nextTrack, queue: _queue);
    } catch (_) {
      _setState(VoicePlaybackState.idle(speed: _speed));
    }
  }

  VoicePlaybackTrack? _nextTrackAfter(String fileId) {
    final index = _queue.indexWhere((track) => track.fileId == fileId);
    if (index < 0 || index + 1 >= _queue.length) {
      return null;
    }
    return _queue[index + 1];
  }

  Future<VoicePlaybackHandle?> _detachPlayback() async {
    final handle = _handle;
    _handle = null;
    _clearSeekQueueFor(handle);
    await _positionSubscription?.cancel();
    await _playingSubscription?.cancel();
    await _completionSubscription?.cancel();
    _positionSubscription = null;
    _playingSubscription = null;
    _completionSubscription = null;
    return handle;
  }

  VoicePlaybackHandle? _detachPlaybackForAsyncCleanup() {
    final handle = _handle;
    _handle = null;
    _clearSeekQueueFor(handle);
    if (_positionSubscription case final subscription?) {
      unawaited(subscription.cancel());
    }
    if (_playingSubscription case final subscription?) {
      unawaited(subscription.cancel());
    }
    if (_completionSubscription case final subscription?) {
      unawaited(subscription.cancel());
    }
    _positionSubscription = null;
    _playingSubscription = null;
    _completionSubscription = null;
    return handle;
  }

  bool _isCurrentStartRequest(int requestId) {
    return !_disposed && requestId == _startRequestId;
  }

  bool _isAttachedStartRequest(int requestId, VoicePlaybackHandle handle) {
    return _isCurrentStartRequest(requestId) && identical(_handle, handle);
  }

  Duration? _pendingStartPositionFor({
    required int requestId,
    Duration? fallback,
  }) {
    if (_startingRequestId != requestId) {
      return fallback;
    }
    return _startingSeekPosition ?? fallback;
  }

  void _clearStartingRequest() {
    _startingRequestId = null;
    _startingFileId = null;
    _startingSeekPosition = null;
    _startingFuture = null;
  }

  void _clearSeekQueueFor(VoicePlaybackHandle? handle) {
    if (handle == null || !identical(_seekHandle, handle)) {
      return;
    }
    _seekHandle = null;
    _pendingSeekPosition = null;
    _seekFuture = null;
  }

  Future<void> _stopAndDisposeDetachedHandle(VoicePlaybackHandle handle) async {
    try {
      await handle.stop();
    } catch (_) {
      // Replacement should not leave two players audible just because the old
      // backend failed to stop cleanly.
    } finally {
      await handle.dispose();
    }
  }

  void _setState(VoicePlaybackState state) {
    if (!_disposed) {
      value = state;
    }
  }

  void _setCurrentStateWithSpeed() {
    final track = value.track;
    if (track == null) {
      _setState(VoicePlaybackState.idle(speed: _speed));
      return;
    }

    _setState(
      VoicePlaybackState(
        track: track,
        playing: value.playing,
        position: value.position,
        speed: _speed,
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
      Future<void>.sync(() => onSpeedChanged(_speed)).catchError((_) {
        // Playback speed should stay responsive even if preference persistence
        // fails. The next app start will fall back to the last saved value.
      }),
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
    _clearStartingRequest();
    _clearSeekQueueFor(handle);
    if (handle != null) {
      unawaited(handle.dispose());
    }
    if (service case final DisposableVoicePlaybackService playbackService) {
      unawaited(playbackService.disposePlaybackService());
    }
    super.dispose();
  }
}

double nextVoicePlaybackSpeed(double currentSpeed) {
  final normalizedSpeed = normalizeVoicePlaybackSpeed(currentSpeed);
  final currentIndex = voicePlaybackSpeeds.indexWhere(
    (speed) => (speed - normalizedSpeed).abs() < 0.01,
  );
  if (currentIndex < 0) {
    return voicePlaybackSpeeds.first;
  }
  return voicePlaybackSpeeds[(currentIndex + 1) % voicePlaybackSpeeds.length];
}

double normalizeVoicePlaybackSpeed(double speed) {
  for (final supportedSpeed in voicePlaybackSpeeds) {
    if ((supportedSpeed - speed).abs() < 0.01) {
      return supportedSpeed;
    }
  }
  return voicePlaybackSpeeds.first;
}
