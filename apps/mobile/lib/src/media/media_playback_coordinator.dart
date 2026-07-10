import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../video_note/video_note_playback_service.dart';
import '../voice/voice_playback_controller.dart';

enum MediaPlaybackKind { voice, videoNote }

@immutable
class MediaPlaybackItem {
  const MediaPlaybackItem._({
    required this.kind,
    required this.contactUserId,
    required this.contactDisplayName,
    required this.messageId,
    required this.messageCreatedAtMillis,
    required this.file,
  });

  const MediaPlaybackItem.voice({
    required String contactUserId,
    required String contactDisplayName,
    required String messageId,
    required int messageCreatedAtMillis,
    required FileItemSummary file,
  }) : this._(
         kind: MediaPlaybackKind.voice,
         contactUserId: contactUserId,
         contactDisplayName: contactDisplayName,
         messageId: messageId,
         messageCreatedAtMillis: messageCreatedAtMillis,
         file: file,
       );

  const MediaPlaybackItem.videoNote({
    required String contactUserId,
    required String contactDisplayName,
    required String messageId,
    required int messageCreatedAtMillis,
    required FileItemSummary file,
  }) : this._(
         kind: MediaPlaybackKind.videoNote,
         contactUserId: contactUserId,
         contactDisplayName: contactDisplayName,
         messageId: messageId,
         messageCreatedAtMillis: messageCreatedAtMillis,
         file: file,
       );

  final MediaPlaybackKind kind;
  final String contactUserId;
  final String contactDisplayName;
  final String messageId;
  final int messageCreatedAtMillis;
  final FileItemSummary file;

  String get fileId => file.fileId;

  Duration get duration {
    final millis = switch (kind) {
      MediaPlaybackKind.voice => file.voiceDurationMillis ?? 0,
      MediaPlaybackKind.videoNote => file.videoNoteDurationMillis ?? 0,
    };
    return Duration(milliseconds: millis < 0 ? 0 : millis);
  }

  String? get localPath => file.localPath;

  VoicePlaybackTrack toVoiceTrack() {
    return VoicePlaybackTrack(
      contactUserId: contactUserId,
      contactDisplayName: contactDisplayName,
      messageId: messageId,
      messageCreatedAtMillis: messageCreatedAtMillis,
      file: file,
    );
  }
}

@immutable
class MediaPlaybackState {
  const MediaPlaybackState({
    this.item,
    this.playing = false,
    this.position = Duration.zero,
    this.duration = Duration.zero,
    this.speed = 1.0,
    this.videoView,
  });

  const MediaPlaybackState.idle({double speed = 1.0}) : this(speed: speed);

  final MediaPlaybackItem? item;
  final bool playing;
  final Duration position;
  final Duration duration;
  final double speed;
  final VideoNotePlaybackViewBuilder? videoView;

  MediaPlaybackKind? get kind => item?.kind;
  String? get activeFileId => item?.fileId;

  double get progress {
    if (duration <= Duration.zero) {
      return 0;
    }
    return (position.inMilliseconds / duration.inMilliseconds).clamp(0.0, 1.0);
  }
}

class ChatMediaPlaybackCoordinator extends ValueNotifier<MediaPlaybackState> {
  ChatMediaPlaybackCoordinator({
    required this.voiceController,
    required this.videoNoteController,
    double initialSpeed = 1.0,
    this.onSpeedChanged,
  }) : _speed = normalizeVoicePlaybackSpeed(initialSpeed),
       super(
         MediaPlaybackState.idle(
           speed: normalizeVoicePlaybackSpeed(initialSpeed),
         ),
       ) {
    voiceController.addListener(_handleVoiceChanged);
    videoNoteController.addListener(_handleVideoNoteChanged);
  }

  final VoicePlaybackController voiceController;
  final VideoNotePlaybackController videoNoteController;
  final Future<void> Function(double speed)? onSpeedChanged;

  List<MediaPlaybackItem> _queue = const [];
  MediaPlaybackItem? _activeItem;
  double _speed;
  bool _disposed = false;
  bool _suppressIdleAdvance = false;

  Future<bool> isVoiceAvailable() => voiceController.isAvailable();
  Future<bool> isVideoNoteAvailable() => videoNoteController.isAvailable();

  Future<void> playOrToggle(
    MediaPlaybackItem item, {
    required List<MediaPlaybackItem> queue,
  }) async {
    _queue = List<MediaPlaybackItem>.unmodifiable(queue);
    final activeItem = _activeItem;
    if (activeItem != null &&
        activeItem.kind == item.kind &&
        activeItem.fileId == item.fileId) {
      await _toggleActive(item);
      return;
    }
    await _startItem(item);
  }

  Future<void> seek(MediaPlaybackItem item, double progress) async {
    if (_activeItem?.fileId != item.fileId) {
      await _startItem(item, initialProgress: progress);
      return;
    }
    switch (item.kind) {
      case MediaPlaybackKind.voice:
        await voiceController.seek(
          track: item.toVoiceTrack(),
          queue: [item.toVoiceTrack()],
          progress: progress,
        );
      case MediaPlaybackKind.videoNote:
        await videoNoteController.seek(fileId: item.fileId, progress: progress);
    }
  }

  Future<void> toggleActivePlayback() async {
    final item = _activeItem;
    if (item == null) {
      return;
    }
    await _toggleActive(item);
  }

  Future<void> cycleSpeed() async {
    final previousSpeed = _speed;
    final nextSpeed = nextVoicePlaybackSpeed(_speed);
    await setPreferredSpeed(nextSpeed, notify: false);
    _notifySpeedChanged(previousSpeed);
  }

