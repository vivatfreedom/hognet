part of 'voice_recording_service.dart';

const _voiceAmplitudeTick = Duration(milliseconds: 100);
const _aacVoiceRecordingFormat = VoiceRecordingFormat(
  config: RecordConfig(
    encoder: AudioEncoder.aacLc,
    bitRate: 64000,
    sampleRate: 44100,
    numChannels: 1,
  ),
  fileExtension: 'm4a',
  mimeType: 'audio/mp4',
);
const _windowsVoiceSampleRate = 16000;
const _windowsVoiceChannels = 1;
const _windowsVoiceRecordingFormat = VoiceRecordingFormat(
  config: RecordConfig(
    encoder: AudioEncoder.wav,
    bitRate: _windowsVoiceSampleRate * _windowsVoiceChannels * 16,
    sampleRate: _windowsVoiceSampleRate,
    numChannels: _windowsVoiceChannels,
  ),
  fileExtension: 'wav',
  mimeType: 'audio/wav',
);

class VoiceRecordingFormat {
  const VoiceRecordingFormat({
    required this.config,
    required this.fileExtension,
    required this.mimeType,
  });

  final RecordConfig config;
  final String fileExtension;
  final String mimeType;
}

class RecordPackageVoiceRecordingSession implements VoiceRecordingSession {
  RecordPackageVoiceRecordingSession._(
    this._recorder,
    this._path, {
    required this._mimeType,
    this._elapsedMillisForTest,
  });

  RecordPackageVoiceRecordingSession.test({
    required RecordPackageRecorder recorder,
    required String path,
    String mimeType = _voiceMimeType,
    int? elapsedMillisForTest,
  }) : this._(
         recorder,
         path,
         mimeType: mimeType,
         elapsedMillisForTest: elapsedMillisForTest,
       );

  final RecordPackageRecorder _recorder;
  final String _path;
  final String _mimeType;
  final int? _elapsedMillisForTest;
  final Stopwatch _stopwatch = Stopwatch();
  final _waveform = _BoundedVoiceWaveform();
  final StreamController<int> _elapsedMillisController =
      StreamController<int>.broadcast();
  final StreamController<List<int>> _liveWaveformController =
      StreamController<List<int>>.broadcast();

  StreamSubscription<Amplitude>? _amplitudeSubscription;
  Timer? _elapsedTimer;
  bool _closed = false;

  static Future<RecordPackageVoiceRecordingSession> start({
    required Directory temporaryDirectory,
    VoiceRecordingFormat? format,
  }) async {
    return _startWithRecorder(
      temporaryDirectory: temporaryDirectory,
      recorder: _AudioRecordPackageRecorder(AudioRecorder()),
      format: format ?? _recordingFormatForCurrentPlatform(),
    );
  }

  static Future<RecordPackageVoiceRecordingSession> startForTest({
    required Directory temporaryDirectory,
    required RecordPackageRecorder recorder,
    VoiceRecordingFormat? format,
  }) async {
    return _startWithRecorder(
      temporaryDirectory: temporaryDirectory,
      recorder: recorder,
      format: format ?? _aacVoiceRecordingFormat,
    );
  }

