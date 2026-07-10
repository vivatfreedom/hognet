import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/voice/voice_playback_service.dart';
import 'package:just_audio/just_audio.dart';
import 'package:just_audio_media_kit/just_audio_media_kit.dart';
import 'package:media_kit/media_kit.dart' as media_kit;

const _traceEnv = 'HOGNET_VOICE_MEMORY_TRACE';
const _defaultIterations = 60;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  final traceMode = Platform.environment[_traceEnv];

  test(
    'raw just_audio_media_kit memory trace',
    skip: traceMode == 'raw'
        ? false
        : 'Set $_traceEnv=raw to run this diagnostic.',
    () async {
      final trace = _MemoryTrace('raw');
      final audioPath = await _createTraceWav();
      JustAudioMediaKit.bufferSize = _bufferSize;
      JustAudioMediaKit.ensureInitialized(linux: Platform.isLinux);

      await trace.record('start', 0);
      for (var index = 1; index <= _iterations; index += 1) {
        final player = AudioPlayer();
        try {
          await player.setFilePath(audioPath);
          await player.setSpeed(index.isEven ? 1.5 : 1.0);
          await player.seek(Duration(milliseconds: (index * 137) % 1500));
          await player.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await player.pause();
          await player.seek(Duration(milliseconds: (index * 251) % 2500));
          await player.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await player.stop();
        } finally {
          await player.dispose();
        }
        if (_shouldRecord(index)) {
          await trace.record('after_iteration', index);
        }
      }
      await Future<void>.delayed(const Duration(seconds: 8));
      await trace.record('after_idle', _iterations);
      trace.printSummary();
    },
    timeout: const Timeout(Duration(minutes: 5)),
  );

  test(
    'voice playback service memory trace',
    skip: traceMode == 'service'
        ? false
        : 'Set $_traceEnv=service to run this diagnostic.',
    () async {
      final trace = _MemoryTrace('service');
      final audioPath = await _createTraceWav();
      final service = JustAudioVoicePlaybackService();

      await trace.record('start', 0);
      for (var index = 1; index <= _iterations; index += 1) {
        final handle = await service.open(audioPath);
        try {
          await handle.setSpeed(index.isEven ? 1.5 : 1.0);
          await handle.seek(Duration(milliseconds: (index * 137) % 1500));
          await handle.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await handle.pause();
          await handle.seek(Duration(milliseconds: (index * 251) % 2500));
          await handle.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await handle.stop();
        } finally {
          await handle.dispose();
        }
        if (_shouldRecord(index)) {
          await trace.record('after_iteration', index);
        }
      }
      await service.disposePlaybackService();
      await Future<void>.delayed(const Duration(seconds: 8));
      await trace.record('after_idle', _iterations);
      trace.printSummary();
    },
    timeout: const Timeout(Duration(minutes: 5)),
  );

  test(
    'media kit voice playback service memory trace',
    skip: traceMode == 'media_kit_service'
        ? false
        : 'Set $_traceEnv=media_kit_service to run this diagnostic.',
    () async {
      final trace = _MemoryTrace('media_kit_service');
      final audioPath = await _createTraceWav();
      final service = MediaKitVoicePlaybackService();

      await trace.record('start', 0);
      for (var index = 1; index <= _iterations; index += 1) {
        final handle = await service.open(audioPath);
        try {
          await handle.setSpeed(index.isEven ? 1.5 : 1.0);
          await handle.seek(Duration(milliseconds: (index * 137) % 1500));
          await handle.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await handle.pause();
          await handle.seek(Duration(milliseconds: (index * 251) % 2500));
          await handle.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await handle.stop();
        } finally {
          await handle.dispose();
        }
        if (_shouldRecord(index)) {
          await trace.record('after_iteration', index);
        }
      }
      await service.disposePlaybackService();
      await Future<void>.delayed(const Duration(seconds: 8));
      await trace.record('after_idle', _iterations);
      trace.printSummary();
    },
    timeout: const Timeout(Duration(minutes: 5)),
  );

  test(
    'media kit voice playback service multi-file memory trace',
    skip: traceMode == 'media_kit_service_files'
        ? false
        : 'Set $_traceEnv=media_kit_service_files to run this diagnostic.',
    () async {
      final trace = _MemoryTrace('media_kit_service_files');
      final audioPaths = await _createTraceAudioFiles();
      final service = MediaKitVoicePlaybackService();

      await trace.record('start', 0);
      for (var index = 1; index <= _iterations; index += 1) {
        final audioPath = audioPaths[(index - 1) % audioPaths.length];
        final handle = await service.open(audioPath);
        try {
          await handle.setSpeed(index.isEven ? 1.5 : 1.0);
          await handle.seek(Duration(milliseconds: (index * 137) % 1500));
          await handle.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await handle.pause();
          await handle.seek(Duration(milliseconds: (index * 251) % 2500));
          await handle.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await handle.stop();
        } finally {
          await handle.dispose();
        }
        if (_shouldRecord(index)) {
          await trace.record('after_iteration', index);
        }
      }
      await service.disposePlaybackService();
      await Future<void>.delayed(const Duration(seconds: 8));
      await trace.record('after_idle', _iterations);
      trace.printSummary();
    },
    timeout: const Timeout(Duration(minutes: 5)),
  );

  test(
    'reused just_audio_media_kit memory trace',
    skip: traceMode == 'raw_reuse'
        ? false
        : 'Set $_traceEnv=raw_reuse to run this diagnostic.',
    () async {
      final trace = _MemoryTrace('raw_reuse');
      final audioPath = await _createTraceWav();
      JustAudioMediaKit.bufferSize = _bufferSize;
      JustAudioMediaKit.ensureInitialized(linux: Platform.isLinux);
      final player = AudioPlayer();

      try {
        await trace.record('start', 0);
        for (var index = 1; index <= _iterations; index += 1) {
          await player.setFilePath(audioPath);
          await player.setSpeed(index.isEven ? 1.5 : 1.0);
          await player.seek(Duration(milliseconds: (index * 137) % 1500));
          await player.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await player.pause();
          await player.seek(Duration(milliseconds: (index * 251) % 2500));
          await player.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await player.stop();
          if (_shouldRecord(index)) {
            await trace.record('after_iteration', index);
          }
        }
      } finally {
        await player.dispose();
      }
      await Future<void>.delayed(const Duration(seconds: 8));
      await trace.record('after_idle', _iterations);
      trace.printSummary();
    },
    timeout: const Timeout(Duration(minutes: 5)),
  );

  test(
    'direct media_kit memory trace',
    skip: traceMode == 'media_kit'
        ? false
        : 'Set $_traceEnv=media_kit to run this diagnostic.',
    () async {
      final trace = _MemoryTrace('media_kit');
      final audioPath = await _createTraceWav();
      media_kit.MediaKit.ensureInitialized();

      await trace.record('start', 0);
      for (var index = 1; index <= _iterations; index += 1) {
        final player = media_kit.Player(
          configuration: media_kit.PlayerConfiguration(bufferSize: _bufferSize),
        );
        try {
          await player.open(media_kit.Media(audioPath), play: false);
          await player.setRate(index.isEven ? 1.5 : 1.0);
          await player.seek(Duration(milliseconds: (index * 137) % 1500));
          await player.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await player.pause();
          await player.seek(Duration(milliseconds: (index * 251) % 2500));
          await player.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await player.stop();
        } finally {
          await player.dispose();
        }
        if (_shouldRecord(index)) {
          await trace.record('after_iteration', index);
        }
      }
      await Future<void>.delayed(const Duration(seconds: 8));
      await trace.record('after_idle', _iterations);
      trace.printSummary();
    },
    timeout: const Timeout(Duration(minutes: 5)),
  );

  test(
    'reused media_kit memory trace',
    skip: traceMode == 'media_kit_reuse'
        ? false
        : 'Set $_traceEnv=media_kit_reuse to run this diagnostic.',
    () async {
      final trace = _MemoryTrace('media_kit_reuse');
      final audioPath = await _createTraceWav();
      media_kit.MediaKit.ensureInitialized();
      final player = media_kit.Player(
        configuration: media_kit.PlayerConfiguration(bufferSize: _bufferSize),
      );

      try {
        await trace.record('start', 0);
        for (var index = 1; index <= _iterations; index += 1) {
          await player.open(media_kit.Media(audioPath), play: false);
          await player.setRate(index.isEven ? 1.5 : 1.0);
          await player.seek(Duration(milliseconds: (index * 137) % 1500));
          await player.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await player.pause();
          await player.seek(Duration(milliseconds: (index * 251) % 2500));
          await player.play();
          await Future<void>.delayed(const Duration(milliseconds: 30));
          await player.stop();
          if (_shouldRecord(index)) {
            await trace.record('after_iteration', index);
          }
        }
      } finally {
        await player.dispose();
      }
      await Future<void>.delayed(const Duration(seconds: 8));
      await trace.record('after_idle', _iterations);
      trace.printSummary();
    },
    timeout: const Timeout(Duration(minutes: 5)),
  );
}

