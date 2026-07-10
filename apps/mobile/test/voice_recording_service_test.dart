import 'dart:async';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/voice/voice_recording_service.dart';
import 'package:record/record.dart';

void main() {
  test(
    'probe hides microphone when bundled Linux recorder is missing',
    () async {
      final probe = LinuxVoicePackagingProbe(
        executablePathProvider: () async => '/tmp/hognet-missing-ffmpeg',
        fileExists: (_) => false,
        canExecute: (_) async => false,
      );

      expect(await probe.isAvailable(), isFalse);
    },
  );

  test('probe hides microphone when executable check throws', () async {
    final probe = LinuxVoicePackagingProbe(
      executablePathProvider: () async => '/tmp/hognet-ffmpeg',
      fileExists: (_) => true,
      canExecute: (_) async => throw const FileSystemException('probe failed'),
    );

    expect(await probe.isAvailable(), isFalse);
  });

  test(
    'record service reports unavailable on Linux when bundled recorder is missing',
    () async {
      if (!Platform.isLinux) {
        return;
      }

      final service = RecordVoiceRecordingService(
        temporaryDirectory: Directory.systemTemp,
        linuxProbe: LinuxVoicePackagingProbe(
          executablePathProvider: () async => '/tmp/hognet-missing-ffmpeg',
          fileExists: (_) => false,
          canExecute: (_) async => false,
        ),
      );

      expect(await service.isAvailable(), isFalse);
    },
  );

  test('record service reports unavailable on Windows', () async {
    final service = RecordVoiceRecordingService(
      temporaryDirectory: Directory.systemTemp,
      linuxProbe: LinuxVoicePackagingProbe(
        executablePathProvider: () async => '/tmp/hognet-missing-ffmpeg',
        fileExists: (_) => false,
        canExecute: (_) async => false,
      ),
      isLinux: () => false,
      isWindows: () => true,
    );

    expect(await service.isAvailable(), isFalse);
    await expectLater(service.start(), throwsA(isA<StateError>()));
  });

  test(
    'record service availability does not request permission on supported non-Linux desktops',
    () async {
      final service = RecordVoiceRecordingService(
        temporaryDirectory: Directory.systemTemp,
        linuxProbe: LinuxVoicePackagingProbe(
          executablePathProvider: () async => '/tmp/hognet-missing-ffmpeg',
          fileExists: (_) => false,
          canExecute: (_) async => false,
        ),
        isLinux: () => false,
        isWindows: () => false,
      );

      expect(await service.isAvailable(), isTrue);
    },
  );

  test('linux ffmpeg stop discards nonzero process output', () async {
    if (!Platform.isLinux) {
      return;
    }

    final temporaryDirectory = await Directory.systemTemp.createTemp(
      'hognet-voice-failed-ffmpeg-',
    );
    addTearDown(() async {
      if (await temporaryDirectory.exists()) {
        await temporaryDirectory.delete(recursive: true);
      }
    });

    final executable = File('${temporaryDirectory.path}/fake-ffmpeg.sh');
    await executable.writeAsString('''
#!/bin/sh
output=""
for argument in "\$@"; do
  output="\$argument"
done
printf "not-a-valid-recording" > "\$output"
exit 7
''');
    await Process.run('chmod', ['+x', executable.path]);

    final session = await LinuxFfmpegVoiceRecordingSession.start(
      temporaryDirectory: temporaryDirectory,
      probe: LinuxVoicePackagingProbe(
        executablePathProvider: () async => executable.path,
        fileExists: (_) => true,
        canExecute: (_) async => true,
      ),
    );

    final recorded = await session.stop();
    final outputs = await temporaryDirectory
        .list()
        .where((entity) => entity.path.endsWith('.m4a'))
        .toList();

    expect(recorded, isNull);
    expect(outputs, isEmpty);
  });

  test(
    'linux ffmpeg stop returns valid recording when cleanup throws',
    () async {
      final temporaryDirectory = await Directory.systemTemp.createTemp(
        'hognet-voice-linux-stop-success-cleanup-error-',
      );
      addTearDown(() async {
        if (await temporaryDirectory.exists()) {
          await temporaryDirectory.delete(recursive: true);
        }
      });

      final output = File('${temporaryDirectory.path}/voice.m4a');
      await output.writeAsBytes([1, 2, 3]);
      final session = LinuxFfmpegVoiceRecordingSession.test(
        process: FakeLinuxFfmpegProcess(exitCode: 0),
        path: output.path,
        stdoutSubscription: ThrowingStreamSubscription(),
      );

      final recorded = await session.stop();

      expect(recorded, isNotNull);
      expect(recorded?.path, output.path);
      expect(recorded?.sizeBytes, 3);
      expect(await output.exists(), isTrue);
    },
  );

  test('linux ffmpeg stop deletes failed output when cleanup throws', () async {
    final temporaryDirectory = await Directory.systemTemp.createTemp(
      'hognet-voice-linux-stop-failure-cleanup-error-',
    );
    addTearDown(() async {
      if (await temporaryDirectory.exists()) {
        await temporaryDirectory.delete(recursive: true);
      }
    });

    final output = File('${temporaryDirectory.path}/voice.m4a');
    await output.writeAsBytes([1, 2, 3]);
    final session = LinuxFfmpegVoiceRecordingSession.test(
      process: FakeLinuxFfmpegProcess(exitCode: 7),
      path: output.path,
      stdoutSubscription: ThrowingStreamSubscription(),
    );

    final recorded = await session.stop();

    expect(recorded, isNull);
    expect(await output.exists(), isFalse);
  });

  test('linux ffmpeg stop deletes invalid output', () async {
    final temporaryDirectory = await Directory.systemTemp.createTemp(
      'hognet-voice-linux-stop-invalid-',
    );
    addTearDown(() async {
      if (await temporaryDirectory.exists()) {
        await temporaryDirectory.delete(recursive: true);
      }
    });

    final output = File('${temporaryDirectory.path}/voice.m4a');
    await output.writeAsBytes([]);
    final session = LinuxFfmpegVoiceRecordingSession.test(
      process: FakeLinuxFfmpegProcess(exitCode: 0),
      path: output.path,
    );

    final recorded = await session.stop();

    expect(recorded, isNull);
    expect(await output.exists(), isFalse);
  });

  test('linux ffmpeg cancel deletes output when cleanup throws', () async {
    final temporaryDirectory = await Directory.systemTemp.createTemp(
      'hognet-voice-linux-cancel-cleanup-error-',
    );
    addTearDown(() async {
      if (await temporaryDirectory.exists()) {
        await temporaryDirectory.delete(recursive: true);
      }
    });

    final output = File('${temporaryDirectory.path}/voice.m4a');
    await output.writeAsBytes([1, 2, 3]);
    final process = FakeLinuxFfmpegProcess(exitCode: 0);
    final session = LinuxFfmpegVoiceRecordingSession.test(
      process: process,
      path: output.path,
      stdoutSubscription: ThrowingStreamSubscription(),
    );

    await session.cancel();

    expect(process.killed, isTrue);
    expect(await output.exists(), isFalse);
  });

  test('default Linux executable probe times out when process hangs', () async {
    if (!Platform.isLinux) {
      return;
    }

    final temporaryDirectory = await Directory.systemTemp.createTemp(
      'hognet-voice-hanging-probe-',
    );
    addTearDown(() async {
      if (await temporaryDirectory.exists()) {
        await temporaryDirectory.delete(recursive: true);
      }
    });

    final executable = File('${temporaryDirectory.path}/hanging-ffmpeg.sh');
    await executable.writeAsString('''
#!/bin/sh
sleep 3
exit 0
''');
    await Process.run('chmod', ['+x', executable.path]);

    final probe = LinuxVoicePackagingProbe(
      executablePathProvider: () async => executable.path,
    );

    expect(await probe.isAvailable(), isFalse);
  });

  test('default Linux executable probe terminates timed out process', () async {
    if (!Platform.isLinux) {
      return;
    }

    final temporaryDirectory = await Directory.systemTemp.createTemp(
      'hognet-voice-probe-kill-',
    );
    addTearDown(() async {
      if (await temporaryDirectory.exists()) {
        await temporaryDirectory.delete(recursive: true);
      }
    });

    final marker = File('${temporaryDirectory.path}/marker');
    final executable = File('${temporaryDirectory.path}/hanging-ffmpeg.sh');
    await executable.writeAsString('''
#!/bin/sh
trap 'printf terminated > "${marker.path}"; exit 0' TERM
sleep 3
printf completed > "${marker.path}"
exit 0
''');
    await Process.run('chmod', ['+x', executable.path]);

    final probe = LinuxVoicePackagingProbe(
      executablePathProvider: () async => executable.path,
    );

    expect(await probe.isAvailable(), isFalse);
    await Future<void>.delayed(const Duration(milliseconds: 2500));

    if (await marker.exists()) {
      expect(await marker.readAsString(), isNot('completed'));
    }
  });

  test('record package start cleans up after post-start failure', () async {
    final temporaryDirectory = await Directory.systemTemp.createTemp(
      'hognet-voice-record-start-error-',
    );
    addTearDown(() async {
      if (await temporaryDirectory.exists()) {
        await temporaryDirectory.delete(recursive: true);
      }
    });

    final recorder = PostStartFailureRecordPackageRecorder();
    TrackingTimer? elapsedTimer;

    await runZoned(
      () async {
        await expectLater(
          RecordPackageVoiceRecordingSession.startForTest(
            temporaryDirectory: temporaryDirectory,
            recorder: recorder,
          ),
          throwsStateError,
        );
      },
      zoneSpecification: ZoneSpecification(
        createPeriodicTimer: (self, parent, zone, duration, callback) {
          elapsedTimer = TrackingTimer();
          return elapsedTimer!;
        },
      ),
    );

    final outputs = await temporaryDirectory
        .list()
        .where((entity) => entity.path.endsWith('.m4a'))
        .toList();

    expect(recorder.disposed, isTrue);
    expect(elapsedTimer?.isActive, isFalse);
    expect(outputs, isEmpty);
  });

  test(
    'record package stop deletes output file when recorder throws',
    () async {
      final temporaryDirectory = await Directory.systemTemp.createTemp(
        'hognet-voice-record-stop-error-',
      );
      addTearDown(() async {
        if (await temporaryDirectory.exists()) {
          await temporaryDirectory.delete(recursive: true);
        }
      });

      final output = File('${temporaryDirectory.path}/voice.m4a');
      await output.writeAsBytes([1, 2, 3]);
      final recorder = ThrowingStopRecordPackageRecorder();
      final session = RecordPackageVoiceRecordingSession.test(
        recorder: recorder,
        path: output.path,
      );

      await expectLater(session.stop(), throwsStateError);

      expect(recorder.disposed, isTrue);
      expect(await output.exists(), isFalse);
    },
  );

  test(
    'record package stop deletes output file when dispose also throws',
    () async {
      final temporaryDirectory = await Directory.systemTemp.createTemp(
        'hognet-voice-record-stop-dispose-error-',
      );
      addTearDown(() async {
        if (await temporaryDirectory.exists()) {
          await temporaryDirectory.delete(recursive: true);
        }
      });

      final output = File('${temporaryDirectory.path}/voice.m4a');
      await output.writeAsBytes([1, 2, 3]);
      final session = RecordPackageVoiceRecordingSession.test(
        recorder: ThrowingStopAndDisposeRecordPackageRecorder(),
        path: output.path,
      );

      await expectLater(
        session.stop(),
        throwsA(predicate((error) => error.toString().contains('stop failed'))),
      );

      expect(await output.exists(), isFalse);
    },
  );

  test(
    'record package stop returns valid recording when dispose throws',
    () async {
      final temporaryDirectory = await Directory.systemTemp.createTemp(
        'hognet-voice-record-stop-success-dispose-error-',
      );
      addTearDown(() async {
        if (await temporaryDirectory.exists()) {
          await temporaryDirectory.delete(recursive: true);
        }
      });

      final output = File('${temporaryDirectory.path}/voice.m4a');
      await output.writeAsBytes([1, 2, 3]);
      final session = RecordPackageVoiceRecordingSession.test(
        recorder: SuccessfulStopThrowingDisposeRecordPackageRecorder(
          path: output.path,
        ),
        path: output.path,
      );

      final recorded = await session.stop();

      expect(recorded, isNotNull);
      expect(recorded?.path, output.path);
      expect(recorded?.sizeBytes, 3);
      expect(await output.exists(), isTrue);
    },
  );

  test('record package stop deletes recording over maximum duration', () async {
    final temporaryDirectory = await Directory.systemTemp.createTemp(
      'hognet-voice-record-over-max-duration-',
    );
    addTearDown(() async {
      if (await temporaryDirectory.exists()) {
        await temporaryDirectory.delete(recursive: true);
      }
    });

    final output = File('${temporaryDirectory.path}/voice.m4a');
    await output.writeAsBytes([1, 2, 3]);
    final session = RecordPackageVoiceRecordingSession.test(
      recorder: SuccessfulStopRecordPackageRecorder(path: output.path),
      path: output.path,
      elapsedMillisForTest: maxVoiceDurationMillis + 1,
    );

    final recorded = await session.stop();

    expect(recorded, isNull);
    expect(await output.exists(), isFalse);
  });

  test('record package stop expands short waveform to fixed length', () async {
    final temporaryDirectory = await Directory.systemTemp.createTemp(
      'hognet-voice-record-short-waveform-',
    );
    addTearDown(() async {
      if (await temporaryDirectory.exists()) {
        await temporaryDirectory.delete(recursive: true);
      }
    });

    final recorder = ManualAmplitudeRecordPackageRecorder();
    final session = await RecordPackageVoiceRecordingSession.startForTest(
      temporaryDirectory: temporaryDirectory,
      recorder: recorder,
    );
    recorder.addAmplitude(-80);
    recorder.addAmplitude(-30);
    recorder.addAmplitude(20);
    await Future<void>.delayed(Duration.zero);

    final recorded = await session.stop();

    expect(recorded, isNotNull);
    expect(recorded?.waveform, hasLength(48));
    expect(
      recorded?.waveform.every((sample) => sample >= 0 && sample <= 255),
      isTrue,
    );
  });

  test('record package start uses selected voice recording format', () async {
    final temporaryDirectory = await Directory.systemTemp.createTemp(
      'hognet-voice-record-format-',
    );
    addTearDown(() async {
      if (await temporaryDirectory.exists()) {
        await temporaryDirectory.delete(recursive: true);
      }
    });

    const format = VoiceRecordingFormat(
      config: RecordConfig(
        encoder: AudioEncoder.wav,
        bitRate: 256000,
        sampleRate: 16000,
        numChannels: 1,
      ),
      fileExtension: 'wav',
      mimeType: 'audio/wav',
    );
    final recorder = ManualAmplitudeRecordPackageRecorder();
    final session = await RecordPackageVoiceRecordingSession.startForTest(
      temporaryDirectory: temporaryDirectory,
      recorder: recorder,
      format: format,
    );

    final recorded = await session.stop();

    expect(recorder.config?.encoder, AudioEncoder.wav);
    expect(recorder.config?.bitRate, 256000);
    expect(recorder.config?.sampleRate, 16000);
    expect(recorder.config?.numChannels, 1);
    expect(recorder.startedPath, endsWith('.wav'));
    expect(recorded?.fileName, endsWith('.wav'));
    expect(recorded?.mimeType, 'audio/wav');
  });

  test(
    'record package stop deletes invalid output when dispose throws',
    () async {
      final temporaryDirectory = await Directory.systemTemp.createTemp(
        'hognet-voice-record-stop-invalid-dispose-error-',
      );
      addTearDown(() async {
        if (await temporaryDirectory.exists()) {
          await temporaryDirectory.delete(recursive: true);
        }
      });

      final output = File('${temporaryDirectory.path}/voice.m4a');
      await output.writeAsBytes([]);
      final session = RecordPackageVoiceRecordingSession.test(
        recorder: SuccessfulStopThrowingDisposeRecordPackageRecorder(
          path: output.path,
        ),
        path: output.path,
      );

      final recorded = await session.stop();

      expect(recorded, isNull);
      expect(await output.exists(), isFalse);
    },
  );

  test(
    'record package cancel deletes output file when dispose throws',
    () async {
      final temporaryDirectory = await Directory.systemTemp.createTemp(
        'hognet-voice-record-cancel-dispose-error-',
      );
      addTearDown(() async {
        if (await temporaryDirectory.exists()) {
          await temporaryDirectory.delete(recursive: true);
        }
      });

      final output = File('${temporaryDirectory.path}/voice.m4a');
      await output.writeAsBytes([1, 2, 3]);
      final session = RecordPackageVoiceRecordingSession.test(
        recorder: ThrowingDisposeRecordPackageRecorder(),
        path: output.path,
      );

      await expectLater(
        session.cancel(),
        throwsA(
          predicate((error) => error.toString().contains('dispose failed')),
        ),
      );

      expect(await output.exists(), isFalse);
    },
  );

  test('recorded voice converts to file transfer input', () {
    const voice = RecordedVoiceMessage(
      path: '/tmp/voice-message.m4a',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      sizeBytes: 4096,
      durationMillis: 4200,
      waveform: [0, 128, 255],
    );

    final input = voice.toFileTransferInput();

    expect(input.path, '/tmp/voice-message.m4a');
    expect(input.fileName, 'voice-message.m4a');
    expect(input.mimeType, 'audio/mp4');
    expect(input.presentation, 'voice');
    expect(input.voice?.durationMillis, 4200);
    expect(input.voice?.waveform, [0, 128, 255]);
  });
}

