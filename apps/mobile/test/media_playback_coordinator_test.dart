import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/media/media_playback_coordinator.dart';
import 'package:hognet_mobile/src/video_note/video_note_playback_service.dart';
import 'package:hognet_mobile/src/voice/voice_playback_controller.dart';
import 'package:hognet_mobile/src/voice/voice_playback_service.dart';

void main() {
  test(
    'mixed queue advances video video voice video voice in message order',
    () async {
      final voiceService = FakeVoicePlaybackService();
      final videoService = FakeVideoNotePlaybackService();
      final voiceController = VoicePlaybackController(service: voiceService);
      final videoController = VideoNotePlaybackController(
        service: videoService,
      );
      final coordinator = ChatMediaPlaybackCoordinator(
        voiceController: voiceController,
        videoNoteController: videoController,
      );
      addTearDown(coordinator.dispose);

      final queue = [
        videoItem('file:video-1'),
        videoItem('file:video-2'),
        voiceItem('file:voice-1'),
        videoItem('file:video-3'),
        voiceItem('file:voice-2'),
      ];

      await coordinator.playOrToggle(queue[0], queue: queue);
      expect(coordinator.value.activeFileId, 'file:video-1');
      expect(coordinator.value.kind, MediaPlaybackKind.videoNote);

      videoService.handles.last.completedController.add(null);
      await pumpEventQueue();
      expect(coordinator.value.activeFileId, 'file:video-2');
      expect(coordinator.value.kind, MediaPlaybackKind.videoNote);

      videoService.handles.last.completedController.add(null);
      await pumpEventQueue();
      expect(coordinator.value.activeFileId, 'file:voice-1');
      expect(coordinator.value.kind, MediaPlaybackKind.voice);

      voiceService.handles.last.completedController.add(null);
      await pumpEventQueue();
      expect(coordinator.value.activeFileId, 'file:video-3');
      expect(coordinator.value.kind, MediaPlaybackKind.videoNote);

      videoService.handles.last.completedController.add(null);
      await pumpEventQueue();
      expect(coordinator.value.activeFileId, 'file:voice-2');
      expect(coordinator.value.kind, MediaPlaybackKind.voice);
    },
  );

  test('starting another media kind stops the previous backend', () async {
    final voiceService = FakeVoicePlaybackService();
    final videoService = FakeVideoNotePlaybackService();
    final coordinator = ChatMediaPlaybackCoordinator(
      voiceController: VoicePlaybackController(service: voiceService),
      videoNoteController: VideoNotePlaybackController(service: videoService),
    );
    addTearDown(coordinator.dispose);

    final voice = voiceItem('file:voice-1');
    final video = videoItem('file:video-1');

    await coordinator.playOrToggle(voice, queue: [voice, video]);
    expect(voiceService.handles.single.stopCount, 0);

    await coordinator.playOrToggle(video, queue: [voice, video]);
    expect(voiceService.handles.single.stopCount, 1);
    expect(coordinator.value.activeFileId, 'file:video-1');
  });

  test(
    'speed applies to voice and video backends and is persisted once',
    () async {
      final voiceService = FakeVoicePlaybackService();
      final videoService = FakeVideoNotePlaybackService();
      final savedSpeeds = <double>[];
      final coordinator = ChatMediaPlaybackCoordinator(
        voiceController: VoicePlaybackController(service: voiceService),
        videoNoteController: VideoNotePlaybackController(service: videoService),
        onSpeedChanged: (speed) async {
          savedSpeeds.add(speed);
        },
      );
      addTearDown(coordinator.dispose);

      final voice = voiceItem('file:voice-1');
      final video = videoItem('file:video-1');

      await coordinator.playOrToggle(video, queue: [video, voice]);
      await coordinator.cycleSpeed();

      expect(videoService.handles.single.speed, 1.5);
      expect(coordinator.value.speed, 1.5);
      expect(savedSpeeds, [1.5]);

      videoService.handles.last.completedController.add(null);
      await pumpEventQueue();

      expect(coordinator.value.activeFileId, 'file:voice-1');
      expect(voiceService.handles.single.speed, 1.5);
    },
  );
}

