import 'dart:async';
import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter/services.dart';
import 'package:just_audio/just_audio.dart';
import 'package:just_audio_media_kit/just_audio_media_kit.dart';
import 'package:path_provider/path_provider.dart';

enum CallSoundKind { ringback, incomingRingtone }

abstract interface class CallSoundService {
  Future<void> play(CallSoundKind kind);

  Future<void> stop();

  Future<void> dispose();
}

class DisabledCallSoundService implements CallSoundService {
  const DisabledCallSoundService();

  @override
  Future<void> play(CallSoundKind kind) async {}

  @override
  Future<void> stop() async {}

  @override
  Future<void> dispose() async {}
}

class MemoryCallSoundService implements CallSoundService {
  final List<String> events = [];

  @override
  Future<void> play(CallSoundKind kind) async {
    events.add('play:${kind.name}');
  }

  @override
  Future<void> stop() async {
    events.add('stop');
  }

  @override
  Future<void> dispose() async {
    events.add('dispose');
  }
}

class JustAudioCallSoundService implements CallSoundService {
  JustAudioCallSoundService({
    AudioPlayer Function()? playerFactory,
    MethodChannel? androidRingtoneChannel,
  }) : _playerFactory = playerFactory ?? AudioPlayer.new,
       _androidRingtoneChannel =
           androidRingtoneChannel ?? _defaultAndroidRingtoneChannel;

  final AudioPlayer Function() _playerFactory;
  final MethodChannel _androidRingtoneChannel;
  final Map<CallSoundKind, String> _soundPaths = {};
  AudioPlayer? _player;
  Future<void> _queue = Future<void>.value();
  CallSoundKind? _activeKind;
  bool _androidRingtonePlaying = false;
  bool _disposed = false;

  static bool _mediaKitInitialized = false;
  static const _defaultAndroidRingtoneChannel = MethodChannel(
    'hognet/call_sounds',
  );

  @override
  Future<void> play(CallSoundKind kind) {
    return _enqueue(() => _play(kind));
  }

  @override
  Future<void> stop() {
    return _enqueue(_stop);
  }

  @override
  Future<void> dispose() {
    _disposed = true;
    return _enqueue(() async {
      await _stop();
      await _player?.dispose();
      _player = null;
    });
  }

  Future<void> _enqueue(Future<void> Function() operation) {
    final next = _queue.catchError((Object _, StackTrace _) {}).then((_) {
      return operation();
    });
    _queue = next;
    return next;
  }

  Future<void> _play(CallSoundKind kind) async {
    if (_disposed) {
      return;
    }
    if (_activeKind == kind) {
      return;
    }

    await _stop();
    _activeKind = kind;

    if (kind == CallSoundKind.incomingRingtone && Platform.isAndroid) {
      try {
        await _androidRingtoneChannel.invokeMethod<void>('playSystemRingtone');
        _androidRingtonePlaying = true;
        return;
      } catch (_) {
        _androidRingtonePlaying = false;
      }
    }

    _ensureMediaKitInitialized();
    final player = _player ??= _playerFactory();
    final path = await _soundPath(kind);
    await player.setLoopMode(LoopMode.one);
    await player.setVolume(kind == CallSoundKind.ringback ? 0.45 : 0.65);
    await player.setFilePath(path);
    await player.play();
  }

  Future<void> _stop() async {
    _activeKind = null;
    if (_androidRingtonePlaying) {
      _androidRingtonePlaying = false;
      try {
        await _androidRingtoneChannel.invokeMethod<void>('stopSystemRingtone');
      } catch (_) {
        // Fallback playback, signaling, and UI teardown must continue.
      }
    }
    await _player?.stop();
  }

  Future<String> _soundPath(CallSoundKind kind) async {
    final cached = _soundPaths[kind];
    if (cached != null && await File(cached).exists()) {
      return cached;
    }

    final directory = await getTemporaryDirectory();
    final file = File('${directory.path}/hognet-call-${kind.name}.wav');
    await file.writeAsBytes(_wavBytes(kind), flush: true);
    _soundPaths[kind] = file.path;
    return file.path;
  }

  static void _ensureMediaKitInitialized() {
    if (_mediaKitInitialized) {
      return;
    }
    JustAudioMediaKit.ensureInitialized(
      linux: Platform.isLinux,
      windows: false,
    );
    _mediaKitInitialized = true;
  }
}

Uint8List _wavBytes(CallSoundKind kind) {
  const sampleRate = 16000;
  final samples = switch (kind) {
    CallSoundKind.ringback => _tonePattern(sampleRate, [
      const _ToneSegment(duration: Duration(milliseconds: 850), frequency: 440),
      const _ToneSegment(duration: Duration(milliseconds: 2200)),
    ]),
    CallSoundKind.incomingRingtone => _tonePattern(sampleRate, [
      const _ToneSegment(duration: Duration(milliseconds: 400), frequency: 720),
      const _ToneSegment(duration: Duration(milliseconds: 180)),
      const _ToneSegment(duration: Duration(milliseconds: 400), frequency: 720),
      const _ToneSegment(duration: Duration(milliseconds: 1600)),
    ]),
  };

  final dataLength = samples.length * 2;
  final bytes = BytesBuilder(copy: false)
    ..add(_ascii('RIFF'))
    ..add(_uint32(36 + dataLength))
    ..add(_ascii('WAVE'))
    ..add(_ascii('fmt '))
    ..add(_uint32(16))
    ..add(_uint16(1))
    ..add(_uint16(1))
    ..add(_uint32(sampleRate))
    ..add(_uint32(sampleRate * 2))
    ..add(_uint16(2))
    ..add(_uint16(16))
    ..add(_ascii('data'))
    ..add(_uint32(dataLength));

  for (final sample in samples) {
    bytes.add(_int16(sample));
  }

  return bytes.toBytes();
}

List<int> _tonePattern(int sampleRate, List<_ToneSegment> segments) {
  final result = <int>[];
  for (final segment in segments) {
    final count = segment.duration.inMicroseconds * sampleRate ~/ 1000000;
    final frequency = segment.frequency;
    for (var index = 0; index < count; index += 1) {
      if (frequency == null) {
        result.add(0);
      } else {
        final envelope = _edgeEnvelope(index, count);
        final value =
            math.sin(2 * math.pi * frequency * index / sampleRate) *
            12000 *
            envelope;
        result.add(value.round());
      }
    }
  }
  return result;
}

double _edgeEnvelope(int index, int count) {
  const edgeSamples = 320;
  final fadeIn = math.min(1.0, index / edgeSamples);
  final fadeOut = math.min(1.0, (count - index - 1) / edgeSamples);
  return math.min(fadeIn, fadeOut).clamp(0.0, 1.0);
}

Uint8List _ascii(String value) {
  return Uint8List.fromList(value.codeUnits);
}

Uint8List _uint16(int value) {
  return Uint8List(2)..buffer.asByteData().setUint16(0, value, Endian.little);
}

Uint8List _uint32(int value) {
  return Uint8List(4)..buffer.asByteData().setUint32(0, value, Endian.little);
}

Uint8List _int16(int value) {
  return Uint8List(2)..buffer.asByteData().setInt16(0, value, Endian.little);
}

class _ToneSegment {
  const _ToneSegment({required this.duration, this.frequency});

  final Duration duration;
  final int? frequency;
}