class PostStartFailureRecordPackageRecorder implements RecordPackageRecorder {
  bool disposed = false;

  @override
  Future<void> start(RecordConfig config, {required String path}) async {
    await File(path).writeAsBytes([1, 2, 3]);
  }

  @override
  Stream<Amplitude> onAmplitudeChanged(Duration interval) {
    throw StateError('amplitude failed');
  }

  @override
  Future<String?> stop() async => null;

  @override
  Future<void> cancel() async {}

  @override
  Future<void> dispose() async {
    disposed = true;
  }
}

class TrackingTimer implements Timer {
  @override
  bool isActive = true;

  @override
  int get tick => 0;

  @override
  void cancel() {
    isActive = false;
  }
}

class FakeLinuxFfmpegProcess implements LinuxFfmpegProcess {
  FakeLinuxFfmpegProcess({required int exitCode})
    : exitCode = Future<int>.value(exitCode) {
    final stdinController = StreamController<List<int>>();
    stdinController.stream.listen((_) {});
    stdin = IOSink(stdinController.sink);
  }

  @override
  final Future<int> exitCode;

  @override
  late final IOSink stdin;

  bool killed = false;

  @override
  bool kill([ProcessSignal signal = ProcessSignal.sigterm]) {
    killed = true;
    return true;
  }
}

