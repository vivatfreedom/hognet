import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

typedef VoiceWaveformSeekHandler = Future<void> Function(double progress);

class VoiceWaveform extends StatefulWidget {
  const VoiceWaveform({
    super.key,
    required this.samples,
    required this.color,
    this.progress = 0,
    this.onSeek,
  });

  final List<int> samples;
  final Color color;
  final double progress;
  final VoiceWaveformSeekHandler? onSeek;

  @override
  State<VoiceWaveform> createState() => _VoiceWaveformState();
}

class _VoiceWaveformState extends State<VoiceWaveform> {
  double? _pendingSeekProgress;
  bool _seekInFlight = false;
  bool _disposed = false;
  int? _activePointer;

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }

  void _scheduleSeek(double progress) {
    _pendingSeekProgress = progress.clamp(0.0, 1.0);
    if (_seekInFlight) {
      return;
    }
    _seekInFlight = true;
    unawaited(_drainSeekQueue());
  }

  Future<void> _drainSeekQueue() async {
    try {
      while (!_disposed) {
        final target = _pendingSeekProgress;
        final seek = widget.onSeek;
        if (target == null || seek == null) {
          return;
        }
        _pendingSeekProgress = null;
        await seek(target);
      }
    } finally {
      _seekInFlight = false;
      if (!_disposed && _pendingSeekProgress != null) {
        _seekInFlight = true;
        unawaited(_drainSeekQueue());
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final width = constraints.maxWidth.isFinite && constraints.maxWidth > 0
            ? constraints.maxWidth
            : 148.0;
        final waveform = CustomPaint(
          painter: _VoiceWaveformPainter(
            samples: widget.samples,
            color: widget.color,
            progress: widget.progress.clamp(0, 1),
          ),
          child: SizedBox(width: width, height: 32),
        );

        final seek = widget.onSeek;
        if (seek == null) {
          return waveform;
        }

        void seekTo(Offset localPosition) {
          if (width <= 0) {
            return;
          }
          final target = (localPosition.dx / width).clamp(0.0, 1.0);
          _scheduleSeek(target);
        }

        return GestureDetector(
          behavior: HitTestBehavior.opaque,
          onHorizontalDragStart: (_) {},
          onHorizontalDragUpdate: (_) {},
          child: Listener(
            behavior: HitTestBehavior.opaque,
            onPointerDown: (event) {
              if (_activePointer != null || event.buttons != kPrimaryButton) {
                return;
              }
              _activePointer = event.pointer;
              seekTo(event.localPosition);
            },
            onPointerMove: (event) {
              if (event.pointer != _activePointer ||
                  event.buttons != kPrimaryButton) {
                return;
              }
              seekTo(event.localPosition);
            },
            onPointerUp: (event) {
              if (event.pointer == _activePointer) {
                _activePointer = null;
              }
            },
            onPointerCancel: (event) {
              if (event.pointer == _activePointer) {
                _activePointer = null;
              }
            },
            child: waveform,
          ),
        );
      },
    );
  }
}

class _VoiceWaveformPainter extends CustomPainter {
  const _VoiceWaveformPainter({
    required this.samples,
    required this.color,
    required this.progress,
  });

  final List<int> samples;
  final Color color;
  final double progress;

  @override
  void paint(Canvas canvas, Size size) {
    if (samples.isEmpty) {
      return;
    }
    final inactive = Paint()
      ..color = color.withValues(alpha: 0.34)
      ..strokeCap = StrokeCap.round
      ..strokeWidth = 3;
    final active = Paint()
      ..color = color
      ..strokeCap = StrokeCap.round
      ..strokeWidth = 3;
    final step = size.width / samples.length;
    for (var index = 0; index < samples.length; index += 1) {
      final normalized = samples[index].clamp(0, 255) / 255;
      final barHeight = 4 + normalized * (size.height - 4);
      final x = step * index + step / 2;
      final y1 = (size.height - barHeight) / 2;
      final y2 = y1 + barHeight;
      canvas.drawLine(
        Offset(x, y1),
        Offset(x, y2),
        index / samples.length <= progress ? active : inactive,
      );
    }
  }

  @override
  bool shouldRepaint(covariant _VoiceWaveformPainter oldDelegate) {
    return oldDelegate.samples != samples ||
        oldDelegate.color != color ||
        oldDelegate.progress != progress;
  }
}
