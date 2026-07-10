import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/voice/default_voice_services.dart';
import 'package:hognet_mobile/src/voice/voice_recording_service.dart';

void main() {
  test('Linux bundled recorder path is resolved beside app data', () {
    expect(
      bundledLinuxFfmpegPath(resolvedExecutable: '/opt/hognet/hognet_mobile'),
      '/opt/hognet/data/ffmpeg/ffmpeg',
    );
  });

  test('Linux probe requires executable recorder', () async {
    final probe = LinuxVoicePackagingProbe(
      executablePathProvider: () async => '/opt/hognet/ffmpeg',
      fileExists: (_) => true,
      canExecute: (_) async => false,
    );

    expect(await probe.isAvailable(), isFalse);
  });
}