  Future<void> setPreferredSpeed(double speed, {bool notify = false}) async {
    final previousSpeed = _speed;
    final nextSpeed = normalizeVoicePlaybackSpeed(speed);
    if ((nextSpeed - _speed).abs() < 0.01) {
      return;
    }
    await voiceController.setPreferredSpeed(nextSpeed);
    await videoNoteController.setPreferredSpeed(nextSpeed);
    _speed = nextSpeed;
    _emitStateFromActive();
    if (notify) {
      _notifySpeedChanged(previousSpeed);
    }
  }

  Future<void> stopAndHide() async {
    _suppressIdleAdvance = true;
    _activeItem = null;
    try {
      await voiceController.stopAndHide();
      await videoNoteController.stopPlayback();
      _setState(MediaPlaybackState.idle(speed: _speed));
    } finally {
      _suppressIdleAdvance = false;
    }
  }

  Future<void> _toggleActive(MediaPlaybackItem item) async {
    switch (item.kind) {
      case MediaPlaybackKind.voice:
        await voiceController.toggleActivePlayback();
      case MediaPlaybackKind.videoNote:
        await _playOrToggleVideo(item);
    }
  }

  Future<void> _startItem(
    MediaPlaybackItem item, {
    double? initialProgress,
  }) async {
    final localPath = item.localPath;
    if (localPath == null || localPath.isEmpty) {
      return;
    }
    _suppressIdleAdvance = true;
    _activeItem = item;
    try {
      await voiceController.setPreferredSpeed(_speed);
      await videoNoteController.setPreferredSpeed(_speed);
      switch (item.kind) {
        case MediaPlaybackKind.voice:
          await videoNoteController.stopPlayback();
          await voiceController.playOrToggle(
            track: item.toVoiceTrack(),
            queue: [item.toVoiceTrack()],
            initialPosition: _positionForProgress(item, initialProgress),
          );
        case MediaPlaybackKind.videoNote:
          await voiceController.stopAndHide();
          await _playOrToggleVideo(item);
          if (initialProgress case final progress?) {
            await videoNoteController.seek(
              fileId: item.fileId,
              progress: progress,
            );
          }
      }
      _emitStateFromActive();
    } finally {
      _suppressIdleAdvance = false;
    }
  }

  Future<void> _playOrToggleVideo(MediaPlaybackItem item) {
    final localPath = item.localPath;
    if (localPath == null || localPath.isEmpty) {
      return Future<void>.value();
    }
    return videoNoteController.playOrToggle(
      fileId: item.fileId,
      localPath: localPath,
      duration: item.duration,
    );
  }

  Duration? _positionForProgress(MediaPlaybackItem item, double? progress) {
    if (progress == null || item.duration <= Duration.zero) {
      return null;
    }
    return Duration(
      milliseconds: (item.duration.inMilliseconds * progress.clamp(0.0, 1.0))
          .round(),
    );
  }

  void _handleVoiceChanged() {
    final item = _activeItem;
    if (item?.kind != MediaPlaybackKind.voice) {
      return;
    }
    final state = voiceController.value;
    if (state.activeFileId == item!.fileId) {
      _setState(
        MediaPlaybackState(
          item: item,
          playing: state.playing,
          position: state.position,
          duration: item.duration,
          speed: _speed,
        ),
      );
      return;
    }
    if (state.activeFileId == null && !_suppressIdleAdvance) {
      unawaited(_advanceAfter(item));
    }
  }

  void _handleVideoNoteChanged() {
    final item = _activeItem;
    if (item?.kind != MediaPlaybackKind.videoNote) {
      return;
    }
    final state = videoNoteController.value;
    if (state.activeFileId == item!.fileId) {
      _setState(
        MediaPlaybackState(
          item: item,
          playing: state.playing,
          position: state.position,
          duration: state.duration,
          speed: _speed,
          videoView: state.view,
        ),
      );
      return;
    }
    if (state.activeFileId == null && !_suppressIdleAdvance) {
      unawaited(_advanceAfter(item));
    }
  }

  Future<void> _advanceAfter(MediaPlaybackItem completedItem) async {
    if (_activeItem?.fileId != completedItem.fileId || _disposed) {
      return;
    }
    final nextItem = _nextItemAfter(completedItem.fileId);
    if (nextItem == null) {
      _activeItem = null;
      _setState(MediaPlaybackState.idle(speed: _speed));
      return;
    }
    try {
      await _startItem(nextItem);
    } catch (_) {
      _activeItem = null;
      _setState(MediaPlaybackState.idle(speed: _speed));
    }
  }

  MediaPlaybackItem? _nextItemAfter(String fileId) {
    final index = _queue.indexWhere((item) => item.fileId == fileId);
    if (index < 0 || index + 1 >= _queue.length) {
      return null;
    }
    return _queue[index + 1];
  }

  void _emitStateFromActive() {
    final item = _activeItem;
    if (item == null) {
      _setState(MediaPlaybackState.idle(speed: _speed));
      return;
    }
    switch (item.kind) {
      case MediaPlaybackKind.voice:
        _handleVoiceChanged();
      case MediaPlaybackKind.videoNote:
        _handleVideoNoteChanged();
    }
  }

  void _notifySpeedChanged(double previousSpeed) {
    if ((previousSpeed - _speed).abs() < 0.01) {
      return;
    }
    final onSpeedChanged = this.onSpeedChanged;
    if (onSpeedChanged == null) {
      return;
    }
    unawaited(
      Future<void>.sync(() => onSpeedChanged(_speed)).catchError((_) {}),
    );
  }

  void _setState(MediaPlaybackState state) {
    if (!_disposed) {
      value = state;
    }
  }

  @override
  void dispose() {
    _disposed = true;
    voiceController.removeListener(_handleVoiceChanged);
    videoNoteController.removeListener(_handleVideoNoteChanged);
    super.dispose();
  }
}