int get _iterations {
  final value = int.tryParse(
    Platform.environment['HOGNET_VOICE_MEMORY_TRACE_ITERATIONS'] ?? '',
  );
  return value == null || value <= 0 ? _defaultIterations : value;
}

int get _bufferSize {
  final value = int.tryParse(
    Platform.environment['HOGNET_VOICE_MEMORY_TRACE_BUFFER_KB'] ?? '',
  );
  return (value == null || value <= 0 ? 512 : value) * 1024;
}

bool _shouldRecord(int iteration) =>
    iteration == 1 || iteration % 5 == 0 || iteration == _iterations;

Future<String> _createTraceWav() async {
  final configuredPath =
      Platform.environment['HOGNET_VOICE_MEMORY_TRACE_AUDIO_PATH'];
  if (configuredPath != null && configuredPath.isNotEmpty) {
    return configuredPath;
  }
  final directory = await Directory.systemTemp.createTemp(
    'hognet_voice_trace_',
  );
  final path = '${directory.path}${Platform.pathSeparator}voice-trace.wav';
  await File(
    path,
  ).writeAsBytes(_buildSineWav(duration: const Duration(seconds: 3)));
  return path;
}

Future<List<String>> _createTraceAudioFiles() async {
  final fileCount = _fileCount;
  final configuredPath =
      Platform.environment['HOGNET_VOICE_MEMORY_TRACE_AUDIO_PATH'];
  final directory = await Directory.systemTemp.createTemp(
    'hognet_voice_trace_files_',
  );
  if (configuredPath != null && configuredPath.isNotEmpty) {
    final source = File(configuredPath);
    final extension = configuredPath.contains('.')
        ? configuredPath.substring(configuredPath.lastIndexOf('.'))
        : '.audio';
    return Future.wait(
      List.generate(fileCount, (index) async {
        final path =
            '${directory.path}${Platform.pathSeparator}voice-$index$extension';
        await source.copy(path);
        return path;
      }),
    );
  }

  return Future.wait(
    List.generate(fileCount, (index) async {
      final path = '${directory.path}${Platform.pathSeparator}voice-$index.wav';
      await File(
        path,
      ).writeAsBytes(_buildSineWav(duration: const Duration(seconds: 3)));
      return path;
    }),
  );
}

