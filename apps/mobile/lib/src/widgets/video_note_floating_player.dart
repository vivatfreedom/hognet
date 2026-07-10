import 'dart:async';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter/material.dart';

import '../media/media_playback_coordinator.dart';

const double _floatingVideoNoteSize = 96;
const double _floatingVideoNoteMargin = 18;

class VideoNoteFloatingPlayerOverlay extends StatefulWidget {
  const VideoNoteFloatingPlayerOverlay({
    super.key,
    required this.state,
    required this.visible,
    required this.onOpenItem,
    required this.onDismiss,
  });

  final MediaPlaybackState state;
  final bool visible;
  final ValueChanged<MediaPlaybackItem> onOpenItem;
  final Future<void> Function() onDismiss;

  @override
  State<VideoNoteFloatingPlayerOverlay> createState() =>
      _VideoNoteFloatingPlayerOverlayState();
}

class _VideoNoteFloatingPlayerOverlayState
    extends State<VideoNoteFloatingPlayerOverlay> {
  Offset? _position;

  @override
  Widget build(BuildContext context) {
    final item = widget.state.item;
    if (!widget.visible || item?.kind != MediaPlaybackKind.videoNote) {
      return const SizedBox.shrink();
    }

    return Positioned.fill(
      child: LayoutBuilder(
        builder: (context, constraints) {
          final position = _resolvedPosition(constraints);
          return Stack(
            children: [
              Positioned(
                left: position.dx,
                top: position.dy,
                width: _floatingVideoNoteSize,
                height: _floatingVideoNoteSize,
                child: GestureDetector(
                  key: const Key('video-note-floating-player'),
                  behavior: HitTestBehavior.opaque,
                  onTap: () => widget.onOpenItem(item!),
                  onPanUpdate: (details) {
                    setState(() {
                      _position =
                          _resolvedPosition(constraints) + details.delta;
                    });
                  },
                  onPanEnd: (_) {
                    final current = _resolvedPosition(constraints);
                    if (_isDismissed(current, constraints)) {
                      setState(() {
                        _position = null;
                      });
                      unawaited(widget.onDismiss().catchError((_) {}));
                      return;
                    }
                    setState(() {
                      _position = _clampedPosition(current, constraints);
                    });
                  },
                  child: _FloatingVideoNoteCircle(state: widget.state),
                ),
              ),
            ],
          );
        },
      ),
    );
  }

  Offset _resolvedPosition(BoxConstraints constraints) {
    final maxWidth = constraints.maxWidth.isFinite
        ? constraints.maxWidth
        : _floatingVideoNoteSize + (_floatingVideoNoteMargin * 2);
    return _position ??
        Offset(
          math.max(
            _floatingVideoNoteMargin,
            maxWidth - _floatingVideoNoteSize - _floatingVideoNoteMargin,
          ),
          _floatingVideoNoteMargin,
        );
  }

  bool _isDismissed(Offset position, BoxConstraints constraints) {
    final maxWidth = constraints.maxWidth;
    final maxHeight = constraints.maxHeight;
    return position.dx < -_floatingVideoNoteSize * 0.75 ||
        position.dx > maxWidth - (_floatingVideoNoteSize * 0.25) ||
        position.dy < -_floatingVideoNoteSize * 0.75 ||
        position.dy > maxHeight - (_floatingVideoNoteSize * 0.25);
  }

  Offset _clampedPosition(Offset position, BoxConstraints constraints) {
    final maxLeft = math.max(
      _floatingVideoNoteMargin,
      constraints.maxWidth - _floatingVideoNoteSize - _floatingVideoNoteMargin,
    );
    final maxTop = math.max(
      _floatingVideoNoteMargin,
      constraints.maxHeight - _floatingVideoNoteSize - _floatingVideoNoteMargin,
    );
    return Offset(
      position.dx.clamp(_floatingVideoNoteMargin, maxLeft).toDouble(),
      position.dy.clamp(_floatingVideoNoteMargin, maxTop).toDouble(),
    );
  }
}

class _FloatingVideoNoteCircle extends StatelessWidget {
  const _FloatingVideoNoteCircle({required this.state});

  final MediaPlaybackState state;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        boxShadow: [
          BoxShadow(
            color: Colors.black.withValues(alpha: 0.28),
            blurRadius: 18,
            offset: const Offset(0, 8),
          ),
        ],
      ),
      child: Stack(
        fit: StackFit.expand,
        children: [
          ClipOval(child: _buildMedia()),
          CustomPaint(painter: _FloatingProgressPainter(state.progress)),
        ],
      ),
    );
  }

  Widget _buildMedia() {
    final videoView = state.videoView;
    if (videoView != null) {
      return videoView(fit: BoxFit.cover);
    }

    final thumbnailBytes = state.item?.file.videoNoteThumbnailBytes;
    if (thumbnailBytes != null && thumbnailBytes.isNotEmpty) {
      return Image.memory(
        Uint8List.fromList(thumbnailBytes),
        fit: BoxFit.cover,
        gaplessPlayback: true,
      );
    }

    return const ColoredBox(
      color: Colors.black87,
      child: Icon(Icons.videocam_rounded, color: Colors.white70, size: 32),
    );
  }
}

class _FloatingProgressPainter extends CustomPainter {
  const _FloatingProgressPainter(this.progress);

  final double progress;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final trackPaint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2
      ..strokeCap = StrokeCap.round
      ..color = Colors.white.withValues(alpha: 0.34);
    final progressPaint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 3
      ..strokeCap = StrokeCap.round
      ..color = Colors.white;

    canvas.drawArc(
      rect.deflate(2),
      -math.pi / 2,
      math.pi * 2,
      false,
      trackPaint,
    );
    canvas.drawArc(
      rect.deflate(2),
      -math.pi / 2,
      math.pi * 2 * progress.clamp(0.0, 1.0),
      false,
      progressPaint,
    );
  }

  @override
  bool shouldRepaint(covariant _FloatingProgressPainter oldDelegate) {
    return oldDelegate.progress != progress;
  }
}
