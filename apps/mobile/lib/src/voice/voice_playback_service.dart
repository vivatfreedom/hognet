import 'dart:async';
import 'dart:io';

import 'package:just_audio/just_audio.dart';
import 'package:just_audio_media_kit/just_audio_media_kit.dart';
import 'package:media_kit/media_kit.dart' as media_kit;

abstract class VoicePlaybackHandle {
  Stream<Duration> get position;
  Stream<bool> get playing;
  Stream<void> get completed;
  Future<void> play();
  Future<void> pause();
  Future<void> seek(Duration position);
  Future<void> setSpeed(double speed);
  Future<void> stop();
  Future<void> dispose();
}

typedef VoiceAudioPlayerFactory = VoiceAudioPlayer Function();

const int _voicePlaybackMediaKitBufferSize = 512 * 1024;

abstract class VoiceAudioPlayer {
  Stream<Duration> get positionStream;
  Stream<bool> get playingStream;
  Stream<void> get completedStream;
  Future<void> setFilePath(String path);
  Future<void> play();
  Future<void> pause();
  Future<void> seek(Duration position);
  Future<void> setSpeed(double speed);
  Future<void> stop();
  Future<void> dispose();
}

abstract class VoicePlaybackService {
  Future<bool> isAvailable();
  Future<VoicePlaybackHandle> open(String path);
}

abstract class DisposableVoicePlaybackService {
  Future<void> disposePlaybackService();
}

class DisabledVoicePlaybackService implements VoicePlaybackService {
  const DisabledVoicePlaybackService();

  @override
  Future<bool> isAvailable() async => false;

  @override
  Future<VoicePlaybackHandle> open(String path) {
    throw StateError('voice playback is unavailable');
  }
}

class JustAudioVoicePlaybackService
    implements VoicePlaybackService, DisposableVoicePlaybackService {
  JustAudioVoicePlaybackService({this.playerFactory = _createJustAudioPlayer});

  final VoiceAudioPlayerFactory playerFactory;
  VoiceAudioPlayer? _activePlayer;
  Future<void> _openQueue = Future<void>.value();
  int _generation = 0;
  bool _disposed = false;

  static bool _mediaKitInitialized = false;

  @override
  Future<bool> isAvailable() async {
    if (_disposed) {
      return false;
    }
    try {
      _ensureMediaKitInitialized();
      return true;
    } catch (_) {
      return false;
    }
  }

  @override
  Future<VoicePlaybackHandle> open(String path) async {
    if (_disposed) {
      throw StateError('voice playback service is disposed');
    }
    _ensureMediaKitInitialized();
    final generation = ++_generation;
    final previousOpen = _openQueue.catchError((_) {});
    final openFuture = previousOpen.then((_) async {
      await _disposeActivePlayer();
      if (!_isCurrentGeneration(generation)) {
        return null;
      }
      final player = playerFactory();
      try {
        await player.setFilePath(path);
      } catch (_) {
        await player.dispose();
        rethrow;
      }
      if (!_isCurrentGeneration(generation)) {
        await _disposePlayer(player);
        return null;
      }
      _activePlayer = player;
      return player;
    });
    _openQueue = openFuture.then<void>((_) {}, onError: (_) {});
    final player = await openFuture;
    return _VoiceAudioPlaybackHandle(this, generation, player);
  }

  static void _ensureMediaKitInitialized() {
    JustAudioMediaKit.bufferSize = _voicePlaybackMediaKitBufferSize;
    if (_mediaKitInitialized) {
      return;
    }
    JustAudioMediaKit.ensureInitialized(
      linux: Platform.isLinux,
      windows: false,
    );
    _mediaKitInitialized = true;
  }

  bool _isCurrentGeneration(int generation) {
    return !_disposed && generation == _generation;
  }

  bool _isCurrentPlayer(int generation, VoiceAudioPlayer? player) {
    return _isCurrentGeneration(generation) &&
        player != null &&
        identical(_activePlayer, player);
  }

  Future<void> _disposeCurrentHandlePlayer(
    int generation,
    VoiceAudioPlayer? player, {
    bool stopBeforeDispose = true,
  }) async {
    if (!_isCurrentPlayer(generation, player)) {
      return;
    }
    await _disposeActivePlayer(stopBeforeDispose: stopBeforeDispose);
  }

  Future<void> _disposeActivePlayer({bool stopBeforeDispose = true}) async {
    final player = _activePlayer;
    _activePlayer = null;
    if (player != null) {
      await _disposePlayer(player, stopBeforeDispose: stopBeforeDispose);
    }
  }

  Future<void> _disposePlayer(
    VoiceAudioPlayer player, {
    bool stopBeforeDispose = true,
  }) async {
    try {
      if (stopBeforeDispose) {
        await player.stop();
      }
    } catch (_) {
      // Disposal is still the important resource boundary for native playback.
    } finally {
      await player.dispose();
    }
  }

  @override
  Future<void> disposePlaybackService() async {
    _disposed = true;
    _generation += 1;
    await _openQueue.catchError((_) {});
    await _disposeActivePlayer();
  }
}