int get _fileCount {
  final value = int.tryParse(
    Platform.environment['HOGNET_VOICE_MEMORY_TRACE_FILE_COUNT'] ?? '',
  );
  return value == null || value <= 0 ? 7 : value;
}

Uint8List _buildSineWav({required Duration duration}) {
  const sampleRate = 44100;
  const channelCount = 1;
  const bitsPerSample = 16;
  const bytesPerSample = bitsPerSample ~/ 8;
  final sampleCount = sampleRate * duration.inMilliseconds ~/ 1000;
  final dataSize = sampleCount * channelCount * bytesPerSample;
  final bytes = Uint8List(44 + dataSize);
  final data = ByteData.sublistView(bytes);

  void writeAscii(int offset, String value) {
    for (var index = 0; index < value.length; index += 1) {
      bytes[offset + index] = value.codeUnitAt(index);
    }
  }

  writeAscii(0, 'RIFF');
  data.setUint32(4, 36 + dataSize, Endian.little);
  writeAscii(8, 'WAVE');
  writeAscii(12, 'fmt ');
  data.setUint32(16, 16, Endian.little);
  data.setUint16(20, 1, Endian.little);
  data.setUint16(22, channelCount, Endian.little);
  data.setUint32(24, sampleRate, Endian.little);
  data.setUint32(28, sampleRate * channelCount * bytesPerSample, Endian.little);
  data.setUint16(32, channelCount * bytesPerSample, Endian.little);
  data.setUint16(34, bitsPerSample, Endian.little);
  writeAscii(36, 'data');
  data.setUint32(40, dataSize, Endian.little);

  for (var sample = 0; sample < sampleCount; sample += 1) {
    final phase = sample / sampleRate * 440 * math.pi * 2;
    final value = (math.sin(phase) * 0x3fff).round();
    data.setInt16(44 + sample * bytesPerSample, value, Endian.little);
  }

  return bytes;
}

