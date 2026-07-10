part of 'voice_recording_service.dart';

const _voiceStopTimeout = Duration(seconds: 3);

class LinuxFfmpegVoiceRecordingSession implements VoiceRecordingSession {
  LinuxFfmpegVoiceRecordingSession._(
    this._process,
    this._path,
    this._stdoutSubscription,
    this._stderrSubscription,
  );

  LinuxFfmpegVoiceRecordingSession.test({
    required LinuxFfmpegProcess process,
    required String path,
    StreamSubscription<List<int>>? stdoutSubscription,
    StreamSubscription<List<int>>? stderrSubscription,
  }) : this._(
         process,
         path,
         stdoutSubscription ?? _emptyByteSubscription(),
         stderrSubscription ?? _emptyByteSubscription(),
       );

  final LinuxFfmpegProcess _process;
  final String _path;
  final Stopwatch _stopwatch = Stopwatch();
  final StreamController<int> _elapsedMillisController =
      StreamController<int>.broadcast();
  final StreamController<List<int>> _liveWaveformController =
      StreamController<List<int>>.broadcast();
  final StreamSubscription<List<int>> _stdoutSubscription;
  final StreamSubscription<List<int>> _stderrSubscription;

  Timer? _elapsedTimer;
  bool _closed = false;

  static Future<LinuxFfmpegVoiceRecordingSession> start({
    required Directory temporaryDirectory,
    required LinuxVoicePackagingProbe probe,
  }) async {
    if (!await probe.isAvailable()) {
      throw StateError('voice recording is unavailable');
    }

    await temporaryDirectory.create(recursive: true);
    final executablePath = await probe.executablePathProvider();
    final outputPath = _voiceTempPath(temporaryDirectory);
    Process process;
    try {
      process = await Process.start(executablePath, [
        '-y',
        '-f',
        'pulse',
        '-i',
        'default',
        '-ac',
        '1',
        '-ar',
        '44100',
        '-b:a',
        '64k',
        '-c:a',
        'aac',
        outputPath,
      ]);
    } catch (_) {
      await _deleteFileIfPresent(outputPath);
      rethrow;
    }

    final session = LinuxFfmpegVoiceRecordingSession._(
      _ProcessLinuxFfmpegProcess(process),
      outputPath,
      process.stdout.listen((_) {}),
      process.stderr.listen((_) {}),
    );
    session._beginTimers();
    return session;
  }

  @override
  Stream<int> get elapsedMillis => _elapsedMillisController.stream;

  @override
  Stream<List<int>> get liveWaveform => _liveWaveformController.stream;

  @override
  Future<RecordedVoiceMessage?> stop() async {
    if (_closed) {
      return null;
    }
    _closed = true;
    _stopElapsed();
    final durationMillis = _stopwatch.elapsedMilliseconds;
    await _requestFfmpegStop();
    final result = await _waitForProcessExit();
    await _disposeProcessSession();

    if (!result.success) {
      await _deleteFileIfPresent(_path);
      return null;
    }

    try {
      final recorded = await _buildRecordedVoiceMessage(
        path: _path,
        durationMillis: durationMillis,
        waveform: _fallbackVoiceWaveform(),
      );
      if (recorded == null) {
        await _deleteFileIfPresent(_path);
      }
      return recorded;
    } catch (error, stackTrace) {
      await _deleteFileIfPresent(_path);
      Error.throwWithStackTrace(error, stackTrace);
    }
  }

  @override
  Future<void> cancel() async {
    if (_closed) {
      return;
    }
    _closed = true;
    _stopElapsed();
    _process.kill();
    await _waitForProcessExit();
    await _disposeProcessSession();
    await _deleteFileIfPresent(_path);
  }

  void _beginTimers() {
    _stopwatch.start();
    _elapsedMillisController.add(0);
    _liveWaveformController.add(_fallbackVoiceWaveform());
    _elapsedTimer = Timer.periodic(_voiceElapsedTick, (_) {
      if (!_elapsedMillisController.isClosed) {
        _elapsedMillisController.add(_stopwatch.elapsedMilliseconds);
      }
    });
  }

  void _stopElapsed() {
    _elapsedTimer?.cancel();
    _elapsedTimer = null;
    _stopwatch.stop();
  }

  Future<void> _requestFfmpegStop() async {
    try {
      _process.stdin.writeln('q');
      await _process.stdin.flush();
      await _process.stdin.close();
    } catch (_) {
      // The process may already have exited or closed stdin.
    }
  }

  Future<_LinuxFfmpegExitResult> _waitForProcessExit() async {
    try {
      final exitCode = await _process.exitCode.timeout(_voiceStopTimeout);
      return _LinuxFfmpegExitResult(exitCode: exitCode);
    } on TimeoutException {
      _process.kill();
      try {
        await _process.exitCode.timeout(_voiceStopTimeout);
      } on TimeoutException {
        _process.kill(ProcessSignal.sigkill);
        await _process.exitCode;
      }
      return const _LinuxFfmpegExitResult(exitCode: -1, timedOut: true);
    }
  }

  Future<void> _disposeProcessSession() async {
    try {
      await _stdoutSubscription.cancel();
    } catch (_) {}
    try {
      await _stderrSubscription.cancel();
    } catch (_) {}
    try {
      await _elapsedMillisController.close();
    } catch (_) {}
    try {
      await _liveWaveformController.close();
    } catch (_) {}
  }
}

abstract class LinuxFfmpegProcess {
  IOSink get stdin;
  Future<int> get exitCode;
  bool kill([ProcessSignal signal]);
}

class _ProcessLinuxFfmpegProcess implements LinuxFfmpegProcess {
  _ProcessLinuxFfmpegProcess(this._process);

  final Process _process;

  @override
  IOSink get stdin => _process.stdin;

  @override
  Future<int> get exitCode => _process.exitCode;

  @override
  bool kill([ProcessSignal signal = ProcessSignal.sigterm]) =>
      _process.kill(signal);
}

StreamSubscription<List<int>> _emptyByteSubscription() =>
    const Stream<List<int>>.empty().listen((_) {});

class _LinuxFfmpegExitResult {
  const _LinuxFfmpegExitResult({required this.exitCode, this.timedOut = false});

  final int exitCode;
  final bool timedOut;

  bool get success => !timedOut && exitCode == 0;
}
