import 'dart:io';

import 'package:path_provider/path_provider.dart';

import 'voice_playback_service.dart';
import 'voice_recording_service.dart';

Future<VoiceRecordingService> createDefaultVoiceRecordingService() async {
  final temporaryDirectory = await getTemporaryDirectory();
  return RecordVoiceRecordingService(
    temporaryDirectory: Directory(
      _joinPath(temporaryDirectory.path, 'voice-recordings'),
    ),
    linuxProbe: LinuxVoicePackagingProbe(
      executablePathProvider: () async => bundledLinuxFfmpegPath(),
    ),
  );
}

VoicePlaybackService createDefaultVoicePlaybackService() {
  if (Platform.isLinux || Platform.isWindows) {
    return MediaKitVoicePlaybackService();
  }
  return JustAudioVoicePlaybackService();
}

String bundledLinuxFfmpegPath({String? resolvedExecutable}) {
  final executable = File(resolvedExecutable ?? Platform.resolvedExecutable);
  return _joinPath(executable.parent.path, 'data', 'ffmpeg', 'ffmpeg');
}

String _joinPath(String first, String second, [String? third, String? fourth]) {
  final parts = [first, second, ?third, ?fourth];
  return parts.join(Platform.pathSeparator);
}