MediaPlaybackItem voiceItem(String fileId) {
  return MediaPlaybackItem.voice(
    contactUserId: 'user:alice',
    contactDisplayName: 'Alice',
    messageId: 'message:$fileId',
    messageCreatedAtMillis: 10,
    file: FileItemSummary(
      fileId: fileId,
      fileName: '$fileId.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 128,
      localPath: '/tmp/$fileId.m4a',
      status: 'ready',
      voiceDurationMillis: 5000,
    ),
  );
}

MediaPlaybackItem videoItem(String fileId) {
  return MediaPlaybackItem.videoNote(
    contactUserId: 'user:alice',
    contactDisplayName: 'Alice',
    messageId: 'message:$fileId',
    messageCreatedAtMillis: 10,
    file: FileItemSummary(
      fileId: fileId,
      fileName: '$fileId.mp4',
      mimeType: 'video/mp4',
      presentation: 'video_note',
      size: 128,
      localPath: '/tmp/$fileId.mp4',
      status: 'ready',
      videoNoteDurationMillis: 5000,
    ),
  );
}

class FakeVoicePlaybackService implements VoicePlaybackService {
  final handles = <FakeVoicePlaybackHandle>[];

  @override
  Future<bool> isAvailable() async => true;

  @override
  Future<VoicePlaybackHandle> open(String path) async {
    final handle = FakeVoicePlaybackHandle();
    handles.add(handle);
    return handle;
  }
}

class FakeVoicePlaybackHandle implements VoicePlaybackHandle {
  final positionController = StreamController<Duration>.broadcast();
  final playingController = StreamController<bool>.broadcast();
  final completedController = StreamController<void>.broadcast();
  int stopCount = 0;
  int disposeCount = 0;
  double speed = 1.0;

  @override
  Stream<Duration> get position => positionController.stream;

  @override
  Stream<bool> get playing => playingController.stream;

  @override
  Stream<void> get completed => completedController.stream;

  @override
  Future<void> play() async {
    playingController.add(true);
  }

  @override
  Future<void> pause() async {
    playingController.add(false);
  }

  @override
  Future<void> seek(Duration position) async {
    positionController.add(position);
  }

  @override
  Future<void> setSpeed(double speed) async {
    this.speed = speed;
  }

  @override
  Future<void> stop() async {
    stopCount += 1;
  }

  @override
  Future<void> dispose() async {
    disposeCount += 1;
    await positionController.close();
    await playingController.close();
    await completedController.close();
  }
}

class FakeVideoNotePlaybackService implements VideoNotePlaybackService {
  final handles = <FakeVideoNotePlaybackHandle>[];

  @override
  Future<bool> isAvailable() async => true;

  @override
  Future<VideoNotePlaybackHandle> open(String path) async {
    final handle = FakeVideoNotePlaybackHandle();
    handles.add(handle);
    return handle;
  }
}

class FakeVideoNotePlaybackHandle implements VideoNotePlaybackHandle {
  final positionController = StreamController<Duration>.broadcast();
  final playingController = StreamController<bool>.broadcast();
  final completedController = StreamController<void>.broadcast();
  int stopCount = 0;
  int disposeCount = 0;
  double speed = 1.0;

  @override
  Stream<Duration> get position => positionController.stream;

  @override
  Stream<bool> get playing => playingController.stream;

  @override
  Stream<void> get completed => completedController.stream;

  @override
  Widget buildView({BoxFit fit = BoxFit.cover}) => const SizedBox.shrink();

  @override
  Future<void> play() async {
    playingController.add(true);
  }

  @override
  Future<void> pause() async {
    playingController.add(false);
  }

  @override
  Future<void> seek(Duration position) async {
    positionController.add(position);
  }

  @override
  Future<void> setSpeed(double speed) async {
    this.speed = speed;
  }

  @override
  Future<void> stop() async {
    stopCount += 1;
  }

  @override
  Future<void> dispose() async {
    disposeCount += 1;
    await positionController.close();
    await playingController.close();
    await completedController.close();
  }
}
