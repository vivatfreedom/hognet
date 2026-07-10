import 'dart:async';

import 'package:flutter/material.dart';
import 'package:media_kit/media_kit.dart' as media_kit;
import 'package:media_kit_video/media_kit_video.dart' as media_kit_video;

class VideoNoteInlinePreview extends StatefulWidget {
  const VideoNoteInlinePreview({
    super.key,
    required this.path,
    required this.paused,
    this.fit = BoxFit.cover,
    this.playerFactory = _createMediaKitInlinePreviewPlayer,
  });

  final String path;
  final bool paused;
  final BoxFit fit;
  final VideoNoteInlinePreviewPlayerFactory playerFactory;

  @override
  State<VideoNoteInlinePreview> createState() => _VideoNoteInlinePreviewState();
}

typedef VideoNoteInlinePreviewPlayerFactory =
    VideoNoteInlinePreviewPlayer Function();

abstract class VideoNoteInlinePreviewPlayer {
  Stream<void> get completed;
  Widget buildView({BoxFit fit});
  Future<void> open(String path);
  Future<void> play();
  Future<void> pause();
  Future<void> seek(Duration position);
  Future<void> stop();
  Future<void> dispose();
}

class _VideoNoteInlinePreviewState extends State<VideoNoteInlinePreview> {
  static bool _mediaKitInitialized = false;

  VideoNoteInlinePreviewPlayer? _player;
  StreamSubscription<void>? _completionSubscription;
  String? _openedPath;

  @override
  void initState() {
    super.initState();
    unawaited(_open());
  }

  @override
  void didUpdateWidget(covariant VideoNoteInlinePreview oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.path != widget.path) {
      unawaited(_open());
      return;
    }
    if (oldWidget.paused != widget.paused) {
      unawaited(_syncPaused());
    }
  }

  @override
  Widget build(BuildContext context) {
    final player = _player;
    if (player == null) {
      return const SizedBox.shrink();
    }

    return player.buildView(fit: widget.fit);
  }

  Future<void> _open() async {
    _ensureInitialized();
    final previous = _player;
    final previousCompletionSubscription = _completionSubscription;
    _player = null;
    _completionSubscription = null;
    _openedPath = null;
    if (mounted) {
      setState(() {});
    }
    await previousCompletionSubscription?.cancel();
    if (previous != null) {
      await _disposePlayer(previous);
    }

    final player = widget.playerFactory();
    try {
      await player.open(widget.path);
      if (!mounted) {
        await _disposePlayer(player);
        return;
      }
      _player = player;
      _openedPath = widget.path;
      _completionSubscription = player.completed.listen((_) {
        unawaited(_replayAfterCompletion(player, widget.path));
      });
      setState(() {});
      await _syncPaused();
    } catch (_) {
      await _disposePlayer(player);
    }
  }

  Future<void> _syncPaused() async {
    final player = _player;
    if (player == null || _openedPath != widget.path) {
      return;
    }
    try {
      if (widget.paused) {
        await player.pause();
      } else {
        await player.play();
      }
    } catch (_) {
      // Preview playback is opportunistic; the static thumbnail remains visible.
    }
  }

  Future<void> _replayAfterCompletion(
    VideoNoteInlinePreviewPlayer player,
    String path,
  ) async {
    if (!mounted ||
        !identical(_player, player) ||
        _openedPath != path ||
        widget.paused) {
      return;
    }
    try {
      await player.seek(Duration.zero);
      if (!mounted ||
          !identical(_player, player) ||
          _openedPath != path ||
          widget.paused) {
        return;
      }
      await player.play();
    } catch (_) {
      // Preview playback is opportunistic; the static thumbnail remains visible.
    }
  }

  static void _ensureInitialized() {
    if (_mediaKitInitialized) {
      return;
    }
    media_kit.MediaKit.ensureInitialized();
    _mediaKitInitialized = true;
  }

  static Future<void> _disposePlayer(
    VideoNoteInlinePreviewPlayer player,
  ) async {
    try {
      await player.stop();
    } catch (_) {
      // Native resources still need to be released.
    } finally {
      await player.dispose();
    }
  }

  @override
  void dispose() {
    final player = _player;
    final completionSubscription = _completionSubscription;
    _player = null;
    _completionSubscription = null;
    if (player != null) {
      unawaited(() async {
        await completionSubscription?.cancel();
        await _disposePlayer(player);
      }());
    }
    super.dispose();
  }
}

VideoNoteInlinePreviewPlayer _createMediaKitInlinePreviewPlayer() {
  final player = media_kit.Player();
  return _MediaKitVideoNoteInlinePreviewPlayer(
    player,
    media_kit_video.VideoController(player),
  );
}

class _MediaKitVideoNoteInlinePreviewPlayer
    implements VideoNoteInlinePreviewPlayer {
  _MediaKitVideoNoteInlinePreviewPlayer(this._player, this._controller);

  final media_kit.Player _player;
  final media_kit_video.VideoController _controller;

  @override
  Stream<void> get completed =>
      _player.stream.completed.where((completed) => completed).map((_) {});

  @override
  Widget buildView({BoxFit fit = BoxFit.cover}) {
    return media_kit_video.Video(
      controller: _controller,
      fit: fit,
      controls: media_kit_video.NoVideoControls,
      wakelock: false,
    );
  }

  @override
  Future<void> open(String path) async {
    await _player.setVolume(0);
    await _player.setPlaylistMode(media_kit.PlaylistMode.single);
    await _player.open(media_kit.Media(path), play: false);
  }

  @override
  Future<void> play() => _player.play();

  @override
  Future<void> pause() => _player.pause();

  @override
  Future<void> seek(Duration position) => _player.seek(position);

  @override
  Future<void> stop() => _player.stop();

  @override
  Future<void> dispose() => _player.dispose();
}
