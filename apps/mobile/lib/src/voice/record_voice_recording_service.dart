part of 'voice_recording_service.dart';

class RecordVoiceRecordingService implements VoiceRecordingService {
  RecordVoiceRecordingService({
    required this.temporaryDirectory,
    required this.linuxProbe,
    bool Function()? isLinux,
    bool Function()? isWindows,
  }) : _isLinux = isLinux ?? _defaultIsLinux,
       _isWindows = isWindows ?? _defaultIsWindows;

  static bool _defaultIsLinux() => Platform.isLinux;
  static bool _defaultIsWindows() => Platform.isWindows;

  final Directory temporaryDirectory;
  final LinuxVoicePackagingProbe linuxProbe;
  final bool Function() _isLinux;
  final bool Function() _isWindows;

  @override
  Future<bool> isAvailable() async {
    if (_isWindows()) {
      return false;
    }
    if (_isLinux()) {
      return linuxProbe.isAvailable();
    }
    return true;
  }

  @override
  Future<VoiceRecordingSession> start() async {
    if (_isWindows()) {
      throw StateError('voice recording is unavailable');
    }
    if (_isLinux()) {
      return LinuxFfmpegVoiceRecordingSession.start(
        temporaryDirectory: temporaryDirectory,
        probe: linuxProbe,
      );
    }
    final recorder = AudioRecorder();
    try {
      if (!await recorder.hasPermission()) {
        throw StateError('microphone permission denied');
      }
    } finally {
      await recorder.dispose();
    }
    return RecordPackageVoiceRecordingSession.start(
      temporaryDirectory: temporaryDirectory,
    );
  }
}
