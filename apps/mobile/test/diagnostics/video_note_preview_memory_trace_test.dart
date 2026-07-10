import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/widgets/video_note_inline_preview.dart';
import 'package:media_kit/media_kit.dart' as media_kit;
import 'package:media_kit_video/media_kit_video.dart' as media_kit_video;

const _traceEnv = 'HOGNET_VIDEO_NOTE_PREVIEW_MEMORY_TRACE';
const _defaultIterations = 30;
const _defaultVisiblePreviewCount = 10;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  final traceMode = Platform.environment[_traceEnv];

  testWidgets(
    'video note inline preview widget churn memory trace',
    skip: traceMode != 'widget_churn',
    (tester) async {
      final trace = _MemoryTrace('widget_churn');
      final videoPath = await _createTraceMp4();

      await trace.record('start', 0);
      for (var iteration = 1; iteration <= _iterations; iteration += 1) {
        await tester.pumpWidget(
          MaterialApp(
            home: Scaffold(
              body: Wrap(
                children: List.generate(
                  _visiblePreviewCount,
                  (index) => SizedBox.square(
                    dimension: 96,
                    child: VideoNoteInlinePreview(
                      key: Key('preview-$iteration-$index'),
                      path: videoPath,
                      paused: false,
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
        await tester.pump(const Duration(milliseconds: 250));
        await tester.pumpWidget(const SizedBox.shrink());
        await tester.pump(const Duration(milliseconds: 250));
        if (_shouldRecord(iteration)) {
          await trace.record('after_iteration', iteration);
        }
      }

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pump(const Duration(seconds: 8));
      await trace.record('after_idle', _iterations);
      trace.printSummary();
    },
    timeout: const Timeout(Duration(minutes: 5)),
  );

  test(
    'direct media kit video preview churn memory trace',
    skip: traceMode != 'direct_player_churn',
    () async {
      final trace = _MemoryTrace('direct_player_churn');
      final videoPath = await _createTraceMp4();
      media_kit.MediaKit.ensureInitialized();

      await trace.record('start', 0);
      for (var iteration = 1; iteration <= _iterations; iteration += 1) {
        final players = <media_kit.Player>[];
        try {
          for (var index = 0; index < _visiblePreviewCount; index += 1) {
            final player = media_kit.Player();
            players.add(player);
            media_kit_video.VideoController(player);
            await player.setVolume(0);
            await player.setPlaylistMode(media_kit.PlaylistMode.single);
            await player.open(media_kit.Media(videoPath), play: false);
            await player.play();
          }
          await Future<void>.delayed(const Duration(milliseconds: 250));
          for (final player in players) {
            await player.stop();
          }
        } finally {
          for (final player in players) {
            await player.dispose();
          }
        }
        await Future<void>.delayed(const Duration(milliseconds: 250));
        if (_shouldRecord(iteration)) {
          await trace.record('after_iteration', iteration);
        }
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
    Platform.environment['HOGNET_VIDEO_NOTE_PREVIEW_MEMORY_TRACE_ITERATIONS'] ??
        '',
  );
  return value == null || value <= 0 ? _defaultIterations : value;
}

int get _visiblePreviewCount {
  final value = int.tryParse(
    Platform.environment['HOGNET_VIDEO_NOTE_PREVIEW_MEMORY_TRACE_COUNT'] ?? '',
  );
  return value == null || value <= 0 ? _defaultVisiblePreviewCount : value;
}

bool _shouldRecord(int iteration) =>
    iteration == 1 || iteration % 5 == 0 || iteration == _iterations;

Future<String> _createTraceMp4() async {
  final configuredPath =
      Platform.environment['HOGNET_VIDEO_NOTE_PREVIEW_MEMORY_TRACE_VIDEO_PATH'];
  if (configuredPath != null && configuredPath.isNotEmpty) {
    return configuredPath;
  }

  final directory = await Directory.systemTemp.createTemp(
    'hognet_video_note_preview_trace_',
  );
  final path = '${directory.path}${Platform.pathSeparator}video-note.mp4';
  final result = await Process.run('ffmpeg', [
    '-hide_banner',
    '-loglevel',
    'error',
    '-y',
    '-f',
    'lavfi',
    '-i',
    'testsrc=size=128x128:rate=24:duration=1',
    '-f',
    'lavfi',
    '-i',
    'anullsrc=channel_layout=mono:sample_rate=44100',
    '-shortest',
    '-c:v',
    'libx264',
    '-pix_fmt',
    'yuv420p',
    '-c:a',
    'aac',
    '-movflags',
    '+faststart',
    path,
  ]);
  if (result.exitCode != 0) {
    throw StateError('ffmpeg failed: ${result.stderr}');
  }
  return path;
}

class _MemoryTrace {
  _MemoryTrace(this.mode)
    : output = File(
        '${Directory.systemTemp.path}${Platform.pathSeparator}'
        'hognet_video_note_preview_memory_trace_$mode.jsonl',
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
      'video note preview memory trace [$mode]: '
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