class _MemoryTrace {
  _MemoryTrace(this.mode)
    : output = File(
        '${Directory.systemTemp.path}${Platform.pathSeparator}'
        'hognet_voice_memory_trace_$mode.jsonl',
      ) {
    output.writeAsStringSync('');
  }

  final String mode;
  final File output;
  final List<_MemorySample> samples = [];

  Future<void> record(String label, int iteration) async {
    final sample = _MemorySample.capture(
      mode: mode,
      label: label,
      iteration: iteration,
    );
    samples.add(sample);
    output.writeAsStringSync(
      '${jsonEncode(sample.toJson())}\n',
      mode: FileMode.append,
    );
  }

  void printSummary() {
    final first = samples.first;
    final last = samples.last;
    final maxRss = samples
        .map((sample) => sample.rssKb)
        .reduce((left, right) => left > right ? left : right);
    // ignore: avoid_print
    print(
      'voice memory trace [$mode]: '
      'rss ${_mb(first.rssKb)} -> ${_mb(last.rssKb)} MB, '
      'max ${_mb(maxRss)} MB, '
      'private_dirty ${_mb(first.privateDirtyKb)} -> '
      '${_mb(last.privateDirtyKb)} MB, '
      'log ${output.path}',
    );
  }
}

class _MemorySample {
  const _MemorySample({
    required this.mode,
    required this.label,
    required this.iteration,
    required this.rssKb,
    required this.pssKb,
    required this.privateDirtyKb,
    required this.processRssKb,
  });

  factory _MemorySample.capture({
    required String mode,
    required String label,
    required int iteration,
  }) {
    final smaps = _readSmapsRollup();
    return _MemorySample(
      mode: mode,
      label: label,
      iteration: iteration,
      rssKb: smaps['Rss'] ?? ProcessInfo.currentRss ~/ 1024,
      pssKb: smaps['Pss'] ?? 0,
      privateDirtyKb: smaps['Private_Dirty'] ?? 0,
      processRssKb: ProcessInfo.currentRss ~/ 1024,
    );
  }

  final String mode;
  final String label;
  final int iteration;
  final int rssKb;
  final int pssKb;
  final int privateDirtyKb;
  final int processRssKb;

  Map<String, Object?> toJson() => {
    'mode': mode,
    'label': label,
    'iteration': iteration,
    'rss_kb': rssKb,
    'pss_kb': pssKb,
    'private_dirty_kb': privateDirtyKb,
    'process_rss_kb': processRssKb,
    'timestamp': DateTime.now().toIso8601String(),
  };
}

Map<String, int> _readSmapsRollup() {
  final file = File('/proc/self/smaps_rollup');
  if (!file.existsSync()) {
    return const {};
  }
  final values = <String, int>{};
  for (final line in file.readAsLinesSync()) {
    final separator = line.indexOf(':');
    if (separator <= 0) {
      continue;
    }
    final key = line.substring(0, separator);
    final rest = line.substring(separator + 1).trim();
    final value = int.tryParse(rest.split(RegExp(r'\s+')).first);
    if (value != null) {
      values[key] = value;
    }
  }
  return values;
}

String _mb(int kb) => (kb / 1024).toStringAsFixed(1);