class MediaKitVoicePlaybackService
    implements VoicePlaybackService, DisposableVoicePlaybackService {
  MediaKitVoicePlaybackService({this.playerFactory = _createMediaKitPlayer});

  final VoiceAudioPlayerFactory playerFactory;
  VoiceAudioPlayer? _player;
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
  Future<VoicePlaybackHandle> open(String path) async {
    if (_disposed) {
      throw StateError('voice playback service is disposed');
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
    return _ReusableVoicePlaybackHandle(this, generation, player);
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

  bool _isCurrentPlayer(int generation, VoiceAudioPlayer? player) {
    return _isCurrentGeneration(generation) &&
        player != null &&
        identical(_player, player);
  }

  Future<void> _stopCurrentHandlePlayer(
    int generation,
    VoiceAudioPlayer? player,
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
      // Disposal still needs to release the native player.
    } finally {
      await player.dispose();
    }
  }
}

VoiceAudioPlayer _createJustAudioPlayer() =>
    _JustAudioPlayerAdapter(AudioPlayer());

VoiceAudioPlayer _createMediaKitPlayer() => _MediaKitPlayerAdapter(
  media_kit.Player(
    configuration: const media_kit.PlayerConfiguration(
      bufferSize: _voicePlaybackMediaKitBufferSize,
    ),
  ),
);

class _VoiceAudioPlaybackHandle implements VoicePlaybackHandle {
  _VoiceAudioPlaybackHandle(this._service, this._generation, this._ownedPlayer);

  final JustAudioVoicePlaybackService _service;
  final int _generation;
  final VoiceAudioPlayer? _ownedPlayer;
  bool _disposed = false;
  bool _stopped = false;

  VoiceAudioPlayer? get _player {
    if (_disposed) {
      return null;
    }
    if (!_service._isCurrentPlayer(_generation, _ownedPlayer)) {
      return null;
    }
    return _ownedPlayer;
  }

  @override
  Stream<Duration> get position {
    final player = _player;
    return player == null
        ? const Stream<Duration>.empty()
        : player.positionStream;
  }

  @override
  Stream<bool> get playing {
    final player = _player;
    return player == null ? const Stream<bool>.empty() : player.playingStream;
  }

  @override
  Stream<void> get completed {
    final player = _player;
    return player == null ? const Stream<void>.empty() : player.completedStream;
  }

  @override
  Future<void> play() async {
    await _player?.play();
  }

  @override
  Future<void> pause() async {
    await _player?.pause();
  }

  @override
  Future<void> seek(Duration position) async {
    await _player?.seek(position);
  }

  @override
  Future<void> setSpeed(double speed) async {
    await _player?.setSpeed(speed);
  }

  @override
  Future<void> stop() async {
    final player = _player;
    if (player == null) {
      return;
    }
    await player.stop();
    _stopped = true;
  }

  @override
  Future<void> dispose() async {
    _disposed = true;
    await _service._disposeCurrentHandlePlayer(
      _generation,
      _ownedPlayer,
      stopBeforeDispose: !_stopped,
    );
  }
}

class _ReusableVoicePlaybackHandle implements VoicePlaybackHandle {
  _ReusableVoicePlaybackHandle(this._service, this._generation, this._player);

  final MediaKitVoicePlaybackService _service;
  final int _generation;
  final VoiceAudioPlayer? _player;
  bool _disposed = false;
  bool _stopped = false;

  VoiceAudioPlayer? get _currentPlayer {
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
  Future<void> play() async {
    await _currentPlayer?.play();
  }

  @override
  Future<void> pause() async {
    await _currentPlayer?.pause();
  }

  @override
  Future<void> seek(Duration position) async {
    await _currentPlayer?.seek(position);
  }

  @override
  Future<void> setSpeed(double speed) async {
    await _currentPlayer?.setSpeed(speed);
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

class _JustAudioPlayerAdapter implements VoiceAudioPlayer {
  _JustAudioPlayerAdapter(this._player);

  final AudioPlayer _player;

  @override
  Stream<Duration> get positionStream => _player.positionStream;

  @override
  Stream<bool> get playingStream => _player.playingStream;

  @override
  Stream<void> get completedStream => _player.processingStateStream
      .where((state) => state == ProcessingState.completed)
      .map((_) {});

  @override
  Future<void> setFilePath(String path) => _player.setFilePath(path);

  @override
  Future<void> play() => _player.play();

  @override
  Future<void> pause() => _player.pause();

  @override
  Future<void> seek(Duration position) => _player.seek(position);

  @override
  Future<void> setSpeed(double speed) => _player.setSpeed(speed);

  @override
  Future<void> stop() => _player.stop();

  @override
  Future<void> dispose() => _player.dispose();
}

class _MediaKitPlayerAdapter implements VoiceAudioPlayer {
  _MediaKitPlayerAdapter(this._player);

  final media_kit.Player _player;

  @override
  Stream<Duration> get positionStream => _player.stream.position;

  @override
  Stream<bool> get playingStream => _player.stream.playing;

  @override
  Stream<void> get completedStream => _player.stream.completed
      .where((completed) => completed)
      .map((_) {});

  @override
  Future<void> setFilePath(String path) =>
      _player.open(media_kit.Media(path), play: false);

  @override
  Future<void> play() => _player.play();

  @override
  Future<void> pause() => _player.pause();

  @override
  Future<void> seek(Duration position) => _player.seek(position);

  @override
  Future<void> setSpeed(double speed) => _player.setRate(speed);

  @override
  Future<void> stop() => _player.stop();

  @override
  Future<void> dispose() => _player.dispose();
}