class ThrowingStreamSubscription implements StreamSubscription<List<int>> {
  @override
  Future<void> cancel() async {
    throw StateError('cleanup failed');
  }

  @override
  void onData(void Function(List<int> data)? handleData) {}

  @override
  void onError(Function? handleError) {}

  @override
  void onDone(void Function()? handleDone) {}

  @override
  void pause([Future<void>? resumeSignal]) {}

  @override
  void resume() {}

  @override
  bool get isPaused => false;

  @override
  Future<E> asFuture<E>([E? futureValue]) => Future<E>.value(futureValue);
}

class ThrowingStopRecordPackageRecorder implements RecordPackageRecorder {
  bool disposed = false;

  @override
  Future<void> start(RecordConfig config, {required String path}) async {}

  @override
  Stream<Amplitude> onAmplitudeChanged(Duration interval) =>
      const Stream<Amplitude>.empty();

  @override
  Future<String?> stop() async {
    throw StateError('stop failed');
  }

  @override
  Future<void> cancel() async {}

  @override
  Future<void> dispose() async {
    disposed = true;
  }
}

class ThrowingStopAndDisposeRecordPackageRecorder
    implements RecordPackageRecorder {
  @override
  Future<void> start(RecordConfig config, {required String path}) async {}

  @override
  Stream<Amplitude> onAmplitudeChanged(Duration interval) =>
      const Stream<Amplitude>.empty();

  @override
  Future<String?> stop() async {
    throw StateError('stop failed');
  }

  @override
  Future<void> cancel() async {}

  @override
  Future<void> dispose() async {
    throw StateError('dispose failed');
  }
}

