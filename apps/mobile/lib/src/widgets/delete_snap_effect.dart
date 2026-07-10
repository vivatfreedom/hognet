import 'dart:async';

import 'package:flutter/material.dart';
import 'package:thanos_snap_effect/thanos_snap_effect.dart';

class DeleteSnapEffect extends StatefulWidget {
  const DeleteSnapEffect({
    super.key,
    required this.child,
    required this.onCompleted,
    this.duration = defaultDuration,
    this.shaderFree = false,
  });

  static const defaultDuration = Duration(milliseconds: 650);
  static const defaultParticleRelativeWidth = 0.01;

  final Widget child;
  final VoidCallback onCompleted;
  final Duration duration;
  final bool shaderFree;

  @override
  State<DeleteSnapEffect> createState() => _DeleteSnapEffectState();
}

class _DeleteSnapEffectState extends State<DeleteSnapEffect>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller;
  bool _completed = false;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(vsync: this, duration: widget.duration)
      ..addStatusListener(_handleStatusChanged);
    unawaited(_controller.forward());
  }

  @override
  void didUpdateWidget(covariant DeleteSnapEffect oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.duration != widget.duration) {
      _controller.duration = widget.duration;
    }
  }

  @override
  void dispose() {
    _controller
      ..removeStatusListener(_handleStatusChanged)
      ..dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final animation = CurvedAnimation(
      parent: _controller,
      curve: Curves.easeOutCubic,
    );

    if (widget.shaderFree || _isWidgetTestBinding()) {
      return FadeTransition(
        opacity: ReverseAnimation(animation),
        child: widget.child,
      );
    }

    return Snappable(
      animation: animation,
      style: const SnappableStyle(
        particleSpeed: 0.9,
        particleSize: SnappableParticleSize.squareFromRelativeWidth(
          DeleteSnapEffect.defaultParticleRelativeWidth,
        ),
      ),
      child: widget.child,
    );
  }

  void _handleStatusChanged(AnimationStatus status) {
    if (status != AnimationStatus.completed || _completed) {
      return;
    }

    _completed = true;
    widget.onCompleted();
  }
}

bool _isWidgetTestBinding() {
  return WidgetsBinding.instance.runtimeType.toString().contains(
    'TestWidgetsFlutterBinding',
  );
}