  static Future<RecordPackageVoiceRecordingSession> _startWithRecorder({
    required Directory temporaryDirectory,
    required RecordPackageRecorder recorder,
    required VoiceRecordingFormat format,
  }) async {
    await temporaryDirectory.create(recursive: true);
    final session = RecordPackageVoiceRecordingSession._(
      recorder,
      _voiceTempPath(temporaryDirectory, extension: format.fileExtension),
      mimeType: format.mimeType,
    );

    try {
      await recorder.start(format.config, path: session._path);
      session._beginTimers();
      session._amplitudeSubscription = recorder
          .onAmplitudeChanged(_voiceAmplitudeTick)
          .listen(session._recordAmplitude);
      return session;
    } catch (error, stackTrace) {
      session._stopElapsed();
      await session._disposeRecorderSessionIgnoringError();
      await _deleteFileIfPresent(session._path);
      Error.throwWithStackTrace(error, stackTrace);
    }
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
    final durationMillis =
        _elapsedMillisForTest ?? _stopwatch.elapsedMilliseconds;
    String? recordedPath;
    try {
      recordedPath = await _recorder.stop();
    } catch (error, stackTrace) {
      await _disposeRecorderSessionIgnoringError();
      await _deleteFileIfPresent(_path);
      Error.throwWithStackTrace(error, stackTrace);
    }
    await _disposeRecorderSessionIgnoringError();

    final outputPath = recordedPath ?? _path;
    try {
      final recorded = await _buildRecordedVoiceMessage(
        path: outputPath,
        mimeType: _mimeType,
        durationMillis: durationMillis,
        waveform: _waveform.snapshot(),
      );
      if (recorded == null) {
        await _deleteFileIfPresent(outputPath);
      }
      return recorded;
    } catch (error, stackTrace) {
      await _deleteFileIfPresent(outputPath);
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
    Object? cancelError;
    StackTrace? cancelStackTrace;
    Object? disposeError;
    StackTrace? disposeStackTrace;
    try {
      await _recorder.cancel();
    } catch (error, stackTrace) {
      cancelError = error;
      cancelStackTrace = stackTrace;
    }
    try {
      await _disposeRecorderSession();
    } catch (error, stackTrace) {
      disposeError = error;
      disposeStackTrace = stackTrace;
    } finally {
      await _deleteFileIfPresent(_path);
    }
    if (cancelError != null) {
      Error.throwWithStackTrace(cancelError, cancelStackTrace!);
    }
    if (disposeError != null) {
      Error.throwWithStackTrace(disposeError, disposeStackTrace!);
    }
  }

  void _beginTimers() {
    _stopwatch.start();
    _elapsedMillisController.add(0);
    _liveWaveformController.add(_waveform.snapshot());
    _elapsedTimer = Timer.periodic(_voiceElapsedTick, (_) {
      if (!_elapsedMillisController.isClosed) {
        _elapsedMillisController.add(_stopwatch.elapsedMilliseconds);
      }
    });
  }

  void _recordAmplitude(Amplitude amplitude) {
    _waveform.addDbfs(amplitude.current);
    if (!_liveWaveformController.isClosed) {
      _liveWaveformController.add(_waveform.snapshot());
    }
  }

  void _stopElapsed() {
    _elapsedTimer?.cancel();
    _elapsedTimer = null;
    _stopwatch.stop();
  }

  Future<void> _disposeRecorderSession() async {
    Object? cleanupError;
    StackTrace? cleanupStackTrace;
    try {
      await _amplitudeSubscription?.cancel();
    } catch (error, stackTrace) {
      cleanupError ??= error;
      cleanupStackTrace ??= stackTrace;
    }
    _amplitudeSubscription = null;
    try {
      await _recorder.dispose();
    } catch (error, stackTrace) {
      cleanupError ??= error;
      cleanupStackTrace ??= stackTrace;
    }
    try {
      await _elapsedMillisController.close();
    } catch (error, stackTrace) {
      cleanupError ??= error;
      cleanupStackTrace ??= stackTrace;
    }
    try {
      await _liveWaveformController.close();
    } catch (error, stackTrace) {
      cleanupError ??= error;
      cleanupStackTrace ??= stackTrace;
    }
    if (cleanupError != null) {
      Error.throwWithStackTrace(cleanupError, cleanupStackTrace!);
    }
  }

  Future<void> _disposeRecorderSessionIgnoringError() async {
    try {
      await _disposeRecorderSession();
    } catch (_) {}
  }
}

abstract class RecordPackageRecorder {
  Future<void> start(RecordConfig config, {required String path});
  Stream<Amplitude> onAmplitudeChanged(Duration interval);
  Future<String?> stop();
  Future<void> cancel();
  Future<void> dispose();
}

class _AudioRecordPackageRecorder implements RecordPackageRecorder {
  _AudioRecordPackageRecorder(this._recorder);

  final AudioRecorder _recorder;

  @override
  Future<void> start(RecordConfig config, {required String path}) =>
      _recorder.start(config, path: path);

  @override
  Stream<Amplitude> onAmplitudeChanged(Duration interval) =>
      _recorder.onAmplitudeChanged(interval);

  @override
  Future<String?> stop() => _recorder.stop();

  @override
  Future<void> cancel() => _recorder.cancel();

  @override
  Future<void> dispose() => _recorder.dispose();
}

VoiceRecordingFormat _recordingFormatForCurrentPlatform() {
  if (Platform.isWindows) {
    return _windowsVoiceRecordingFormat;
  }
  return _aacVoiceRecordingFormat;
}