class SuccessfulStopThrowingDisposeRecordPackageRecorder
    implements RecordPackageRecorder {
  SuccessfulStopThrowingDisposeRecordPackageRecorder({required this.path});

  final String path;

  @override
  Future<void> start(RecordConfig config, {required String path}) async {}

  @override
  Stream<Amplitude> onAmplitudeChanged(Duration interval) =>
      const Stream<Amplitude>.empty();

  @override
  Future<String?> stop() async => path;

  @override
  Future<void> cancel() async {}

  @override
  Future<void> dispose() async {
    throw StateError('dispose failed');
  }
}

class SuccessfulStopRecordPackageRecorder implements RecordPackageRecorder {
  SuccessfulStopRecordPackageRecorder({required this.path});

  final String path;

  @override
  Future<void> start(RecordConfig config, {required String path}) async {}

  @override
  Stream<Amplitude> onAmplitudeChanged(Duration interval) =>
      const Stream<Amplitude>.empty();

  @override
  Future<String?> stop() async => path;

  @override
  Future<void> cancel() async {}

  @override
  Future<void> dispose() async {}
}

class ManualAmplitudeRecordPackageRecorder implements RecordPackageRecorder {
  final _amplitudes = StreamController<Amplitude>();
  String? _path;
  RecordConfig? config;

  String? get startedPath => _path;

  void addAmplitude(double current) {
    _amplitudes.add(Amplitude(current: current, max: current));
  }

  @override
  Future<void> start(RecordConfig config, {required String path}) async {
    this.config = config;
    _path = path;
    await File(path).writeAsBytes([1, 2, 3]);
  }

  @override
  Stream<Amplitude> onAmplitudeChanged(Duration interval) => _amplitudes.stream;

  @override
  Future<String?> stop() async => _path;

  @override
  Future<void> cancel() async {}

  @override
  Future<void> dispose() async {
    await _amplitudes.close();
  }
}

class ThrowingDisposeRecordPackageRecorder implements RecordPackageRecorder {
  @override
  Future<void> start(RecordConfig config, {required String path}) async {}

  @override
  Stream<Amplitude> onAmplitudeChanged(Duration interval) =>
      const Stream<Amplitude>.empty();

  @override
  Future<String?> stop() async => null;

  @override
  Future<void> cancel() async {}

  @override
  Future<void> dispose() async {
    throw StateError('dispose failed');
  }
}
