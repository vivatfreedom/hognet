import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:path_provider/path_provider.dart';

import 'video_note_playback_service.dart';
import 'video_note_recording_service.dart';

VideoNotePlaybackService createDefaultVideoNotePlaybackService() {
  return MediaKitVideoNotePlaybackService();
}

Future<VideoNoteRecordingService> createDefaultVideoNoteRecordingService({
  TargetPlatform? platform,
}) async {
  final effectivePlatform = platform ?? defaultTargetPlatform;
  if (_isDesktopPlatform(effectivePlatform)) {
    return const DisabledVideoNoteRecordingService();
  }

  final temporaryDirectory = await getTemporaryDirectory();
  return createVideoNoteRecordingServiceForPlatform(
    platform: effectivePlatform,
    temporaryDirectory: Directory(
      _joinPath(temporaryDirectory.path, 'video-note-recordings'),
    ),
  );
}

VideoNoteRecordingService createVideoNoteRecordingServiceForPlatform({
  required TargetPlatform platform,
  Directory? temporaryDirectory,
}) {
  if (_isDesktopPlatform(platform)) {
    return const DisabledVideoNoteRecordingService();
  }
  if (platform == TargetPlatform.android || platform == TargetPlatform.iOS) {
    final directory = temporaryDirectory;
    if (directory == null) {
      throw ArgumentError.value(
        temporaryDirectory,
        'temporaryDirectory',
        'mobile video note recording requires a temporary directory',
      );
    }
    return CameraVideoNoteRecordingService(temporaryDirectory: directory);
  }
  return const DisabledVideoNoteRecordingService();
}

bool _isDesktopPlatform(TargetPlatform platform) {
  return platform == TargetPlatform.linux ||
      platform == TargetPlatform.macOS ||
      platform == TargetPlatform.windows;
}

String _joinPath(String first, String second) {
  return [first, second].join(Platform.pathSeparator);
}
