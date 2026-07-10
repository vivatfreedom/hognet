import 'package:flutter/material.dart';

class SwipeReplyRow extends StatelessWidget {
  const SwipeReplyRow({
    super.key,
    required this.alignment,
    required this.onReply,
    required this.indicatorKey,
    required this.child,
  });

  final Alignment alignment;
  final VoidCallback? onReply;
  final Key? indicatorKey;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final alignedChild = Align(alignment: alignment, child: child);
    final onReply = this.onReply;
    if (onReply == null) {
      return alignedChild;
    }

    return _SwipeReplyGesture(
      alignment: alignment,
      onReply: onReply,
      indicatorKey: indicatorKey,
      child: child,
    );
  }
}

class _SwipeReplyGesture extends StatefulWidget {
  const _SwipeReplyGesture({
    required this.alignment,
    required this.onReply,
    required this.indicatorKey,
    required this.child,
  });

  final Alignment alignment;
  final VoidCallback onReply;
  final Key? indicatorKey;
  final Widget child;

  @override
  State<_SwipeReplyGesture> createState() => _SwipeReplyGestureState();
}

class _SwipeReplyGestureState extends State<_SwipeReplyGesture> {
  static const double _triggerDistance = 64;
  static const double _maxDistance = 72;
  static const double _minimumFlingDistance = 20;
  static const double _flingVelocity = -700;

  double _dragOffset = 0;

  @override
  Widget build(BuildContext context) {
    final progress = (_dragOffset / _triggerDistance).clamp(0.0, 1.0);
    final showIndicator = _dragOffset > 0;

    return GestureDetector(
      behavior: HitTestBehavior.translucent,
      onHorizontalDragStart: _handleHorizontalDragStart,
      onHorizontalDragUpdate: _handleHorizontalDragUpdate,
      onHorizontalDragEnd: _handleHorizontalDragEnd,
      onHorizontalDragCancel: _handleHorizontalDragCancel,
      child: Align(
        alignment: widget.alignment,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            if (showIndicator)
              Positioned.fill(
                child: Align(
                  alignment: Alignment.centerRight,
                  child: Opacity(
                    opacity: progress,
                    child: _SwipeReplyIndicator(
                      key: widget.indicatorKey,
                      armed: _dragOffset >= _triggerDistance,
                    ),
                  ),
                ),
              ),
            Transform.translate(
              offset: Offset(-_dragOffset, 0),
              child: widget.child,
            ),
          ],
        ),
      ),
    );
  }

  void _handleHorizontalDragStart(DragStartDetails details) {
    _resetDrag();
  }

  void _handleHorizontalDragUpdate(DragUpdateDetails details) {
    final primaryDelta = details.primaryDelta;
    if (primaryDelta == null) {
      return;
    }

    final nextOffset = (_dragOffset - primaryDelta)
        .clamp(0.0, _maxDistance)
        .toDouble();
    if (nextOffset == _dragOffset) {
      return;
    }

    setState(() {
      _dragOffset = nextOffset;
    });
  }

  void _handleHorizontalDragEnd(DragEndDetails details) {
    final velocityX = details.primaryVelocity ?? 0;
    final shouldReply =
        _dragOffset >= _triggerDistance ||
        (_dragOffset >= _minimumFlingDistance && velocityX <= _flingVelocity);

    _resetDrag();

    if (shouldReply) {
      widget.onReply();
    }
  }

  void _handleHorizontalDragCancel() {
    _resetDrag();
  }

  void _resetDrag() {
    if (_dragOffset == 0) {
      return;
    }

    setState(() {
      _dragOffset = 0;
    });
  }
}

class _SwipeReplyIndicator extends StatelessWidget {
  const _SwipeReplyIndicator({super.key, required this.armed});

  final bool armed;

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: armed ? colorScheme.primary : colorScheme.surfaceContainerHigh,
        shape: BoxShape.circle,
      ),
      child: Padding(
        padding: const EdgeInsets.all(8),
        child: Icon(
          Icons.reply,
          size: 18,
          color: armed ? colorScheme.onPrimary : colorScheme.onSurfaceVariant,
        ),
      ),
    );
  }
}
