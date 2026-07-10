import 'dart:async';
import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../video_note/video_note_playback_service.dart';

const double _idleVideoNoteSize = 176;
const double _activeVideoNoteSize = 220;

class VideoNoteMessageBubble extends StatelessWidget {
  const VideoNoteMessageBubble({
    super.key,
    required this.file,
    required this.isSentByMe,
    required this.timeAndStatus,
    this.onDownload,
    this.onPlay,
    this.onSeek,
    this.active = false,
    this.playing = false,
    this.progress = 0,
    this.playbackView,
    this.previewPlaybackView,
    this.localFileAvailable,
  });

  final FileItemSummary file;
  final bool isSentByMe;
  final Widget timeAndStatus;
  final Future<void> Function()? onDownload;
  final Future<void> Function()? onPlay;
  final Future<void> Function(double progress)? onSeek;
  final bool active;
  final bool playing;
  final double progress;
  final VideoNotePlaybackViewBuilder? playbackView;
  final VideoNotePlaybackViewBuilder? previewPlaybackView;
  final bool? localFileAvailable;

  @override
  Widget build(BuildContext context) {
    final hasLocalFile =
        localFileAvailable ??
        (file.localPath != null && file.localPath!.isNotEmpty);
    final canPlay = hasLocalFile && onPlay != null;
    final canDownload = !hasLocalFile && onDownload != null;
    final theme = Theme.of(context);
    final foreground = Colors.white;
    final clampedProgress = progress.clamp(0.0, 1.0);
    final durationMillis = file.videoNoteDurationMillis ?? 0;
    final duration = active
        ? _formatRemainingDuration(
            (durationMillis * (1 - clampedProgress)).round(),
          )
        : _formatDuration(durationMillis);
    final dimension = active ? _activeVideoNoteSize : _idleVideoNoteSize;
    final Widget media = active && playbackView != null
        ? playbackView!(fit: BoxFit.cover)
        : previewPlaybackView != null && hasLocalFile
        ? Stack(
            fit: StackFit.expand,
            children: [
              _Thumbnail(file: file, loading: false),
              previewPlaybackView!(fit: BoxFit.cover),
            ],
          )
        : _Thumbnail(file: file, loading: !hasLocalFile);
    final showDownload = canDownload;

    void toggleOrDownload() {
      if (canPlay) {
        unawaited(onPlay!());
      } else if (canDownload) {
        unawaited(onDownload!());
      }
    }

    void seekTo(Offset localPosition) {
      final seek = onSeek;
      if (!active || seek == null) {
        return;
      }
      final progress = _progressFromCirclePosition(
        localPosition,
        Size.square(dimension),
      );
      if (progress != null) {
        unawaited(seek(progress));
      }
    }

    return SizedBox(
      key: Key('video-note-bubble-${file.fileId}'),
      width: dimension,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          _VideoNoteCircleInteraction(
            onTap: canPlay ? toggleOrDownload : null,
            onSeek: active && onSeek != null ? seekTo : null,
            child: SizedBox.square(
              key: Key('video-note-circle-${file.fileId}'),
              dimension: dimension,
              child: ClipOval(
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    ColoredBox(
                      color: isSentByMe
                          ? theme.colorScheme.primary
                          : theme.colorScheme.surfaceContainerHighest,
                    ),
                    media,
                    DecoratedBox(
                      decoration: BoxDecoration(
                        gradient: LinearGradient(
                          begin: Alignment.topCenter,
                          end: Alignment.bottomCenter,
                          colors: [
                            Colors.black.withValues(alpha: 0.02),
                            Colors.black.withValues(alpha: 0.24),
                          ],
                        ),
                      ),
                    ),
                    if (active)
                      Positioned.fill(
                        child: Padding(
                          padding: EdgeInsets.all(playing ? 0 : 6),
                          child: SizedBox.expand(
                            key: Key('video-note-progress-ring-${file.fileId}'),
                            child: CircularProgressIndicator(
                              key: Key(
                                'video-note-progress-indicator-${file.fileId}',
                              ),
                              value: clampedProgress == 0
                                  ? null
                                  : clampedProgress,
                              strokeWidth: playing ? 3 : 5,
                              color: foreground.withValues(alpha: 0.9),
                              backgroundColor: Colors.white.withValues(
                                alpha: 0.24,
                              ),
                            ),
                          ),
                        ),
                      ),
                    if (showDownload)
                      Center(
                        child: _VideoNoteActionButton(
                          key: Key('video-note-download-${file.fileId}'),
                          icon: Icons.file_download_outlined,
                          onPressed: toggleOrDownload,
                        ),
                      ),
                  ],
                ),
              ),
            ),
          ),
          SizedBox(
            height: 20,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 14),
              child: Row(
                children: [
                  _OverlayText(
                    key: Key('video-note-duration-${file.fileId}'),
                    child: Text(
                      duration,
                      maxLines: 1,
                      style: theme.textTheme.labelMedium?.copyWith(
                        color: foreground,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                  ),
                  const Spacer(),
                  ConstrainedBox(
                    key: Key('video-note-status-${file.fileId}'),
                    constraints: const BoxConstraints(maxWidth: 86),
                    child: _OverlayText(
                      child: FittedBox(
                        fit: BoxFit.scaleDown,
                        alignment: Alignment.centerRight,
                        child: timeAndStatus,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _VideoNoteCircleInteraction extends StatefulWidget {
  const _VideoNoteCircleInteraction({
    required this.onTap,
    required this.onSeek,
    required this.child,
  });

  final VoidCallback? onTap;
  final void Function(Offset localPosition)? onSeek;
  final Widget child;

  @override
  State<_VideoNoteCircleInteraction> createState() =>
      _VideoNoteCircleInteractionState();
}

class _VideoNoteCircleInteractionState
    extends State<_VideoNoteCircleInteraction> {
  int? _pointer;
  Offset? _downPosition;
  bool _moved = false;

  @override
  Widget build(BuildContext context) {
    final listener = Listener(
      behavior: HitTestBehavior.opaque,
      onPointerDown: _handlePointerDown,
      onPointerMove: _handlePointerMove,
      onPointerUp: _handlePointerUp,
      onPointerCancel: _handlePointerCancel,
      child: widget.child,
    );

    if (widget.onSeek == null) {
      return listener;
    }

    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onHorizontalDragStart: (_) {},
      onHorizontalDragUpdate: (_) {},
      child: listener,
    );
  }

  void _handlePointerDown(PointerDownEvent event) {
    if (_pointer != null || event.buttons != kPrimaryButton) {
      return;
    }
    _pointer = event.pointer;
    _downPosition = event.localPosition;
    _moved = false;
  }

  void _handlePointerMove(PointerMoveEvent event) {
    if (event.pointer != _pointer) {
      return;
    }
    final downPosition = _downPosition;
    if (downPosition == null) {
      return;
    }
    if ((event.localPosition - downPosition).distance <= 3) {
      return;
    }
    _moved = true;
    widget.onSeek?.call(event.localPosition);
  }

  void _handlePointerUp(PointerUpEvent event) {
    if (event.pointer != _pointer) {
      return;
    }
    final downPosition = _downPosition;
    final tapped =
        !_moved &&
        downPosition != null &&
        (event.localPosition - downPosition).distance <= kTouchSlop;
    _clearPointer();
    if (tapped) {
      widget.onTap?.call();
    }
  }

  void _handlePointerCancel(PointerCancelEvent event) {
    if (event.pointer == _pointer) {
      _clearPointer();
    }
  }

  void _clearPointer() {
    _pointer = null;
    _downPosition = null;
    _moved = false;
  }
}

class _Thumbnail extends StatelessWidget {
  const _Thumbnail({required this.file, required this.loading});

  final FileItemSummary file;
  final bool loading;

  @override
  Widget build(BuildContext context) {
    final bytes = file.videoNoteThumbnailBytes;
    final thumbnail = bytes == null || bytes.isEmpty
        ? const _ThumbnailFallback()
        : Image.memory(
            Uint8List.fromList(bytes),
            fit: BoxFit.cover,
            gaplessPlayback: true,
            errorBuilder: (context, error, stackTrace) =>
                const _ThumbnailFallback(),
          );

    return KeyedSubtree(
      key: Key('video-note-thumbnail-${file.fileId}'),
      child: loading
          ? ImageFiltered(
              imageFilter: ui.ImageFilter.blur(sigmaX: 6, sigmaY: 6),
              child: Transform.scale(scale: 1.12, child: thumbnail),
            )
          : thumbnail,
    );
  }
}

class _ThumbnailFallback extends StatelessWidget {
  const _ThumbnailFallback();

  @override
  Widget build(BuildContext context) {
    return ColoredBox(
      color: Colors.black.withValues(alpha: 0.32),
      child: Center(
        child: Icon(
          Icons.video_library_outlined,
          size: 56,
          color: Colors.white.withValues(alpha: 0.82),
        ),
      ),
    );
  }
}

class _VideoNoteActionButton extends StatelessWidget {
  const _VideoNoteActionButton({
    super.key,
    required this.icon,
    required this.onPressed,
  });

  final IconData icon;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    return IconButton.filled(
      onPressed: onPressed,
      icon: Icon(icon),
      iconSize: 34,
      style: IconButton.styleFrom(
        fixedSize: const Size.square(58),
        backgroundColor: Colors.black.withValues(alpha: 0.44),
        foregroundColor: Colors.white,
      ),
    );
  }
}

class _OverlayText extends StatelessWidget {
  const _OverlayText({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    const shadows = [
      Shadow(color: Colors.black87, blurRadius: 4, offset: Offset(0, 1)),
    ];
    return DefaultTextStyle.merge(
      style: const TextStyle(
        color: Colors.white,
        shadows: shadows,
        fontWeight: FontWeight.w700,
      ),
      child: IconTheme.merge(
        data: const IconThemeData(color: Colors.white, shadows: shadows),
        child: child,
      ),
    );
  }
}

String _formatDuration(int durationMillis) {
  final safeDurationMillis = durationMillis < 0 ? 0 : durationMillis;
  final seconds = (safeDurationMillis + 999) ~/ 1000;
  final minutes = seconds ~/ 60;
  final rest = seconds % 60;
  return '$minutes:${rest.toString().padLeft(2, '0')}';
}

String _formatRemainingDuration(int durationMillis) {
  final safeDurationMillis = durationMillis < 0 ? 0 : durationMillis;
  final seconds = safeDurationMillis ~/ 1000;
  final minutes = seconds ~/ 60;
  final rest = seconds % 60;
  return '$minutes:${rest.toString().padLeft(2, '0')}';
}

double? _progressFromCirclePosition(Offset localPosition, Size size) {
  final radius = size.shortestSide / 2;
  if (radius <= 0) {
    return null;
  }
  final center = Offset(size.width / 2, size.height / 2);
  final delta = localPosition - center;
  if (delta.distance < radius * 0.2) {
    return null;
  }
  final radians = math.atan2(delta.dy, delta.dx);
  final normalized = (radians + math.pi / 2) / (math.pi * 2);
  final progress = normalized < 0 ? normalized + 1 : normalized;
  return progress.clamp(0.0, 1.0);
}
