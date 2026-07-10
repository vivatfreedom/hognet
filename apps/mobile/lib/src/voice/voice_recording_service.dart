import 'dart:async';
import 'dart:io';
import 'dart:math' as math;

import 'package:record/record.dart';

import '../hognet_api.dart';

part 'record_voice_recording_service.dart';
part 'record_package_voice_recording_session.dart';
part 'linux_ffmpeg_voice_recording_session.dart';
part 'voice_recording_metadata.dart';

const minVoiceDurationMillis = 700;
const maxVoiceDurationMillis = 10 * 60 * 1000;
const _linuxVoiceProbeTimeout = Duration(seconds: 1);

class RecordedVoiceMessage {
  const RecordedVoiceMessage({
    required this.path,
    required this.fileName,
    required this.mimeType,
    required this.sizeBytes,
    required this.durationMillis,
    required this.waveform,
  });

  final String path;
  final String fileName;
  final String mimeType;
  final int sizeBytes;
  final int durationMillis;
  final List<int> waveform;

  FileTransferInput toFileTransferInput() {
    return FileTransferInput(
      path: path,
      fileName: fileName,
      mimeType: mimeType,
      presentation: 'voice',
      voice: VoiceMessageMetadata(
        durationMillis: durationMillis,
        waveform: waveform,
      ),
    );
  }
}

abstract class VoiceRecordingSession {
  Stream<int> get elapsedMillis;
  Stream<List<int>> get liveWaveform;
  Future<RecordedVoiceMessage?> stop();
  Future<void> cancel();
}

abstract class VoiceRecordingService {
  Future<bool> isAvailable();
  Future<VoiceRecordingSession> start();
}

typedef VoiceExecutablePathProvider = Future<String> Function();
typedef VoiceFileExists = bool Function(String path);
typedef VoiceCanExecute = Future<bool> Function(String path);

class LinuxVoicePackagingProbe {
  const LinuxVoicePackagingProbe({
    required this.executablePathProvider,
    this.fileExists = _defaultFileExists,
    this.canExecute = _defaultCanExecute,
  });

  final VoiceExecutablePathProvider executablePathProvider;
  final VoiceFileExists fileExists;
  final VoiceCanExecute canExecute;

  Future<bool> isAvailable() async {
    try {
      final path = await executablePathProvider();
      return fileExists(path) && await canExecute(path);
    } catch (_) {
      return false;
    }
  }

  static bool _defaultFileExists(String path) => File(path).existsSync();

  static Future<bool> _defaultCanExecute(String path) async {
    final process = await Process.start(path, const ['-version']);
    final stdoutSubscription = process.stdout.listen((_) {});
    final stderrSubscription = process.stderr.listen((_) {});
    try {
      final exitCode = await process.exitCode.timeout(_linuxVoiceProbeTimeout);
      return exitCode == 0;
    } on TimeoutException {
      process.kill();
      try {
        await process.exitCode.timeout(const Duration(milliseconds: 250));
      } on TimeoutException {
        process.kill(ProcessSignal.sigkill);
        await process.exitCode;
      }
      return false;
    } finally {
      await stdoutSubscription.cancel();
      await stderrSubscription.cancel();
    }
  }
}

class DisabledVoiceRecordingService implements VoiceRecordingService {
  const DisabledVoiceRecordingService();

  @override
  Future<bool> isAvailable() async => false;

  @override
  Future<VoiceRecordingSession> start() {
    throw StateError('voice recording is unavailable');
  }
}
