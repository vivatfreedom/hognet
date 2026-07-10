import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/material.dart';

const double _overlayPreviewSize = 220;
const double _overlayActionSize = 56;

class VideoNoteRecordingOverlay extends StatefulWidget {
  const VideoNoteRecordingOverlay({
    super.key,
    required this.preview,
    required this.previewAspectRatio,
    required this.elapsedMillis,
    required this.maxDurationMillis,
    required this.canSwitchCamera,
    required this.onSwitchCamera,
    required this.onScreenLightChanged,
    required this.onCancel,
    required this.onSend,
  });

  final Widget preview;
  final double previewAspectRatio;
  final int elapsedMillis;
  final int maxDurationMillis;
  final bool canSwitchCamera;
  final Future<void> Function() onSwitchCamera;
  final Future<void> Function(bool enabled) onScreenLightChanged;
  final Future<void> Function() onCancel;
  final Future<void> Function() onSend;

  @override
  State<VideoNoteRecordingOverlay> createState() =>
      _VideoNoteRecordingOverlayState();
}

class _VideoNoteRecordingOverlayState extends State<VideoNoteRecordingOverlay> {
  bool _screenLightEnabled = false;

  @override
  Widget build(BuildContext context) {
    final progress = widget.maxDurationMillis <= 0
        ? 0.0
        : (widget.elapsedMillis / widget.maxDurationMillis).clamp(0.0, 1.0);
    final colorScheme = Theme.of(context).colorScheme;
    final foreground = _screenLightEnabled ? Colors.black87 : Colors.white;
    final dimColor = _screenLightEnabled
        ? Colors.white
        : Colors.black.withValues(alpha: 0.72);
    final previewDiameter = _overlayPreviewSize - 18;
    final previewAspectRatio = _effectivePreviewAspectRatio(
      widget.previewAspectRatio,
      MediaQuery.sizeOf(context),
    );
    final previewWidth = previewAspectRatio >= 1
        ? previewDiameter * previewAspectRatio
        : previewDiameter;
    final previewHeight = previewAspectRatio >= 1
        ? previewDiameter
        : previewDiameter / previewAspectRatio;

    return Material(
      key: const Key('video-note-recording-overlay'),
      color: Colors.transparent,
      child: Stack(
        fit: StackFit.expand,
        children: [
          ColoredBox(color: dimColor),
          if (_screenLightEnabled)
            const ColoredBox(
              key: Key('video-note-screen-light-fill'),
              color: Colors.white,
            ),
          SafeArea(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                children: [
                  Align(
                    alignment: Alignment.topRight,
                    child: IconButton(
                      key: const Key('video-note-screen-light'),
                      tooltip: 'Screen light',
                      onPressed: _toggleScreenLight,
                      color: foreground,
                      icon: Icon(
                        _screenLightEnabled
                            ? Icons.light_mode
                            : Icons.light_mode_outlined,
                      ),
                    ),
                  ),
                  const Spacer(),
                  SizedBox.square(
                    dimension: _overlayPreviewSize,
                    child: Stack(
                      alignment: Alignment.center,
                      children: [
                        CustomPaint(
                          key: const Key('video-note-progress-arc'),
                          size: const Size.square(_overlayPreviewSize),
                          painter: _VideoNoteProgressPainter(
                            progress: progress,
                            trackColor: foreground.withValues(alpha: 0.24),
                            progressColor: _screenLightEnabled
                                ? colorScheme.primary
                                : const Color(0xFF5EEAD4),
                          ),
                        ),
                        ClipOval(
                          key: const Key('video-note-preview-circle'),
                          child: SizedBox.square(
                            dimension: previewDiameter,
                            child: Center(
                              child: OverflowBox(
                                minWidth: previewWidth,
                                maxWidth: previewWidth,
                                minHeight: previewHeight,
                                maxHeight: previewHeight,
                                child: SizedBox(
                                  key: const Key(
                                    'video-note-preview-aspect-frame',
                                  ),
                                  width: previewWidth,
                                  height: previewHeight,
                                  child: widget.preview,
                                ),
                              ),
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 18),
                  Text(
                    _formatVideoNoteElapsed(widget.elapsedMillis),
                    style: Theme.of(context).textTheme.titleMedium?.copyWith(
                      color: foreground,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  const SizedBox(height: 16),
                  const SizedBox(height: _overlayActionSize),
                  const Spacer(),
                  Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      widget.canSwitchCamera
                          ? _OverlayActionButton(
                              key: const Key('video-note-switch-camera'),
                              icon: Icons.cameraswitch,
                              backgroundColor: Colors.black.withValues(
                                alpha: 0.48,
                              ),
                              foregroundColor: Colors.white,
                              onPressed: () =>
                                  unawaited(widget.onSwitchCamera()),
                            )
                          : const SizedBox.square(
                              dimension: _overlayActionSize,
                            ),
                      TextButton(
                        key: const Key('video-note-cancel-locked'),
                        onPressed: () => unawaited(widget.onCancel()),
                        child: Text(
                          'Cancel',
                          style: Theme.of(context).textTheme.labelLarge
                              ?.copyWith(
                                color: foreground,
                                fontWeight: FontWeight.w700,
                              ),
                        ),
                      ),
                      _OverlayActionButton(
                        key: const Key('video-note-send-locked'),
                        icon: Icons.send,
                        backgroundColor: colorScheme.primary,
                        foregroundColor: colorScheme.onPrimary,
                        onPressed: () => unawaited(widget.onSend()),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }

  void _toggleScreenLight() {
    final enabled = !_screenLightEnabled;
    setState(() => _screenLightEnabled = enabled);
    unawaited(widget.onScreenLightChanged(enabled));
  }
}

double _effectivePreviewAspectRatio(double value, Size viewportSize) {
  if (!value.isFinite || value <= 0) {
    return 1;
  }
  final isPortrait = viewportSize.height >= viewportSize.width;
  if (isPortrait && value > 1) {
    return 1 / value;
  }
  if (!isPortrait && value < 1) {
    return 1 / value;
  }
  return value;
}

class _OverlayActionButton extends StatelessWidget {
  const _OverlayActionButton({
    super.key,
    required this.icon,
    required this.backgroundColor,
    required this.foregroundColor,
    required this.onPressed,
  });

  final IconData icon;
  final Color backgroundColor;
  final Color foregroundColor;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    return SizedBox.square(
      dimension: _overlayActionSize,
      child: IconButton(
        onPressed: onPressed,
        style: IconButton.styleFrom(
          backgroundColor: backgroundColor,
          foregroundColor: foregroundColor,
          fixedSize: const Size.square(_overlayActionSize),
          shape: const CircleBorder(),
        ),
        icon: Icon(icon),
      ),
    );
  }
}

class _VideoNoteProgressPainter extends CustomPainter {
  const _VideoNoteProgressPainter({
    required this.progress,
    required this.trackColor,
    required this.progressColor,
  });

  final double progress;
  final Color trackColor;
  final Color progressColor;

  @override
  void paint(Canvas canvas, Size size) {
    final strokeWidth = 5.0;
    final rect = Offset.zero & size;
    final arcRect = rect.deflate(strokeWidth / 2);
    final trackPaint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round
      ..strokeWidth = strokeWidth
      ..color = trackColor;
    final progressPaint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round
      ..strokeWidth = strokeWidth
      ..color = progressColor;

    canvas.drawArc(arcRect, -math.pi / 2, math.pi * 2, false, trackPaint);
    canvas.drawArc(
      arcRect,
      -math.pi / 2,
      math.pi * 2 * progress,
      false,
      progressPaint,
    );
  }

  @override
  bool shouldRepaint(covariant _VideoNoteProgressPainter oldDelegate) {
    return oldDelegate.progress != progress ||
        oldDelegate.trackColor != trackColor ||
        oldDelegate.progressColor != progressColor;
  }
}

String _formatVideoNoteElapsed(int elapsedMillis) {
  final totalSeconds = (elapsedMillis / 1000).floor();
  final minutes = totalSeconds ~/ 60;
  final seconds = totalSeconds % 60;
  return '$minutes:${seconds.toString().padLeft(2, '0')}';
}
