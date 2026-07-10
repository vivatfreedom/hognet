import 'package:flutter/material.dart';

import 'src/app.dart';
import 'src/background/foreground_mailbox_service.dart';
import 'src/hognet_api.dart';
import 'src/video_note/default_video_note_services.dart';
import 'src/voice/default_voice_services.dart';

export 'src/app.dart' show HognetApp;

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  initializeForegroundMailboxCommunication();
  final api = await RustHognetApi.initialize();
  final voiceRecordingService = await createDefaultVoiceRecordingService();
  final voicePlaybackService = createDefaultVoicePlaybackService();
  final videoNotePlaybackService = createDefaultVideoNotePlaybackService();
  final videoNoteRecordingService =
      await createDefaultVideoNoteRecordingService();
  runApp(
    HognetApp(
      api: api,
      voiceRecordingService: voiceRecordingService,
      voicePlaybackService: voicePlaybackService,
      videoNotePlaybackService: videoNotePlaybackService,
      videoNoteRecordingService: videoNoteRecordingService,
    ),
  );
}
